//! Stable model-catalogue view models shared by the native surface and harness.
//!
//! This is presentation metadata only. It never carries executable model URLs
//! or runtime commands; downloads are requested through the harness manager.

use serde::Deserialize;

/// Versioned snapshot emitted by `neon-models list --json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelCatalogueSnapshot {
    pub schema_version: u32,
    pub models: Vec<ModelCatalogueEntry>,
}

/// One curated model and its verified local installation state.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelCatalogueEntry {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub publisher: String,
    pub repository: String,
    pub revision: String,
    pub license: String,
    pub runtime: String,
    pub capabilities: Vec<String>,
    pub location: String,
    pub estimated_memory_mb: u64,
    pub estimated_gpu_memory_mb: u64,
    pub quality_score: f64,
    pub installation: ModelInstallationState,
    pub artifacts: Vec<ModelArtifactInfo>,
}

/// Artifact installation and integrity state for a catalogue model.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelInstallationState {
    pub installed: bool,
    pub verified: bool,
    pub installed_artifacts: Vec<String>,
    pub missing_artifacts: Vec<String>,
}

/// A model artifact selected explicitly by the user in the native surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelArtifactSelection {
    pub model_id: String,
    pub artifact_filename: String,
}

/// Safe display metadata for a downloadable artifact.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelArtifactInfo {
    pub filename: String,
    pub size_bytes: u64,
    pub sha256: String,
}

impl ModelCatalogueSnapshot {
    /// Reject unsupported machine-readable catalogue contracts.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 {
            return Err(format!(
                "Unsupported model catalogue UI schema version: {}",
                self.schema_version
            ));
        }
        if self.models.len() > 15 {
            return Err("Model catalogue exceeds the UI entry limit.".into());
        }
        for model in &self.models {
            if model.id.trim().is_empty()
                || model.display_name.trim().is_empty()
                || model.artifacts.is_empty()
                || model.capabilities.is_empty()
            {
                return Err("Model catalogue contains an incomplete entry.".into());
            }
            if model.artifacts.len() > 8 {
                return Err(format!(
                    "Model '{}' exceeds the supported artifact count.",
                    model.id
                ));
            }
            if model.installation.installed
                && (!model.installation.verified
                    || !model.installation.missing_artifacts.is_empty())
            {
                return Err(format!(
                    "Model '{}' has inconsistent installation state.",
                    model.id
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_and_validates_catalogue_cli_contract() {
        let json = r#"{
            "schema_version": 1,
            "models": [{
                "id": "small-reasoner",
                "display_name": "Small Reasoner",
                "description": "A local reasoning model.",
                "publisher": "Example",
                "repository": "https://huggingface.co/example/model",
                "revision": "0123456789abcdef0123456789abcdef01234567",
                "license": "apache-2.0",
                "runtime": "llama.cpp",
                "capabilities": ["reasoning"],
                "location": "local",
                "estimated_memory_mb": 2048,
                "estimated_gpu_memory_mb": 0,
                "quality_score": 0.8,
                "installation": {
                    "installed": false,
                    "verified": false,
                    "installed_artifacts": [],
                    "missing_artifacts": ["model.gguf"]
                },
                "artifacts": [{
                    "filename": "model.gguf",
                    "size_bytes": 1000,
                    "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                }]
            }]
        }"#;
        let snapshot: ModelCatalogueSnapshot = serde_json::from_str(json).unwrap();
        snapshot.validate().unwrap();
        assert_eq!(snapshot.models[0].id, "small-reasoner");
        assert_eq!(
            snapshot.models[0].installation.missing_artifacts,
            ["model.gguf"]
        );
    }

    #[test]
    fn rejects_inconsistent_installed_state() {
        let mut snapshot = ModelCatalogueSnapshot {
            schema_version: 1,
            models: vec![ModelCatalogueEntry {
                id: "small-reasoner".into(),
                display_name: "Small Reasoner".into(),
                description: "A local reasoning model.".into(),
                publisher: "Example".into(),
                repository: "https://example.org/model".into(),
                revision: "0123456789abcdef0123456789abcdef01234567".into(),
                license: "apache-2.0".into(),
                runtime: "llama.cpp".into(),
                capabilities: vec!["reasoning".into()],
                location: "local".into(),
                estimated_memory_mb: 2048,
                estimated_gpu_memory_mb: 0,
                quality_score: 0.8,
                installation: ModelInstallationState {
                    installed: true,
                    verified: false,
                    installed_artifacts: vec![],
                    missing_artifacts: vec!["model.gguf".into()],
                },
                artifacts: vec![ModelArtifactInfo {
                    filename: "model.gguf".into(),
                    size_bytes: 1000,
                    sha256: "a".repeat(64),
                }],
            }],
        };
        assert!(snapshot.validate().is_err());
        snapshot.models[0].installation.installed = false;
        snapshot.models[0].installation.verified = false;
        snapshot.validate().unwrap();
    }
}
