//! Local, OS-neutral persistence for session context, checkpoints, preferences and skills.
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("SQLite operation failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("stored JSON is invalid: {0}")]
    Json(#[from] serde_json::Error),
    #[error("store lock is poisoned")]
    LockPoisoned,
    #[error("key must not be empty")]
    EmptyKey,
}

#[derive(Clone)]
pub struct HarnessStore {
    connection: Arc<Mutex<Connection>>,
}

impl HarnessStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::from_connection(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(connection: Connection) -> Result<Self, StoreError> {
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS session_context (
                session_id TEXT NOT NULL,
                context_key TEXT NOT NULL,
                value_json TEXT NOT NULL,
                updated_at_ms INTEGER NOT NULL,
                PRIMARY KEY(session_id, context_key)
            );
            CREATE TABLE IF NOT EXISTS undo_checkpoints (
                checkpoint_id TEXT PRIMARY KEY,
                task_id TEXT NOT NULL,
                item_id TEXT NOT NULL,
                kind TEXT NOT NULL,
                metadata_json TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS undo_task_order
                ON undo_checkpoints(task_id, created_at_ms);
            CREATE TABLE IF NOT EXISTS user_preferences (
                preference_key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL,
                updated_at_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS learned_skills (
                skill_id TEXT PRIMARY KEY,
                definition_json TEXT NOT NULL,
                confidence REAL NOT NULL,
                updated_at_ms INTEGER NOT NULL
            );",
        )?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    fn connection(&self) -> Result<std::sync::MutexGuard<'_, Connection>, StoreError> {
        self.connection.lock().map_err(|_| StoreError::LockPoisoned)
    }

    pub fn put_session_context<T: serde::Serialize>(
        &self,
        session: &str,
        key: &str,
        value: &T,
        now_ms: u64,
    ) -> Result<(), StoreError> {
        if session.is_empty() || key.is_empty() {
            return Err(StoreError::EmptyKey);
        }
        let json = serde_json::to_string(value)?;
        self.connection()?.execute(
            "INSERT INTO session_context VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(session_id, context_key) DO UPDATE SET
             value_json=excluded.value_json, updated_at_ms=excluded.updated_at_ms",
            params![session, key, json, now_ms],
        )?;
        Ok(())
    }

    pub fn get_session_context<T: serde::de::DeserializeOwned>(
        &self,
        session: &str,
        key: &str,
    ) -> Result<Option<T>, StoreError> {
        let raw: Option<String> = self
            .connection()?
            .query_row(
                "SELECT value_json FROM session_context
                 WHERE session_id=?1 AND context_key=?2",
                params![session, key],
                |row| row.get(0),
            )
            .optional()?;
        raw.map(|value| serde_json::from_str(&value).map_err(StoreError::from))
            .transpose()
    }

    pub fn put_checkpoint<T: serde::Serialize>(
        &self,
        id: &str,
        task: &str,
        item: &str,
        kind: &str,
        metadata: &T,
        now_ms: u64,
    ) -> Result<(), StoreError> {
        if id.is_empty() || task.is_empty() || item.is_empty() {
            return Err(StoreError::EmptyKey);
        }
        self.connection()?.execute(
            "INSERT OR REPLACE INTO undo_checkpoints
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                task,
                item,
                kind,
                serde_json::to_string(metadata)?,
                now_ms
            ],
        )?;
        Ok(())
    }

    pub fn checkpoints_for_task(&self, task: &str) -> Result<Vec<StoredCheckpoint>, StoreError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT checkpoint_id, task_id, item_id, kind, metadata_json, created_at_ms
             FROM undo_checkpoints WHERE task_id=?1
             ORDER BY created_at_ms DESC, checkpoint_id DESC",
        )?;
        let rows = statement.query_map([task], |row| {
            Ok(StoredCheckpoint {
                checkpoint_id: row.get(0)?,
                task_id: row.get(1)?,
                item_id: row.get(2)?,
                kind: row.get(3)?,
                metadata_json: row.get(4)?,
                created_at_ms: row.get(5)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    pub fn remove_checkpoint(&self, id: &str) -> Result<(), StoreError> {
        self.connection()?
            .execute("DELETE FROM undo_checkpoints WHERE checkpoint_id=?1", [id])?;
        Ok(())
    }

    pub fn set_preference<T: serde::Serialize>(
        &self,
        key: &str,
        value: &T,
        now_ms: u64,
    ) -> Result<(), StoreError> {
        if key.is_empty() {
            return Err(StoreError::EmptyKey);
        }
        self.connection()?.execute(
            "INSERT INTO user_preferences VALUES (?1, ?2, ?3)
             ON CONFLICT(preference_key) DO UPDATE SET
             value_json=excluded.value_json, updated_at_ms=excluded.updated_at_ms",
            params![key, serde_json::to_string(value)?, now_ms],
        )?;
        Ok(())
    }

    pub fn preference<T: serde::de::DeserializeOwned>(
        &self,
        key: &str,
    ) -> Result<Option<T>, StoreError> {
        let raw: Option<String> = self
            .connection()?
            .query_row(
                "SELECT value_json FROM user_preferences WHERE preference_key=?1",
                [key],
                |row| row.get(0),
            )
            .optional()?;
        raw.map(|value| serde_json::from_str(&value).map_err(StoreError::from))
            .transpose()
    }

    pub fn learn_skill<T: serde::Serialize>(
        &self,
        id: &str,
        definition: &T,
        confidence: f64,
        now_ms: u64,
    ) -> Result<(), StoreError> {
        if id.is_empty() {
            return Err(StoreError::EmptyKey);
        }
        let confidence = confidence.clamp(0.0, 1.0);
        self.connection()?.execute(
            "INSERT INTO learned_skills VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(skill_id) DO UPDATE SET
             definition_json=excluded.definition_json,
             confidence=excluded.confidence, updated_at_ms=excluded.updated_at_ms",
            params![id, serde_json::to_string(definition)?, confidence, now_ms],
        )?;
        Ok(())
    }

    pub fn skill<T: serde::de::DeserializeOwned>(
        &self,
        id: &str,
    ) -> Result<Option<LearnedSkill<T>>, StoreError> {
        let raw: Option<(String, f64, u64)> = self
            .connection()?
            .query_row(
                "SELECT definition_json, confidence, updated_at_ms
                 FROM learned_skills WHERE skill_id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        raw.map(|(json, confidence, updated_at_ms)| {
            Ok(LearnedSkill {
                definition: serde_json::from_str(&json)?,
                confidence,
                updated_at_ms,
            })
        })
        .transpose()
    }

    /// Loads sqlite-vec as an optional SQLite extension. The extension is not
    /// required for the core store or its exact-key retrieval paths.
    #[cfg(feature = "sqlite-vec")]
    pub fn load_optional_vector_extension(
        &self,
        extension_path: impl AsRef<Path>,
    ) -> Result<(), StoreError> {
        let connection = self.connection()?;
        // SQLite extensions are opt-in and loaded only from a caller-selected path.
        unsafe { connection.load_extension(extension_path, None)? };
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCheckpoint {
    pub checkpoint_id: String,
    pub task_id: String,
    pub item_id: String,
    pub kind: String,
    pub metadata_json: String,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LearnedSkill<T> {
    pub definition: T,
    pub confidence: f64,
    pub updated_at_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_context_preferences_and_skills() {
        let store = HarnessStore::open_in_memory().unwrap();
        store
            .put_session_context("s1", "active-document", &"paper.pdf", 1)
            .unwrap();
        assert_eq!(
            store
                .get_session_context::<String>("s1", "active-document")
                .unwrap()
                .as_deref(),
            Some("paper.pdf")
        );

        store.set_preference("autonomy", &"preview", 2).unwrap();
        assert_eq!(
            store.preference::<String>("autonomy").unwrap().as_deref(),
            Some("preview")
        );

        store
            .learn_skill(
                "summarize-pdf",
                &serde_json::json!({"steps": ["select", "summarize"]}),
                0.8,
                3,
            )
            .unwrap();
        assert_eq!(
            store
                .skill::<serde_json::Value>("summarize-pdf")
                .unwrap()
                .unwrap()
                .confidence,
            0.8
        );
    }
}
