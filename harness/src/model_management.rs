//! Harness-side access to the Python model catalogue and explicit installer.
//!
//! The harness validates every requested model/artifact against the packaged
//! catalogue before starting a download process. No model operation is implicit.

use neon_surface::ModelCatalogueSnapshot;
use std::{
    env,
    ffi::OsString,
    io,
    path::PathBuf,
    process::{Child, Command, Output, Stdio},
};

const MAX_MODEL_CATALOGUE_BYTES: usize = 1_048_576;

/// Failure to query or manage the model catalogue.
#[derive(Debug, thiserror::Error)]
pub enum ModelManagementError {
    #[error("Could not start the Neon model manager: {0}")]
    Spawn(#[source] io::Error),
    #[error("Neon model manager exited unsuccessfully: {0}")]
    CommandFailed(String),
    #[error("Neon model catalogue response exceeded the 1 MiB limit")]
    ResponseTooLarge,
    #[error("Invalid Python package search path: {0}")]
    InvalidPackagePath(String),
    #[error("Neon model manager returned invalid JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("Neon model catalogue is invalid: {0}")]
    InvalidCatalogue(String),
    #[error("Model '{0}' is not present in the current catalogue")]
    UnknownModel(String),
    #[error("Model '{0}' is not a locally downloadable catalogue entry")]
    NotLocal(String),
    #[error("Artifact '{artifact}' is not declared by model '{model}'")]
    UnknownArtifact { model: String, artifact: String },
}

/// Invokes the packaged Python model manager without a shell.
#[derive(Debug, Clone)]
pub struct PythonModelManager {
    executable: OsString,
    package_dir: Option<OsString>,
}

impl PythonModelManager {
    /// Uses NEON_PYTHON and NEON_AI_PACKAGE_DIR, matching the planner bridge.
    pub fn from_env() -> Self {
        Self {
            executable: env::var_os("NEON_PYTHON").unwrap_or_else(|| OsString::from("python")),
            package_dir: env::var_os("NEON_AI_PACKAGE_DIR"),
        }
    }

    /// Creates a manager with an explicit Python executable and package path.
    pub fn new(executable: impl Into<OsString>, package_dir: Option<OsString>) -> Self {
        Self {
            executable: executable.into(),
            package_dir: package_dir.map(Into::into),
        }
    }

    /// Reads catalogue and install state. This command never downloads weights.
    pub fn list_models(&self) -> Result<ModelCatalogueSnapshot, ModelManagementError> {
        let output = self
            .command()?
            .args(["list", "--json"])
            .output()
            .map_err(ModelManagementError::Spawn)?;
        let snapshot = parse_catalogue_output(output)?;
        snapshot
            .validate()
            .map_err(ModelManagementError::InvalidCatalogue)?;
        Ok(snapshot)
    }

    /// Starts one explicitly requested artifact download and returns its child process.
    ///
    /// The caller owns polling/waiting and can keep its UI responsive while the
    /// CLI reports progress. Model IDs and filenames must originate in the
    /// latest catalogue snapshot; arbitrary URLs are never accepted.
    pub fn start_download(
        &self,
        model_id: &str,
        artifact_filename: &str,
    ) -> Result<Child, ModelManagementError> {
        let snapshot = self.list_models()?;
        let model = snapshot
            .models
            .iter()
            .find(|model| model.id == model_id)
            .ok_or_else(|| ModelManagementError::UnknownModel(model_id.into()))?;
        if model.location != "local" {
            return Err(ModelManagementError::NotLocal(model_id.into()));
        }
        if !model
            .artifacts
            .iter()
            .any(|artifact| artifact.filename == artifact_filename)
        {
            return Err(ModelManagementError::UnknownArtifact {
                model: model_id.into(),
                artifact: artifact_filename.into(),
            });
        }

        self.command()?
            .args(["download", model_id, artifact_filename])
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(ModelManagementError::Spawn)
    }

    /// Verifies all declared artifacts for a model through the same registry.
    pub fn verify_model(&self, model_id: &str) -> Result<Output, ModelManagementError> {
        let snapshot = self.list_models()?;
        if !snapshot.models.iter().any(|model| model.id == model_id) {
            return Err(ModelManagementError::UnknownModel(model_id.into()));
        }
        let output = self
            .command()?
            .args(["verify", model_id])
            .output()
            .map_err(ModelManagementError::Spawn)?;
        if !output.status.success() {
            return Err(ModelManagementError::CommandFailed(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            ));
        }
        Ok(output)
    }

    /// Removes only the registry entry; the CLI never deletes model files.
    pub fn unregister(&self, model_id: &str) -> Result<Output, ModelManagementError> {
        let snapshot = self.list_models()?;
        if !snapshot.models.iter().any(|model| model.id == model_id) {
            return Err(ModelManagementError::UnknownModel(model_id.into()));
        }
        let output = self
            .command()?
            .args(["unregister", model_id])
            .output()
            .map_err(ModelManagementError::Spawn)?;
        if !output.status.success() {
            return Err(ModelManagementError::CommandFailed(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            ));
        }
        Ok(output)
    }

    fn command(&self) -> Result<Command, ModelManagementError> {
        let mut command = Command::new(&self.executable);
        command.args(["-u", "-m", "neon_ai.model_cli"]);
        if let Some(package_dir) = &self.package_dir {
            let mut paths = vec![PathBuf::from(package_dir)];
            if let Some(existing) = env::var_os("PYTHONPATH") {
                paths.extend(env::split_paths(&existing));
            }
            let joined = env::join_paths(paths)
                .map_err(|error| ModelManagementError::InvalidPackagePath(error.to_string()))?;
            command.env("PYTHONPATH", joined);
        }
        Ok(command)
    }
}

fn parse_catalogue_output(output: Output) -> Result<ModelCatalogueSnapshot, ModelManagementError> {
    if !output.status.success() {
        return Err(ModelManagementError::CommandFailed(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    if output.stdout.len() > MAX_MODEL_CATALOGUE_BYTES {
        return Err(ModelManagementError::ResponseTooLarge);
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manager_uses_same_python_configuration_as_planner_bridge() {
        let manager = PythonModelManager::new("python-test", Some(OsString::from("C:/neon/ai")));
        assert_eq!(manager.executable, OsString::from("python-test"));
        assert_eq!(manager.package_dir, Some(OsString::from("C:/neon/ai")));
    }

    #[test]
    fn catalogue_output_is_size_bounded_before_json_parsing() {
        let output = Output {
            status: std::process::ExitStatus::default(),
            stdout: vec![b' '; MAX_MODEL_CATALOGUE_BYTES + 1],
            stderr: vec![],
        };
        assert!(matches!(
            parse_catalogue_output(output),
            Err(ModelManagementError::ResponseTooLarge)
        ));
    }
}
