//! Per-item and task-level rollback coordinator over executor checkpoint adapters.
use crate::store::HarnessStore;
use neon_executor::{
    checkpoint::{FileCheckpoint, FileCheckpointStore, StateCheckpointAdapter},
    ExecutorError,
};
use std::{
    collections::HashMap,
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
        if !self.records.contains_key(&key) {
            self.order.push(key.clone());
        }
        self.records.entry(key).or_default().push(record);
    }

    pub fn undo_item(&mut self, task: &str, item: &str) -> Result<bool, ExecutorError> {
        let key = UndoItemKey {
            task_id: task.into(),
            item_id: item.into(),
        };
        let Some(records) = self.records.remove(&key) else {
            return Ok(false);
        };
        for record in records.into_iter().rev() {
            self.restore(record)?;
        }
        self.order.retain(|entry| entry != &key);
        Ok(true)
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
            if let Some(records) = self.records.remove(&key) {
                for record in records.into_iter().rev() {
                    self.restore(record)?;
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
