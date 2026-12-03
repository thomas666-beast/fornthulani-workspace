//! Session persistence.

use std::collections::HashMap;
use std::sync::Mutex;

/// One persisted session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRecord {
    /// JSON object with the session data.
    pub data: String,
    /// Unix seconds. Used for the absolute lifetime.
    pub created_at: u64,
    /// Unix seconds. Idle expiry; pushed forward on activity.
    pub expires_at: u64,
}

/// Error from a store. Turned into a 500 (details logged, never sent).
#[derive(Debug)]
pub struct StoreError(pub String);

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "session store: {}", self.0)
    }
}

impl std::error::Error for StoreError {}

/// A database for sessions.
///
/// `key` is **not** the session id from the cookie: it is the SHA-256 of
/// it (64 hex chars). A database leak therefore does not let anyone
/// hijack live sessions.
///
/// Implement this for Postgres/MySQL/Redis/... A durable SQLite
/// implementation ships behind the `sqlite` feature.
pub trait SessionStore: Send + Sync + 'static {
    fn load(&self, key: &str) -> Result<Option<SessionRecord>, StoreError>;
    /// Insert or replace.
    fn save(&self, key: &str, record: &SessionRecord) -> Result<(), StoreError>;
    fn delete(&self, key: &str) -> Result<(), StoreError>;
    /// Remove every session with `expires_at <= now`. Returns how many.
    fn delete_expired(&self, now: u64) -> Result<usize, StoreError>;
}

/// In-process store: for tests and single-instance development only.
/// Sessions are lost on restart.
#[derive(Default)]
pub struct MemoryStore {
    map: Mutex<HashMap<String, SessionRecord>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.map.lock().map(|m| m.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl SessionStore for MemoryStore {
    fn load(&self, key: &str) -> Result<Option<SessionRecord>, StoreError> {
        Ok(self
            .map
            .lock()
            .map_err(|_| StoreError("poisoned".into()))?
            .get(key)
            .cloned())
    }

    fn save(&self, key: &str, record: &SessionRecord) -> Result<(), StoreError> {
        self.map
            .lock()
            .map_err(|_| StoreError("poisoned".into()))?
            .insert(key.to_string(), record.clone());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), StoreError> {
        self.map
            .lock()
            .map_err(|_| StoreError("poisoned".into()))?
            .remove(key);
        Ok(())
    }

    fn delete_expired(&self, now: u64) -> Result<usize, StoreError> {
        let mut m = self.map.lock().map_err(|_| StoreError("poisoned".into()))?;
        let before = m.len();
        m.retain(|_, r| r.expires_at > now);
        Ok(before - m.len())
    }
}

#[cfg(feature = "sqlite")]
pub use sqlite::SqliteStore;

#[cfg(feature = "sqlite")]
mod sqlite {
    use super::*;
    use rusqlite::{Connection, OptionalExtension, params};
    use std::path::Path;

    /// Durable session store on SQLite (WAL mode).
    ///
    /// ```ignore
    /// let store = SqliteStore::open("sessions.db")?;
    /// ```
    pub struct SqliteStore {
        conn: Mutex<Connection>,
    }

    fn err(e: rusqlite::Error) -> StoreError {
        StoreError(e.to_string())
    }

    impl SqliteStore {
        pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
            Self::init(Connection::open(path).map_err(err)?)
        }

        pub fn in_memory() -> Result<Self, StoreError> {
            Self::init(Connection::open_in_memory().map_err(err)?)
        }

        /// Use an existing connection (shares the app's database file).
        pub fn from_connection(conn: Connection) -> Result<Self, StoreError> {
            Self::init(conn)
        }

        fn init(conn: Connection) -> Result<Self, StoreError> {
            // journal_mode returns a row, so query it rather than execute.
            let _: String = conn
                .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))
                .map_err(err)?;
            conn.execute_batch(
                "PRAGMA busy_timeout = 5000;
                 CREATE TABLE IF NOT EXISTS fth_sessions (
                     id         TEXT PRIMARY KEY NOT NULL,
                     data       TEXT NOT NULL,
                     created_at INTEGER NOT NULL,
                     expires_at INTEGER NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS fth_sessions_expires
                     ON fth_sessions (expires_at);",
            )
            .map_err(err)?;
            Ok(Self {
                conn: Mutex::new(conn),
            })
        }

        fn conn(&self) -> Result<std::sync::MutexGuard<'_, Connection>, StoreError> {
            self.conn.lock().map_err(|_| StoreError("poisoned".into()))
        }
    }

    impl SessionStore for SqliteStore {
        fn load(&self, key: &str) -> Result<Option<SessionRecord>, StoreError> {
            self.conn()?
                .query_row(
                    "SELECT data, created_at, expires_at FROM fth_sessions WHERE id = ?1",
                    params![key],
                    |r| {
                        Ok(SessionRecord {
                            data: r.get(0)?,
                            created_at: r.get::<_, i64>(1)? as u64,
                            expires_at: r.get::<_, i64>(2)? as u64,
                        })
                    },
                )
                .optional()
                .map_err(err)
        }

        fn save(&self, key: &str, rec: &SessionRecord) -> Result<(), StoreError> {
            self.conn()?
                .execute(
                    "INSERT INTO fth_sessions (id, data, created_at, expires_at)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(id) DO UPDATE SET
                         data = excluded.data, expires_at = excluded.expires_at",
                    params![key, rec.data, rec.created_at as i64, rec.expires_at as i64],
                )
                .map(|_| ())
                .map_err(err)
        }

        fn delete(&self, key: &str) -> Result<(), StoreError> {
            self.conn()?
                .execute("DELETE FROM fth_sessions WHERE id = ?1", params![key])
                .map(|_| ())
                .map_err(err)
        }

        fn delete_expired(&self, now: u64) -> Result<usize, StoreError> {
            self.conn()?
                .execute(
                    "DELETE FROM fth_sessions WHERE expires_at <= ?1",
                    params![now as i64],
                )
                .map_err(err)
        }
    }
}
