//! Per-item and task-level rollback coordinator over executor checkpoint adapters.
use crate::store::HarnessStore;
use neon_executor::{
    ExecutorError,
    checkpoint::{FileCheckpoint, FileCheckpointStore, StateCheckpointAdapter},
};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static CHECKPOINT_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UndoItemKey {
    pub task_id: String,
    pub item_id: String,
}

#[derive(Clone)]
enum UndoRecord {
    File(FileCheckpoint),
    State {
        id: String,
        target: String,
        snapshot: Vec<u8>,
    },
}

pub struct UndoManager<S: StateCheckpointAdapter> {
    files: FileCheckpointStore,
    state: S,
    store: Option<HarnessStore>,
    records: HashMap<UndoItemKey, Vec<UndoRecord>>,
    order: Vec<UndoItemKey>,
}

impl<S: StateCheckpointAdapter> UndoManager<S> {
    pub fn new(files: FileCheckpointStore, state: S) -> Self {
        Self {
            files,
            state,
            store: None,
            records: HashMap::new(),
            order: Vec::new(),
        }
    }

    pub fn with_store(files: FileCheckpointStore, state: S, store: HarnessStore) -> Self {
        Self {
            files,
            state,
            store: Some(store),
            records: HashMap::new(),
            order: Vec::new(),
        }
    }

    pub fn checkpoint_file(
        &mut self,
        task: &str,
        item: &str,
        path: impl AsRef<Path>,
    ) -> Result<String, ExecutorError> {
        let checkpoint = self.files.capture(path)?;
        let id = checkpoint.id.as_str().to_owned();
        if let Some(store) = &self.store {
            let metadata = serde_json::json!({
                "original_path": checkpoint.original_path.to_string_lossy(),
                "checkpoint_id": id
            });
            store
                .put_checkpoint(&id, task, item, "file", &metadata, now_ms())
                .map_err(|error| ExecutorError::new(error.to_string()))?;
        }
        self.push(
            UndoItemKey {
                task_id: task.into(),
                item_id: item.into(),
            },
            UndoRecord::File(checkpoint),
        );
        Ok(id)
    }

    pub fn checkpoint_state(
        &mut self,
        task: &str,
        item: &str,
        target: &str,
    ) -> Result<(), ExecutorError> {
        let snapshot = self.state.capture_state(target)?;
        let sequence = CHECKPOINT_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let id = format!("state-{task}-{item}-{}-{sequence}", now_ms());
        if let Some(store) = &self.store {
            let metadata =
                serde_json::json!({ "target": target, "snapshot_bytes": snapshot.clone() });
            store
                .put_checkpoint(&id, task, item, "state", &metadata, now_ms())
                .map_err(|error| ExecutorError::new(error.to_string()))?;
        }
        self.push(
            UndoItemKey {
                task_id: task.into(),
                item_id: item.into(),
            },
            UndoRecord::State {
                id,
                target: target.into(),
                snapshot,
            },
        );
        Ok(())
    }

