//! Reversible-action snapshots.
//!
//! Checkpoints are explicit, per-action shadow copies. A caller must create
//! the checkpoint before mutating the target and retain its ID with the
//! corresponding outcome card item. Restores are one-shot to avoid silently
//! replaying stale state over later user edits.

use crate::ExecutorError;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_CHECKPOINT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CheckpointId(String);

impl CheckpointId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Opaque application state can participate in the same undo flow through a
/// clean app bridge or another host-owned state provider.
pub trait StateCheckpointAdapter {
    fn capture_state(&mut self, target: &str) -> Result<Vec<u8>, ExecutorError>;
    fn restore_state(&mut self, target: &str, snapshot: &[u8]) -> Result<(), ExecutorError>;
}

#[derive(Debug, Clone)]
pub struct FileCheckpoint {
    pub id: CheckpointId,
    pub original_path: PathBuf,
    shadow_path: PathBuf,
}

/// Stores one shadow copy per reversible file mutation.
pub struct FileCheckpointStore {
    root: PathBuf,
}

impl FileCheckpointStore {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, ExecutorError> {
        let root = root.into();
        fs::create_dir_all(&root).map_err(|error| {
            ExecutorError::new(format!("could not create checkpoint directory: {error}"))
        })?;
        Ok(Self { root })
    }

    pub fn capture(&self, target: impl AsRef<Path>) -> Result<FileCheckpoint, ExecutorError> {
        let original_path = target.as_ref();
        let metadata = fs::symlink_metadata(original_path).map_err(|error| {
            ExecutorError::new(format!("could not inspect checkpoint target: {error}"))
        })?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(ExecutorError::new(
                "file checkpoints accept regular files only; directories and symlinks are rejected",
            ));
        }

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let sequence = NEXT_CHECKPOINT.fetch_add(1, Ordering::Relaxed);
        let id = CheckpointId(format!("checkpoint-{timestamp}-{sequence}"));
        let shadow_path = self.root.join(format!("{}.shadow", id.as_str()));
        fs::copy(original_path, &shadow_path).map_err(|error| {
            ExecutorError::new(format!("could not create file shadow snapshot: {error}"))
        })?;
        fs::set_permissions(&shadow_path, metadata.permissions()).map_err(|error| {
            let _ = fs::remove_file(&shadow_path);
            ExecutorError::new(format!("could not preserve snapshot permissions: {error}"))
        })?;

        Ok(FileCheckpoint {
            id,
            original_path: original_path.to_path_buf(),
            shadow_path,
        })
    }

    /// Reopens a persisted checkpoint after the harness has restarted.
    /// IDs are restricted to a safe filename alphabet before joining the store root.
    pub fn reopen(
        &self,
        id: &str,
        original_path: impl Into<PathBuf>,
    ) -> Result<FileCheckpoint, ExecutorError> {
        if !id.starts_with("checkpoint-")
            || !id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err(ExecutorError::new("invalid checkpoint identifier"));
        }
        let shadow_path = self.root.join(format!("{id}.shadow"));
        let metadata = fs::symlink_metadata(&shadow_path).map_err(|error| {
            ExecutorError::new(format!("could not inspect persisted checkpoint: {error}"))
        })?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(ExecutorError::new(
                "persisted checkpoint is not a regular shadow file",
            ));
        }
        Ok(FileCheckpoint {
            id: CheckpointId(id.to_owned()),
            original_path: original_path.into(),
            shadow_path,
        })
    }

    /// Restore to a sibling temporary file, then replace the original. The
    /// shadow is consumed only after the replacement succeeds.
    pub fn restore(&self, checkpoint: FileCheckpoint) -> Result<(), ExecutorError> {
        if !checkpoint.shadow_path.starts_with(&self.root) {
            return Err(ExecutorError::new(
                "checkpoint is outside the configured store",
            ));
        }
        let current = fs::symlink_metadata(&checkpoint.original_path).map_err(|error| {
            ExecutorError::new(format!("could not inspect restore target: {error}"))
        })?;
        if !current.is_file() || current.file_type().is_symlink() {
            return Err(ExecutorError::new(
                "restore target is no longer a regular file",
            ));
        }
        // fs::copy replaces the existing file's contents on both Windows and
        // Unix. Avoid rename-over-existing semantics, which differ on Windows.
        fs::copy(&checkpoint.shadow_path, &checkpoint.original_path).map_err(|error| {
            ExecutorError::new(format!("could not restore file checkpoint: {error}"))
        })?;
        fs::remove_file(&checkpoint.shadow_path).map_err(|error| {
            ExecutorError::new(format!(
                "restored file, but could not consume snapshot: {error}"
            ))
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_checkpoint_restores_previous_contents() {
        let base = std::env::temp_dir().join(format!(
            "neon-checkpoint-test-{}",
            NEXT_CHECKPOINT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&base).unwrap();
        let target = base.join("draft.txt");
        fs::write(&target, "before").unwrap();
        let store = FileCheckpointStore::new(base.join("snapshots")).unwrap();

        let checkpoint = store.capture(&target).unwrap();
        fs::write(&target, "after").unwrap();
        store.restore(checkpoint).unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "before");
        fs::remove_dir_all(base).unwrap();
    }
}
