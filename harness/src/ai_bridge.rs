//! Process adapter connecting the Rust harness to the Python AI package.
//!
//! The child process receives one bounded JSON request on stdin and must emit
//! one protocol-v1 TaskPlan on stdout. Model credentials remain in the Python
//! process environment and never cross the shared protocol payload.

use crate::workflow::{PlanningError, PlanningProvider};
use neon_proto::v1::{PerceptionSnapshot, TaskPlan, TaskRequest};
use std::{
    env,
    ffi::OsString,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};

/// Runs `python -m neon_ai.bridge` as the harness planning provider.
pub struct PythonPlanningProvider {
    executable: OsString,
}

impl PythonPlanningProvider {
    /// Uses `NEON_PYTHON`, falling back to the platform's `python` command.
    pub fn from_env() -> Self {
        Self {
            executable: env::var_os("NEON_PYTHON").unwrap_or_else(|| OsString::from("python")),
        }
    }

    /// Creates a provider with an explicit Python executable.
    pub fn new(executable: impl Into<OsString>) -> Self {
        Self {
            executable: executable.into(),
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
        let input = serde_json::to_vec(&payload).map_err(|error| {
            PlanningError::new(format!("Could not encode planning input: {error}"))
        })?;

        let mut command = Command::new(&self.executable);
        command
            .args(["-m", "neon_ai.bridge"])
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
            PlanningError::new(format!("Could not start Python AI bridge: {error}"))
        })?;

        child
            .stdin
            .take()
            .ok_or_else(|| PlanningError::new("Python AI bridge stdin was unavailable"))?
            .write_all(&input)
            .map_err(|error| {
                PlanningError::new(format!("Could not send planning input: {error}"))
            })?;

        let output = child.wait_with_output().map_err(|error| {
            PlanningError::new(format!("Could not read Python AI bridge output: {error}"))
        })?;

        if !output.status.success() {
            return Err(PlanningError::new(format!(
                "Python AI bridge exited with status {}",
                output.status
            )));
        }

        serde_json::from_slice(&output.stdout).map_err(|error| {
            PlanningError::new(format!(
                "Python AI bridge returned an invalid TaskPlan: {error}"
            ))
        })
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
