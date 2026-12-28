//! Persistent process adapter connecting the Rust harness to the Python AI worker.
//!
//! The worker accepts one bounded JSON request per line and emits one JSON
//! response per line. Keeping the process alive also keeps a selected local
//! inference runtime warm between planning operations. Dropping this provider
//! closes stdin; the worker then releases its runtime and exits.

use crate::workflow::{PlanningError, PlanningProvider};
use neon_proto::v1::{PerceptionSnapshot, TaskPlan, TaskRequest};
use std::{
    env,
    ffi::OsString,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

const MAX_PLANNING_INPUT_BYTES: usize = 1_048_576;
const MAX_PLANNING_OUTPUT_BYTES: usize = 1_048_576;

/// Runs a persistent `python -m neon_ai.bridge` worker for the harness lifetime.
pub struct PythonPlanningProvider {
    executable: OsString,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    stdout: Option<BufReader<ChildStdout>>,
}

impl PythonPlanningProvider {
    /// Uses `NEON_PYTHON`, falling back to the platform's `python` command.
    pub fn from_env() -> Self {
        Self {
            executable: env::var_os("NEON_PYTHON").unwrap_or_else(|| OsString::from("python")),
            child: None,
            stdin: None,
            stdout: None,
        }
    }

    /// Creates a provider with an explicit Python executable.
    pub fn new(executable: impl Into<OsString>) -> Self {
        Self {
            executable: executable.into(),
            child: None,
            stdin: None,
            stdout: None,
        }
    }

    fn ensure_worker(&mut self) -> Result<(), PlanningError> {
        if self.child.is_some() {
            let status = self
                .child
                .as_mut()
                .expect("child presence was checked")
                .try_wait();
            match status {
                Ok(None) => return Ok(()),
                Ok(Some(status)) => {
                    self.child = None;
                    self.stdin = None;
                    self.stdout = None;
                    return Err(PlanningError::new(format!(
                        "Python AI worker exited unexpectedly with status {status}"
                    )));
                }
                Err(error) => {
                    self.stop_worker();
                    return Err(PlanningError::new(format!(
                        "Could not inspect Python AI worker: {error}"
                    )));
                }
            }
        }

        let mut command = Command::new(&self.executable);
        command
            .args(["-u", "-m", "neon_ai.bridge"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());

        if let Some(package_dir) = env::var_os("NEON_AI_PACKAGE_DIR") {
            let mut paths = vec![PathBuf::from(package_dir)];
            if let Some(existing) = env::var_os("PYTHONPATH") {
                paths.extend(env::split_paths(&existing));
            }
            let joined = env::join_paths(paths).map_err(|error| {
                PlanningError::new(format!("Invalid Python package path: {error}"))
            })?;
            command.env("PYTHONPATH", joined);
        }

        let mut child = command.spawn().map_err(|error| {
            PlanningError::new(format!("Could not start Python AI worker: {error}"))
        })?;
        let Some(stdin) = child.stdin.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(PlanningError::new(
                "Python AI worker stdin was unavailable",
            ));
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(PlanningError::new(
                "Python AI worker stdout was unavailable",
            ));
        };

        self.stdin = Some(stdin);
        self.stdout = Some(BufReader::new(stdout));
        self.child = Some(child);
        Ok(())
    }

    fn stop_worker(&mut self) {
        drop(self.stdin.take());
        drop(self.stdout.take());
        if let Some(mut child) = self.child.take() {
            let _ = child.wait();
        }
    }
}

impl Default for PythonPlanningProvider {
    fn default() -> Self {
        Self::from_env()
    }
}

impl PlanningProvider for PythonPlanningProvider {
    fn create_plan(
        &mut self,
        request: &TaskRequest,
        observed_context: &PerceptionSnapshot,
    ) -> Result<TaskPlan, PlanningError> {
        let payload = serde_json::json!({
            "request": request,
            "observed_context": observed_context,
        });
        let mut input = serde_json::to_vec(&payload).map_err(|error| {
            PlanningError::new(format!("Could not encode planning input: {error}"))
        })?;
        if input.len() > MAX_PLANNING_INPUT_BYTES {
            return Err(PlanningError::new(
                "Planning input exceeded the 1 MiB worker limit",
            ));
        }
        input.push(b'\n');

        self.ensure_worker()?;
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| PlanningError::new("Python AI worker stdin was unavailable"))?;
        stdin.write_all(&input).map_err(|error| {
            PlanningError::new(format!("Could not send planning input: {error}"))
        })?;
        stdin.flush().map_err(|error| {
            PlanningError::new(format!("Could not flush planning input: {error}"))
        })?;

        let mut response = String::new();
        let bytes_read = self
            .stdout
            .as_mut()
            .ok_or_else(|| PlanningError::new("Python AI worker stdout was unavailable"))?
            .read_line(&mut response)
            .map_err(|error| {
                PlanningError::new(format!("Could not read Python AI worker output: {error}"))
            })?;
        if bytes_read == 0 {
            return Err(PlanningError::new(
                "Python AI worker closed stdout without a response",
            ));
        }
        if bytes_read > MAX_PLANNING_OUTPUT_BYTES {
            self.stop_worker();
            return Err(PlanningError::new(
                "Python AI worker response exceeded the 1 MiB limit",
            ));
        }

        let response: serde_json::Value = serde_json::from_str(&response).map_err(|error| {
            PlanningError::new(format!("Python AI worker returned invalid JSON: {error}"))
        })?;
        if let Some(error) = response.get("error").and_then(serde_json::Value::as_str) {
            return Err(PlanningError::new(error));
        }
        serde_json::from_value(response).map_err(|error| {
            PlanningError::new(format!(
                "Python AI worker returned an invalid TaskPlan: {error}"
            ))
        })
    }
}

impl Drop for PythonPlanningProvider {
    fn drop(&mut self) {
        self.stop_worker();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_plan_wire_format_deserializes_into_shared_contract() {
        let json = br#"{
            "protocol_version":"v1",
            "task_id":"task-01",
            "revision":1,
            "summary":"Focus the selected window",
            "steps":[{
                "step_id":"step-1",
                "description":"Bring the selected window forward",
                "expected_outcome":"The selected window is foreground",
                "risk":"low",
                "requires_approval":true,
                "command":{"kind":"focus_window","target_id":"window-1"}
            }]
        }"#;

        let plan: TaskPlan = serde_json::from_slice(json).unwrap();
        assert_eq!(plan.task_id.as_str(), "task-01");
        assert_eq!(
            plan.steps[0].command,
            Some(neon_proto::v1::ActionCommand::FocusWindow {
                target_id: "window-1".into()
            })
        );
    }
}