    fn push(&mut self, key: UndoItemKey, record: UndoRecord) {
        match self.records.entry(key.clone()) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                entry.get_mut().push(record);
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                self.order.push(key);
                entry.insert(vec![record]);
            }
        }
    }

    pub fn undo_item(&mut self, task: &str, item: &str) -> Result<bool, ExecutorError> {
        let key = UndoItemKey {
            task_id: task.into(),
            item_id: item.into(),
        };
        let Some(mut pending) = self.records.remove(&key) else {
            return Ok(false);
        };
        while let Some(record) = pending.pop() {
            if let Err(error) = self.restore(record.clone()) {
                pending.push(record);
                self.records.insert(key, pending);
                return Err(error);
            }
        }
        self.order.retain(|entry| entry != &key);
        Ok(true)
    }

    /// Restores SQLite-indexed checkpoints in reverse creation order. This
    /// supports recovery after a harness restart, when the in-memory item map
    /// is empty but executor shadow files and checkpoint metadata still exist.
    pub fn undo_persisted_task(&mut self, task: &str) -> Result<usize, ExecutorError> {
        let store = self
            .store
            .as_ref()
            .ok_or_else(|| ExecutorError::new("persistent undo requires a HarnessStore"))?;
        let checkpoints = store
            .checkpoints_for_task(task)
            .map_err(|error| ExecutorError::new(error.to_string()))?;
        let mut restored_items = HashSet::new();

        for checkpoint in checkpoints {
            match checkpoint.kind.as_str() {
                "file" => {
                    let metadata: FileCheckpointMetadata =
                        serde_json::from_str(&checkpoint.metadata_json)
                            .map_err(|error| ExecutorError::new(error.to_string()))?;
                    if metadata.checkpoint_id != checkpoint.checkpoint_id {
                        return Err(ExecutorError::new(
                            "persisted file checkpoint identifier mismatch",
                        ));
                    }
                    let reopened = self
                        .files
                        .reopen(&metadata.checkpoint_id, metadata.original_path)?;
                    self.files.restore(reopened)?;
                }
                "state" => {
                    let metadata: StateCheckpointMetadata =
                        serde_json::from_str(&checkpoint.metadata_json)
                            .map_err(|error| ExecutorError::new(error.to_string()))?;
                    self.state
                        .restore_state(&metadata.target, &metadata.snapshot_bytes)?;
                }
                _ => {
                    return Err(ExecutorError::new("unknown persisted checkpoint kind"));
                }
            }
            store
                .remove_checkpoint(&checkpoint.checkpoint_id)
                .map_err(|error| ExecutorError::new(error.to_string()))?;
            restored_items.insert(checkpoint.item_id);
        }

        self.records.retain(|key, _| key.task_id != task);
        self.order.retain(|key| key.task_id != task);
        Ok(restored_items.len())
    }

    pub fn undo_task(&mut self, task: &str) -> Result<usize, ExecutorError> {
        let keys: Vec<_> = self
            .order
            .iter()
            .filter(|key| key.task_id == task)
            .cloned()
            .collect();
        let mut restored = 0;
        for key in keys.into_iter().rev() {
            if let Some(mut pending) = self.records.remove(&key) {
                while let Some(record) = pending.pop() {
                    if let Err(error) = self.restore(record.clone()) {
                        pending.push(record);
                        self.records.insert(key, pending);
                        return Err(error);
                    }
                }
                restored += 1;
            }
        }
        self.order.retain(|key| key.task_id != task);
        Ok(restored)
    }

    fn restore(&mut self, record: UndoRecord) -> Result<(), ExecutorError> {
        let id = match record {
            UndoRecord::File(checkpoint) => {
                let id = checkpoint.id.as_str().to_owned();
                self.files.restore(checkpoint)?;
                id
            }
            UndoRecord::State {
                id,
                target,
                snapshot,
            } => {
                self.state.restore_state(&target, &snapshot)?;
                id
            }
        };
        if let Some(store) = &self.store {
            store
                .remove_checkpoint(&id)
                .map_err(|error| ExecutorError::new(error.to_string()))?;
        }
        Ok(())
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Deserialize)]
struct FileCheckpointMetadata {
    checkpoint_id: String,
    original_path: String,
}

#[derive(Deserialize)]
struct StateCheckpointMetadata {
    target: String,
    snapshot_bytes: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct NoopState;

    impl StateCheckpointAdapter for NoopState {
        fn capture_state(&mut self, _target: &str) -> Result<Vec<u8>, ExecutorError> {
            Ok(Vec::new())
        }

        fn restore_state(&mut self, _target: &str, _snapshot: &[u8]) -> Result<(), ExecutorError> {
            Ok(())
        }
    }

    #[test]
    fn persisted_file_undo_survives_manager_restart() {
        let root = std::env::temp_dir().join(format!(
            "neon-undo-test-{}",
            CHECKPOINT_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).unwrap();
        let target = root.join("document.txt");
        fs::write(&target, "before").unwrap();

        let store = HarnessStore::open_in_memory().unwrap();
        {
            let files = FileCheckpointStore::new(root.join("snapshots")).unwrap();
            let mut manager = UndoManager::with_store(files, NoopState, store.clone());
            manager
                .checkpoint_file("task-1", "item-1", &target)
                .unwrap();
        }

        fs::write(&target, "after").unwrap();
        {
            let files = FileCheckpointStore::new(root.join("snapshots")).unwrap();
            let mut manager = UndoManager::with_store(files, NoopState, store);
            assert_eq!(manager.undo_persisted_task("task-1").unwrap(), 1);
        }

        assert_eq!(fs::read_to_string(&target).unwrap(), "before");
        fs::remove_dir_all(root).unwrap();
    }
}
