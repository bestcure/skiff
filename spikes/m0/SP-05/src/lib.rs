use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Row, SqlitePool};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio::sync::{broadcast, Mutex};
use uuid::Uuid;

#[cfg(not(windows))]
static IN_PROCESS_DB_LOCKS: std::sync::OnceLock<StdMutex<std::collections::HashSet<PathBuf>>> =
    std::sync::OnceLock::new();

#[cfg(not(windows))]
static IN_PROCESS_BACKUP_LOCKS: std::sync::OnceLock<StdMutex<std::collections::HashSet<PathBuf>>> =
    std::sync::OnceLock::new();

/// Backup-store-level exclusive OS lock keyed by the canonicalized backup store directory
/// (resolving `..`, relative segments, mixed case, and NTFS junctions/symlinks to prevent
/// path-alias bypasses). Automatically released by the OS on Drop or process abort/kill.
pub struct BackupStoreLock {
    lock_file: Option<std::fs::File>,
    canonical_lock_path: PathBuf,
    #[cfg(not(windows))]
    held: bool,
}

impl BackupStoreLock {
    fn canonical_lock_path(lock_dir: &Path) -> std::io::Result<PathBuf> {
        std::fs::create_dir_all(lock_dir)?;
        let canon = std::fs::canonicalize(lock_dir)?;
        Ok(canon.join(".backup-store.lock"))
    }

    pub fn canonical_path(&self) -> &Path {
        &self.canonical_lock_path
    }

    pub fn try_acquire(lock_dir: &Path) -> std::io::Result<Self> {
        let lock_path = Self::canonical_lock_path(lock_dir)?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let file = std::fs::OpenOptions::new()
                .create(true)
                .read(true)
                .write(true)
                .share_mode(0)
                .open(&lock_path)?;
            Ok(Self {
                lock_file: Some(file),
                canonical_lock_path: lock_path,
            })
        }
        #[cfg(not(windows))]
        {
            let set = IN_PROCESS_BACKUP_LOCKS.get_or_init(|| StdMutex::new(Default::default()));
            {
                let mut guard = set.lock().unwrap();
                if guard.contains(&lock_path) {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::WouldBlock,
                        format!(
                            "backup store '{}' already locked in-process",
                            lock_path.display()
                        ),
                    ));
                }
                guard.insert(lock_path.clone());
            }

            #[cfg(unix)]
            let file = {
                use std::os::unix::fs::OpenOptionsExt;
                use std::os::unix::io::AsRawFd;

                let remove_in_process = || {
                    if let Ok(mut guard) = set.lock() {
                        guard.remove(&lock_path);
                    }
                };

                let opened = match std::fs::OpenOptions::new()
                    .create(true)
                    .read(true)
                    .write(true)
                    .truncate(false)
                    .mode(0o600)
                    .custom_flags(libc::O_NOFOLLOW)
                    .open(&lock_path)
                {
                    Ok(f) => f,
                    Err(e) => {
                        remove_in_process();
                        return Err(e);
                    }
                };

                if unsafe { libc::fchmod(opened.as_raw_fd(), 0o600) } != 0 {
                    let err = std::io::Error::last_os_error();
                    remove_in_process();
                    return Err(err);
                }

                let rc = unsafe { libc::flock(opened.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
                if rc != 0 {
                    let err = std::io::Error::last_os_error();
                    remove_in_process();
                    if err.kind() == std::io::ErrorKind::WouldBlock
                        || matches!(
                            err.raw_os_error(),
                            Some(c) if c == libc::EWOULDBLOCK || c == libc::EAGAIN
                        )
                    {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::WouldBlock,
                            format!(
                                "backup store '{}' is locked by another process",
                                lock_path.display()
                            ),
                        ));
                    }
                    return Err(err);
                }
                Some(opened)
            };

            #[cfg(not(unix))]
            let file: Option<std::fs::File> = None;

            Ok(Self {
                lock_file: file,
                canonical_lock_path: lock_path,
                held: true,
            })
        }
    }

    pub async fn acquire_with_timeout(
        lock_dir: &Path,
        timeout: Duration,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let start = std::time::Instant::now();
        loop {
            match Self::try_acquire(lock_dir) {
                Ok(lock) => return Ok(lock),
                Err(e)
                    if matches!(e.raw_os_error(), Some(32) | Some(33))
                        || matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::PermissionDenied
                        ) =>
                {
                    if start.elapsed() >= timeout {
                        return Err(format!(
                            "timed out after {:?} waiting for backup store lock '{}': {}",
                            timeout,
                            lock_dir.display(),
                            e
                        )
                        .into());
                    }
                    tokio::time::sleep(Duration::from_millis(15)).await;
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    pub fn release(&mut self) {
        self.lock_file.take();
        #[cfg(not(windows))]
        if self.held {
            self.held = false;
            if let Some(set) = IN_PROCESS_BACKUP_LOCKS.get() {
                if let Ok(mut guard) = set.lock() {
                    guard.remove(&self.canonical_lock_path);
                }
            }
        }
    }
}

impl Drop for BackupStoreLock {
    fn drop(&mut self) {
        self.release();
    }
}

#[doc(hidden)]
#[derive(Default)]
pub struct BackupTestHooks {
    pub abort_before_publish_checkpoint: Option<PathBuf>,
    pub fail_db_publish: bool,
    pub notify_after_blobs_published: Option<Arc<tokio::sync::Notify>>,
    pub pause_before_db_publish: Option<Arc<tokio::sync::Notify>>,
}

struct DbWriteLock {
    lock_file: Option<std::fs::File>,
    #[cfg(not(windows))]
    key: Option<PathBuf>,
}

impl DbWriteLock {
    fn acquire(db_path: &Path) -> Result<Self, sqlx::Error> {
        // CDX-MAC-001: Reject symlink leaf aliases (both existing targets and dangling links)
        // before deriving `.writelock` or opening SQLite so two paths never lock distinct `.writelock`
        // files while mutating the same backing database.
        if let Ok(meta) = std::fs::symlink_metadata(db_path) {
            if meta.file_type().is_symlink() {
                return Err(sqlx::Error::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!(
                        "database path '{}' must not be a symlink leaf alias",
                        db_path.display()
                    ),
                )));
            }
        }
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(sqlx::Error::Io)?;
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let lock_path = PathBuf::from(format!("{}.writelock", db_path.display()));
            let file = std::fs::OpenOptions::new()
                .create(true)
                .read(true)
                .write(true)
                .share_mode(0)
                .open(&lock_path)
                .map_err(|e| {
                    sqlx::Error::Io(std::io::Error::new(
                        e.kind(),
                        format!(
                            "database '{}' is already owned by another PersistenceStore instance: {}",
                            db_path.display(),
                            e
                        ),
                    ))
                })?;
            Ok(Self {
                lock_file: Some(file),
            })
        }
        #[cfg(not(windows))]
        {
            let parent = match db_path.parent() {
                Some(p) if !p.as_os_str().is_empty() => p,
                _ => Path::new("."),
            };
            std::fs::create_dir_all(parent).map_err(sqlx::Error::Io)?;
            let canon_parent = std::fs::canonicalize(parent).map_err(sqlx::Error::Io)?;
            let fname = db_path.file_name().ok_or_else(|| {
                sqlx::Error::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("database path '{}' must include a file name", db_path.display()),
                ))
            })?;
            let mut lock_name = fname.to_os_string();
            lock_name.push(".writelock");
            let lock_path = canon_parent.join(lock_name);

            let set = IN_PROCESS_DB_LOCKS.get_or_init(|| StdMutex::new(Default::default()));
            {
                let mut guard = set.lock().unwrap();
                if guard.contains(&lock_path) {
                    return Err(sqlx::Error::Io(std::io::Error::new(
                        std::io::ErrorKind::WouldBlock,
                        format!(
                            "database '{}' is already owned by another PersistenceStore instance",
                            db_path.display()
                        ),
                    )));
                }
                guard.insert(lock_path.clone());
            }

            #[cfg(unix)]
            let file = {
                use std::os::unix::fs::OpenOptionsExt;
                use std::os::unix::io::AsRawFd;

                let remove_in_process = || {
                    if let Ok(mut guard) = set.lock() {
                        guard.remove(&lock_path);
                    }
                };

                let opened = match std::fs::OpenOptions::new()
                    .create(true)
                    .read(true)
                    .write(true)
                    .truncate(false)
                    .mode(0o600)
                    .custom_flags(libc::O_NOFOLLOW)
                    .open(&lock_path)
                {
                    Ok(f) => f,
                    Err(e) => {
                        remove_in_process();
                        return Err(sqlx::Error::Io(e));
                    }
                };

                if unsafe { libc::fchmod(opened.as_raw_fd(), 0o600) } != 0 {
                    let err = std::io::Error::last_os_error();
                    remove_in_process();
                    return Err(sqlx::Error::Io(err));
                }

                let rc = unsafe { libc::flock(opened.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
                if rc != 0 {
                    let err = std::io::Error::last_os_error();
                    remove_in_process();
                    if err.kind() == std::io::ErrorKind::WouldBlock
                        || matches!(
                            err.raw_os_error(),
                            Some(c) if c == libc::EWOULDBLOCK || c == libc::EAGAIN
                        )
                    {
                        return Err(sqlx::Error::Io(std::io::Error::new(
                            std::io::ErrorKind::WouldBlock,
                            format!(
                                "database '{}' is already owned by another process",
                                db_path.display()
                            ),
                        )));
                    }
                    return Err(sqlx::Error::Io(err));
                }
                Some(opened)
            };

            #[cfg(not(unix))]
            let file: Option<std::fs::File> = None;

            Ok(Self {
                lock_file: file,
                key: Some(lock_path),
            })
        }
    }

    fn release(&mut self) {
        self.lock_file.take();
        #[cfg(not(windows))]
        if let Some(k) = self.key.take() {
            if let Some(set) = IN_PROCESS_DB_LOCKS.get() {
                if let Ok(mut guard) = set.lock() {
                    guard.remove(&k);
                }
            }
        }
    }
}

impl Drop for DbWriteLock {
    fn drop(&mut self) {
        self.release();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainEvent {
    pub host_seq: i64,
    pub event_id: String,
    pub host_id: String,
    pub event_type: String,
    pub correlation_id: String,
    pub causation_id: String,
    pub payload_json: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppendMessageInput {
    pub command_id: String,
    pub correlation_id: String,
    pub causation_id: String,
    pub conversation_id: String,
    pub role: String,
    pub content_text: String,
    pub artifact_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResult {
    pub command_id: String,
    pub deduplicated: bool,
    pub message_id: String,
    pub host_seq: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotConversation {
    pub id: String,
    pub title: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotMessage {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub text_content: Option<String>,
    pub artifact_sha256: Option<String>,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub schema_version: i64,
    pub host_id: String,
    pub snapshot_watermark_seq: i64,
    pub pruned_through_seq: i64,
    pub db_sha256: String,
    pub pinned_artifact_sha256s: Vec<String>,
    pub copied_blob_count: usize,
    pub verified_blob_count: usize,
    pub secrets_excluded: bool,
    pub external_repos_separate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotConversationsPage {
    pub conversations: Vec<SnapshotConversation>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotMessagesPage {
    pub messages: Vec<SnapshotMessage>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ResyncResult {
    DeltaEvents {
        from_seq: i64,
        latest_seq: i64,
        has_more: bool,
        events: Vec<DomainEvent>,
    },
    SnapshotRequired {
        reason: String,
        requested_after_seq: i64,
        pruned_through_seq: i64,
        snapshot_watermark_seq: i64,
        conversations: Vec<SnapshotConversation>,
        conversations_has_more: bool,
        messages: Vec<SnapshotMessage>,
        messages_has_more: bool,
    },
}

#[derive(Clone)]
pub struct PersistenceStore {
    read_pool: SqlitePool,
    write_pool: SqlitePool,
    write_mutex: Arc<Mutex<()>>,
    db_lock: Arc<StdMutex<DbWriteLock>>,
}

impl PersistenceStore {
    pub async fn open(db_path: &Path, read_connections: u32) -> Result<Self, sqlx::Error> {
        let write_lock = DbWriteLock::acquire(db_path)?;

        let write_opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.display()))?
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(Duration::from_millis(5000));

        let write_pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(write_opts)
            .await?;

        let read_opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.display()))?
            .read_only(true)
            .foreign_keys(true)
            .busy_timeout(Duration::from_millis(5000));

        let read_pool = SqlitePoolOptions::new()
            .max_connections(read_connections.max(1))
            .connect_with(read_opts)
            .await?;

        let store = Self {
            read_pool,
            write_pool,
            write_mutex: Arc::new(Mutex::new(())),
            db_lock: Arc::new(StdMutex::new(write_lock)),
        };
        store.init_schema().await?;
        Ok(store)
    }

    pub fn read_pool(&self) -> &SqlitePool {
        &self.read_pool
    }

    pub async fn journal_mode(&self) -> Result<String, sqlx::Error> {
        sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(&self.read_pool)
            .await
    }

    /// Encapsulated batch seeder for SP-05 FTS5 benchmark fixture.
    /// Acquires `write_mutex` so no caller can bypass single-writer serialization.
    pub async fn seed_search_docs_batch(
        &self,
        docs: &[(String, String)],
    ) -> Result<(), sqlx::Error> {
        let _guard = self.write_mutex.lock().await;
        let mut tx = self.write_pool.begin().await?;
        for (msg_id, text) in docs {
            let res = sqlx::query("INSERT INTO search_docs (message_id, content) VALUES (?, ?)")
                .bind(msg_id)
                .bind(text)
                .execute(&mut *tx)
                .await?;
            let doc_id = res.last_insert_rowid();
            sqlx::query("INSERT INTO search_fts_unicode61 (rowid, content) VALUES (?, ?)")
                .bind(doc_id)
                .bind(text)
                .execute(&mut *tx)
                .await?;
            sqlx::query("INSERT INTO search_fts_trigram (rowid, content) VALUES (?, ?)")
                .bind(doc_id)
                .bind(text)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Controlled crash-injection harness helper for `SP-05 --crash-probe`:
    /// opens a serialized transaction, writes uncommitted rows, and immediately aborts.
    pub async fn crash_probe_uncommitted_abort(
        &self,
        host_id: &str,
        conversation_id: &str,
        message_id: &str,
        event_id: &str,
    ) -> Result<(), sqlx::Error> {
        let _guard = self.write_mutex.lock().await;
        let mut tx = self.write_pool.begin().await?;
        sqlx::query(
            "INSERT INTO messages (id, host_id, conversation_id, role, created_seq, created_at_ms) VALUES (?, ?, ?, 'agent', 999, 999)",
        )
        .bind(message_id)
        .bind(host_id)
        .bind(conversation_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO events (event_id, host_id, event_type, correlation_id, causation_id, payload_json, created_at_ms) VALUES (?, ?, 'message.appended', 'c', 'c', '{}', 999)",
        )
        .bind(event_id)
        .bind(host_id)
        .execute(&mut *tx)
        .await?;
        std::process::abort();
    }

    pub async fn close(&self) {
        self.read_pool.close().await;
        self.write_pool.close().await;
        if let Ok(mut guard) = self.db_lock.lock() {
            guard.release();
        }
    }

    async fn bind_or_verify_host_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        host_id: &str,
    ) -> Result<(), sqlx::Error> {
        if host_id.trim().is_empty() {
            return Err(sqlx::Error::Protocol("host_id must not be empty".into()));
        }
        let bound: Option<String> =
            sqlx::query_scalar("SELECT host_id FROM host_identity WHERE singleton = 1")
                .fetch_optional(&mut **tx)
                .await?;
        match bound {
            Some(existing) if existing != host_id => Err(sqlx::Error::Protocol(format!(
                "host_id mismatch: single-host DB is bound to '{}', rejected '{}'",
                existing, host_id
            ))),
            Some(_) => Ok(()),
            None => {
                sqlx::query("INSERT INTO host_identity (singleton, host_id) VALUES (1, ?)")
                    .bind(host_id)
                    .execute(&mut **tx)
                    .await?;
                Ok(())
            }
        }
    }

    async fn verify_host_read<'e, E>(exec: E, host_id: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        if host_id.trim().is_empty() {
            return Err(sqlx::Error::Protocol("host_id must not be empty".into()));
        }
        let bound: Option<String> =
            sqlx::query_scalar("SELECT host_id FROM host_identity WHERE singleton = 1")
                .fetch_optional(exec)
                .await?;
        if let Some(existing) = bound {
            if existing != host_id {
                return Err(sqlx::Error::Protocol(format!(
                    "host_id mismatch: single-host DB is bound to '{}', rejected '{}'",
                    existing, host_id
                )));
            }
        }
        Ok(())
    }

    async fn init_schema(&self) -> Result<(), sqlx::Error> {
        let _guard = self.write_mutex.lock().await;
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS host_identity (
                singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
                host_id TEXT NOT NULL CHECK (length(trim(host_id)) > 0)
            );
            CREATE TABLE IF NOT EXISTS host_state (
                host_id TEXT PRIMARY KEY,
                latest_host_seq INTEGER NOT NULL,
                pruned_through_seq INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS conversations (
                id TEXT PRIMARY KEY,
                host_id TEXT NOT NULL,
                title TEXT NOT NULL,
                created_seq INTEGER NOT NULL DEFAULT 0,
                created_at_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                host_id TEXT NOT NULL,
                conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
                role TEXT NOT NULL,
                created_seq INTEGER NOT NULL DEFAULT 0,
                created_at_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS message_parts (
                id TEXT PRIMARY KEY,
                message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
                part_index INTEGER NOT NULL,
                kind TEXT NOT NULL,
                text_content TEXT,
                artifact_sha256 TEXT
            );
            CREATE TABLE IF NOT EXISTS events (
                host_seq INTEGER PRIMARY KEY AUTOINCREMENT,
                event_id TEXT NOT NULL UNIQUE,
                host_id TEXT NOT NULL,
                event_type TEXT NOT NULL,
                correlation_id TEXT NOT NULL,
                causation_id TEXT NOT NULL,
                payload_json TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS command_receipts (
                host_id TEXT NOT NULL,
                command_id TEXT NOT NULL,
                payload_sha256 TEXT NOT NULL,
                message_id TEXT NOT NULL,
                host_seq INTEGER NOT NULL,
                created_at_ms INTEGER NOT NULL,
                PRIMARY KEY (host_id, command_id)
            );
            CREATE TABLE IF NOT EXISTS artifacts (
                sha256 TEXT PRIMARY KEY,
                size_bytes INTEGER NOT NULL,
                mime_type TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS artifact_refs (
                id TEXT PRIMARY KEY,
                sha256 TEXT NOT NULL REFERENCES artifacts(sha256),
                owner_type TEXT NOT NULL,
                owner_id TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS search_docs (
                doc_id INTEGER PRIMARY KEY AUTOINCREMENT,
                message_id TEXT NOT NULL UNIQUE,
                content TEXT NOT NULL
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS search_fts_unicode61 USING fts5(
                content,
                content='search_docs',
                content_rowid='doc_id',
                tokenize='unicode61'
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS search_fts_trigram USING fts5(
                content,
                content='search_docs',
                content_rowid='doc_id',
                tokenize='trigram'
            );
            CREATE TRIGGER IF NOT EXISTS host_identity_immutable_update
            BEFORE UPDATE ON host_identity
            BEGIN
                SELECT RAISE(ABORT, 'host_identity is immutable once bound');
            END;
            CREATE TRIGGER IF NOT EXISTS conversations_host_guard
            BEFORE INSERT ON conversations
            BEGIN
                SELECT RAISE(ABORT, 'host_id mismatch on conversations')
                WHERE EXISTS (SELECT 1 FROM host_identity WHERE singleton = 1 AND host_id != NEW.host_id);
            END;
            CREATE TRIGGER IF NOT EXISTS messages_host_guard
            BEFORE INSERT ON messages
            BEGIN
                SELECT RAISE(ABORT, 'host_id mismatch on messages')
                WHERE EXISTS (SELECT 1 FROM host_identity WHERE singleton = 1 AND host_id != NEW.host_id);
            END;
            CREATE TRIGGER IF NOT EXISTS events_host_guard
            BEFORE INSERT ON events
            BEGIN
                SELECT RAISE(ABORT, 'host_id mismatch on events')
                WHERE EXISTS (SELECT 1 FROM host_identity WHERE singleton = 1 AND host_id != NEW.host_id);
            END;
            CREATE TRIGGER IF NOT EXISTS receipts_host_guard
            BEFORE INSERT ON command_receipts
            BEGIN
                SELECT RAISE(ABORT, 'host_id mismatch on command_receipts')
                WHERE EXISTS (SELECT 1 FROM host_identity WHERE singleton = 1 AND host_id != NEW.host_id);
            END;
            CREATE TRIGGER IF NOT EXISTS host_state_host_guard
            BEFORE INSERT ON host_state
            BEGIN
                SELECT RAISE(ABORT, 'host_id mismatch on host_state')
                WHERE EXISTS (SELECT 1 FROM host_identity WHERE singleton = 1 AND host_id != NEW.host_id);
            END;
            INSERT OR IGNORE INTO schema_migrations (version, applied_at_ms) VALUES (1, 1);
            "#,
        )
        .execute(&self.write_pool)
        .await?;
        Ok(())
    }

    pub async fn append_message_atomic(
        &self,
        host_id: &str,
        input: &AppendMessageInput,
        bus: Option<&broadcast::Sender<DomainEvent>>,
        simulate_rollback: bool,
    ) -> Result<CommandResult, sqlx::Error> {
        // Strict single-writer lock held across BEGIN -> COMMIT -> ordered broadcast dispatch
        let _guard = self.write_mutex.lock().await;
        let mut tx = self.write_pool.begin().await?;
        Self::bind_or_verify_host_tx(&mut tx, host_id).await?;

        let payload_digest = sha256_bytes(
            serde_json::json!({
                "conversation_id": input.conversation_id,
                "role": input.role,
                "content_text": input.content_text,
                "artifact_sha256": input.artifact_sha256,
            })
            .to_string()
            .as_bytes(),
        );

        if let Some(existing) = sqlx::query(
            "SELECT command_id, payload_sha256, message_id, host_seq FROM command_receipts WHERE host_id = ? AND command_id = ?",
        )
        .bind(host_id)
        .bind(&input.command_id)
        .fetch_optional(&mut *tx)
        .await?
        {
            let prev_digest: String = existing.get("payload_sha256");
            if prev_digest != payload_digest {
                tx.rollback().await?;
                return Err(sqlx::Error::Protocol(format!(
                    "command_id '{}' reused with different payload on host '{}'",
                    input.command_id, host_id
                )));
            }
            let res = CommandResult {
                command_id: existing.get("command_id"),
                deduplicated: true,
                message_id: existing.get("message_id"),
                host_seq: existing.get("host_seq"),
            };
            tx.commit().await?;
            return Ok(res);
        }

        let ts = now_ms();
        let msg_id = Uuid::now_v7().to_string();
        let part_id = Uuid::now_v7().to_string();
        let event_id = Uuid::now_v7().to_string();

        let payload_json = serde_json::json!({
            "conversation_id": input.conversation_id,
            "message_id": msg_id,
            "role": input.role,
        })
        .to_string();

        let ev_res = sqlx::query(
            "INSERT INTO events (event_id, host_id, event_type, correlation_id, causation_id, payload_json, created_at_ms) VALUES (?, ?, 'message.appended', ?, ?, ?, ?)",
        )
        .bind(&event_id)
        .bind(host_id)
        .bind(&input.correlation_id)
        .bind(&input.causation_id)
        .bind(&payload_json)
        .bind(ts)
        .execute(&mut *tx)
        .await?;

        let host_seq = ev_res.last_insert_rowid();

        sqlx::query(
            "INSERT OR IGNORE INTO conversations (id, host_id, title, created_seq, created_at_ms) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&input.conversation_id)
        .bind(host_id)
        .bind("Spike Conversation")
        .bind(host_seq)
        .bind(ts)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO messages (id, host_id, conversation_id, role, created_seq, created_at_ms) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&msg_id)
        .bind(host_id)
        .bind(&input.conversation_id)
        .bind(&input.role)
        .bind(host_seq)
        .bind(ts)
        .execute(&mut *tx)
        .await?;

        if let Some(sha) = &input.artifact_sha256 {
            sqlx::query("INSERT OR IGNORE INTO artifacts (sha256, size_bytes, mime_type) VALUES (?, 128, 'application/octet-stream')")
                .bind(sha)
                .execute(&mut *tx)
                .await?;
            sqlx::query("INSERT INTO artifact_refs (id, sha256, owner_type, owner_id) VALUES (?, ?, 'message_part', ?)")
                .bind(Uuid::now_v7().to_string())
                .bind(sha)
                .bind(&part_id)
                .execute(&mut *tx)
                .await?;
        }

        sqlx::query(
            "INSERT INTO message_parts (id, message_id, part_index, kind, text_content, artifact_sha256) VALUES (?, ?, 0, 'text', ?, ?)",
        )
        .bind(&part_id)
        .bind(&msg_id)
        .bind(&input.content_text)
        .bind(&input.artifact_sha256)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO host_state (host_id, latest_host_seq, pruned_through_seq)
            VALUES (?, ?, 0)
            ON CONFLICT(host_id) DO UPDATE SET
                latest_host_seq = MAX(host_state.latest_host_seq, excluded.latest_host_seq)
            "#,
        )
        .bind(host_id)
        .bind(host_seq)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO command_receipts (host_id, command_id, payload_sha256, message_id, host_seq, created_at_ms) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(host_id)
        .bind(&input.command_id)
        .bind(&payload_digest)
        .bind(&msg_id)
        .bind(host_seq)
        .bind(ts)
        .execute(&mut *tx)
        .await?;

        if simulate_rollback {
            tx.rollback().await?;
            return Err(sqlx::Error::Protocol("simulated rollback".into()));
        }

        tx.commit().await?;

        if let Some(sender) = bus {
            let _ = sender.send(DomainEvent {
                host_seq,
                event_id,
                host_id: host_id.to_string(),
                event_type: "message.appended".to_string(),
                correlation_id: input.correlation_id.clone(),
                causation_id: input.causation_id.clone(),
                payload_json,
                created_at_ms: ts,
            });
        }

        Ok(CommandResult {
            command_id: input.command_id.clone(),
            deduplicated: false,
            message_id: msg_id,
            host_seq,
        })
    }

    pub async fn prune_events_through(
        &self,
        host_id: &str,
        through_seq: i64,
    ) -> Result<u64, sqlx::Error> {
        let _guard = self.write_mutex.lock().await;
        let mut tx = self.write_pool.begin().await?;
        Self::bind_or_verify_host_tx(&mut tx, host_id).await?;

        let current_latest: i64 = sqlx::query_scalar(
            "SELECT COALESCE((SELECT latest_host_seq FROM host_state WHERE host_id = ?), 0)",
        )
        .bind(host_id)
        .fetch_one(&mut *tx)
        .await?;
        let effective_through = through_seq.max(0).min(current_latest);

        let del = sqlx::query("DELETE FROM events WHERE host_id = ? AND host_seq <= ?")
            .bind(host_id)
            .bind(effective_through)
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            r#"
            INSERT INTO host_state (host_id, latest_host_seq, pruned_through_seq)
            VALUES (?, ?, ?)
            ON CONFLICT(host_id) DO UPDATE SET
                pruned_through_seq = MAX(host_state.pruned_through_seq, excluded.pruned_through_seq)
            "#,
        )
        .bind(host_id)
        .bind(current_latest)
        .bind(effective_through)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(del.rows_affected())
    }

    pub async fn resync_from_cursor(
        &self,
        host_id: &str,
        requested_after_seq: i64,
        page_limit: i64,
    ) -> Result<ResyncResult, sqlx::Error> {
        let limit = page_limit.clamp(1, 500);
        // Consistent read transaction across host_identity, host_state, events, and snapshot tables
        let mut tx = self.read_pool.begin().await?;
        Self::verify_host_read(&mut *tx, host_id).await?;

        let state_row = sqlx::query(
            "SELECT latest_host_seq, pruned_through_seq FROM host_state WHERE host_id = ?",
        )
        .bind(host_id)
        .fetch_optional(&mut *tx)
        .await?;

        let (latest_seq, pruned_through_seq): (i64, i64) = match state_row {
            Some(r) => (r.get("latest_host_seq"), r.get("pruned_through_seq")),
            None => (0, 0),
        };

        if pruned_through_seq > 0 && requested_after_seq < pruned_through_seq {
            let conv_rows = sqlx::query(
                "SELECT id, title, created_at_ms FROM conversations WHERE host_id = ? AND created_seq <= ? ORDER BY created_at_ms ASC, id ASC LIMIT ?",
            )
            .bind(host_id)
            .bind(latest_seq)
            .bind(limit + 1)
            .fetch_all(&mut *tx)
            .await?;
            let conversations_has_more = (conv_rows.len() as i64) > limit;
            let conversations = conv_rows
                .into_iter()
                .take(limit as usize)
                .map(|r| SnapshotConversation {
                    id: r.get("id"),
                    title: r.get("title"),
                    created_at_ms: r.get("created_at_ms"),
                })
                .collect();

            let msg_rows = sqlx::query(
                r#"
                SELECT m.id, m.conversation_id, m.role, m.created_at_ms, mp.text_content, mp.artifact_sha256
                FROM messages m
                LEFT JOIN message_parts mp ON mp.message_id = m.id AND mp.part_index = 0
                WHERE m.host_id = ? AND m.created_seq <= ?
                ORDER BY m.created_at_ms ASC, m.id ASC
                LIMIT ?
                "#,
            )
            .bind(host_id)
            .bind(latest_seq)
            .bind(limit + 1)
            .fetch_all(&mut *tx)
            .await?;
            let messages_has_more = (msg_rows.len() as i64) > limit;
            let messages = msg_rows
                .into_iter()
                .take(limit as usize)
                .map(|r| SnapshotMessage {
                    id: r.get("id"),
                    conversation_id: r.get("conversation_id"),
                    role: r.get("role"),
                    text_content: r.get("text_content"),
                    artifact_sha256: r.get("artifact_sha256"),
                    created_at_ms: r.get("created_at_ms"),
                })
                .collect();

            tx.commit().await?;
            return Ok(ResyncResult::SnapshotRequired {
                reason: "cursor_pruned".to_string(),
                requested_after_seq,
                pruned_through_seq,
                snapshot_watermark_seq: latest_seq,
                conversations,
                conversations_has_more,
                messages,
                messages_has_more,
            });
        }

        let rows = sqlx::query(
            "SELECT host_seq, event_id, host_id, event_type, correlation_id, causation_id, payload_json, created_at_ms FROM events WHERE host_id = ? AND host_seq > ? ORDER BY host_seq ASC LIMIT ?",
        )
        .bind(host_id)
        .bind(requested_after_seq)
        .bind(limit + 1)
        .fetch_all(&mut *tx)
        .await?;

        tx.commit().await?;

        let has_more = (rows.len() as i64) > limit;
        let events = rows
            .into_iter()
            .take(limit as usize)
            .map(|r| DomainEvent {
                host_seq: r.get("host_seq"),
                event_id: r.get("event_id"),
                host_id: r.get("host_id"),
                event_type: r.get("event_type"),
                correlation_id: r.get("correlation_id"),
                causation_id: r.get("causation_id"),
                payload_json: r.get("payload_json"),
                created_at_ms: r.get("created_at_ms"),
            })
            .collect();

        Ok(ResyncResult::DeltaEvents {
            from_seq: requested_after_seq,
            latest_seq,
            has_more,
            events,
        })
    }

    pub async fn fetch_snapshot_conversations_page(
        &self,
        host_id: &str,
        snapshot_watermark_seq: i64,
        after_created_at_ms: i64,
        after_id: &str,
        page_limit: i64,
    ) -> Result<SnapshotConversationsPage, sqlx::Error> {
        let limit = page_limit.clamp(1, 500);
        let mut tx = self.read_pool.begin().await?;
        Self::verify_host_read(&mut *tx, host_id).await?;
        let conv_rows = sqlx::query(
            r#"
            SELECT id, title, created_at_ms
            FROM conversations
            WHERE host_id = ?
              AND created_seq <= ?
              AND (created_at_ms > ? OR (created_at_ms = ? AND id > ?))
            ORDER BY created_at_ms ASC, id ASC
            LIMIT ?
            "#,
        )
        .bind(host_id)
        .bind(snapshot_watermark_seq)
        .bind(after_created_at_ms)
        .bind(after_created_at_ms)
        .bind(after_id)
        .bind(limit + 1)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let has_more = (conv_rows.len() as i64) > limit;
        let conversations = conv_rows
            .into_iter()
            .take(limit as usize)
            .map(|r| SnapshotConversation {
                id: r.get("id"),
                title: r.get("title"),
                created_at_ms: r.get("created_at_ms"),
            })
            .collect();
        Ok(SnapshotConversationsPage {
            conversations,
            has_more,
        })
    }

    pub async fn fetch_snapshot_messages_page(
        &self,
        host_id: &str,
        snapshot_watermark_seq: i64,
        after_created_at_ms: i64,
        after_id: &str,
        page_limit: i64,
    ) -> Result<SnapshotMessagesPage, sqlx::Error> {
        let limit = page_limit.clamp(1, 500);
        let mut tx = self.read_pool.begin().await?;
        Self::verify_host_read(&mut *tx, host_id).await?;
        let msg_rows = sqlx::query(
            r#"
            SELECT m.id, m.conversation_id, m.role, m.created_at_ms, mp.text_content, mp.artifact_sha256
            FROM messages m
            LEFT JOIN message_parts mp ON mp.message_id = m.id AND mp.part_index = 0
            WHERE m.host_id = ?
              AND m.created_seq <= ?
              AND (m.created_at_ms > ? OR (m.created_at_ms = ? AND m.id > ?))
            ORDER BY m.created_at_ms ASC, m.id ASC
            LIMIT ?
            "#,
        )
        .bind(host_id)
        .bind(snapshot_watermark_seq)
        .bind(after_created_at_ms)
        .bind(after_created_at_ms)
        .bind(after_id)
        .bind(limit + 1)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let has_more = (msg_rows.len() as i64) > limit;
        let messages = msg_rows
            .into_iter()
            .take(limit as usize)
            .map(|r| SnapshotMessage {
                id: r.get("id"),
                conversation_id: r.get("conversation_id"),
                role: r.get("role"),
                text_content: r.get("text_content"),
                artifact_sha256: r.get("artifact_sha256"),
                created_at_ms: r.get("created_at_ms"),
            })
            .collect();
        Ok(SnapshotMessagesPage { messages, has_more })
    }

    pub async fn online_backup_with_blobs(
        &self,
        host_id: &str,
        backup_db_path: &Path,
        blobs_src_dir: Option<&Path>,
        blobs_dst_dir: Option<&Path>,
    ) -> Result<BackupManifest, Box<dyn std::error::Error>> {
        self.online_backup_with_blobs_internal(
            host_id,
            backup_db_path,
            blobs_src_dir,
            blobs_dst_dir,
            BackupTestHooks::default(),
        )
        .await
    }

    /// Crash-injection test helper for backup staging recovery verification (`CDX-024`):
    /// runs independent per-attempt staging (`VACUUM INTO` + staged blobs) without
    /// touching pre-existing destination blobs or publishing target DB, writes a durable
    /// checkpoint marker immediately before calling `std::process::abort()`.
    pub async fn crash_probe_backup_staging_abort(
        &self,
        host_id: &str,
        backup_db_path: &Path,
        blobs_src_dir: Option<&Path>,
        blobs_dst_dir: Option<&Path>,
        checkpoint_path: &Path,
    ) -> Result<BackupManifest, Box<dyn std::error::Error>> {
        self.online_backup_with_blobs_internal(
            host_id,
            backup_db_path,
            blobs_src_dir,
            blobs_dst_dir,
            BackupTestHooks {
                abort_before_publish_checkpoint: Some(checkpoint_path.to_path_buf()),
                ..Default::default()
            },
        )
        .await
    }

    #[doc(hidden)]
    pub async fn online_backup_with_hooks_for_test(
        &self,
        host_id: &str,
        backup_db_path: &Path,
        blobs_src_dir: Option<&Path>,
        blobs_dst_dir: Option<&Path>,
        hooks: BackupTestHooks,
    ) -> Result<BackupManifest, Box<dyn std::error::Error>> {
        self.online_backup_with_blobs_internal(
            host_id,
            backup_db_path,
            blobs_src_dir,
            blobs_dst_dir,
            hooks,
        )
        .await
    }

    async fn online_backup_with_blobs_internal(
        &self,
        host_id: &str,
        backup_db_path: &Path,
        blobs_src_dir: Option<&Path>,
        blobs_dst_dir: Option<&Path>,
        hooks: BackupTestHooks,
    ) -> Result<BackupManifest, Box<dyn std::error::Error>> {
        struct StagingDirGuard {
            staging_dir: PathBuf,
        }
        impl Drop for StagingDirGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.staging_dir);
            }
        }

        struct PublishCleanupGuard {
            armed: bool,
            newly_published_blobs: Vec<PathBuf>,
        }
        impl PublishCleanupGuard {
            fn new() -> Self {
                Self {
                    armed: true,
                    newly_published_blobs: Vec::new(),
                }
            }
            fn track_published_blob(&mut self, p: PathBuf) {
                self.newly_published_blobs.push(p);
            }
            fn disarm(&mut self) {
                self.armed = false;
            }
        }
        impl Drop for PublishCleanupGuard {
            fn drop(&mut self) {
                if self.armed {
                    for p in &self.newly_published_blobs {
                        let _ = std::fs::remove_file(p);
                    }
                }
            }
        }

        Self::verify_host_read(&self.read_pool, host_id).await?;

        if backup_db_path.exists() {
            return Err(format!(
                "backup aborted: destination '{}' already exists",
                backup_db_path.display()
            )
            .into());
        }
        let backup_parent = backup_db_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(backup_parent)?;

        let staging_dir = backup_parent.join(format!(
            ".backup-staging.{}.{}",
            std::process::id(),
            Uuid::now_v7()
        ));
        std::fs::create_dir_all(&staging_dir)?;
        let _staging_guard = StagingDirGuard {
            staging_dir: staging_dir.clone(),
        };

        let staging_db = staging_dir.join("backup.db");
        let escaped = staging_db.display().to_string().replace('\'', "''");
        let sql = format!("VACUUM INTO '{}'", escaped);
        sqlx::query(&sql).execute(&self.read_pool).await?;

        let backup_opts =
            SqliteConnectOptions::from_str(&format!("sqlite://{}", staging_db.display()))?
                .read_only(true)
                .foreign_keys(true);
        let backup_pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(backup_opts)
            .await?;

        Self::verify_host_read(&backup_pool, host_id).await?;
        let schema_version: i64 =
            sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM schema_migrations")
                .fetch_one(&backup_pool)
                .await?;
        let state_row = sqlx::query(
            "SELECT latest_host_seq, pruned_through_seq FROM host_state WHERE host_id = ?",
        )
        .bind(host_id)
        .fetch_optional(&backup_pool)
        .await?;
        let (watermark, pruned_through) = match state_row {
            Some(r) => (r.get("latest_host_seq"), r.get("pruned_through_seq")),
            None => (0, 0),
        };
        let pinned_refs: Vec<String> =
            sqlx::query_scalar("SELECT DISTINCT sha256 FROM artifact_refs ORDER BY sha256")
                .fetch_all(&backup_pool)
                .await?;
        backup_pool.close().await;

        if !pinned_refs.is_empty() && (blobs_src_dir.is_none() || blobs_dst_dir.is_none()) {
            return Err(format!(
                "backup aborted: {} pinned artifact blob(s) exist but blob source/destination directory is missing",
                pinned_refs.len()
            )
            .into());
        }

        let mut staged_blobs: Vec<(String, PathBuf)> = Vec::new();
        let mut reused_count = 0usize;

        if let (Some(src_dir), Some(dst_dir)) = (blobs_src_dir, blobs_dst_dir) {
            if dst_dir.exists() && dst_dir.is_dir() {
                for entry in std::fs::read_dir(dst_dir)? {
                    let entry = entry?;
                    let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if fname == "secrets" || fname.ends_with(".key") || fname.ends_with(".pem") {
                        return Err(format!(
                            "backup aborted: disallowed secret file '{}' in destination",
                            fname
                        )
                        .into());
                    }
                }
            }
            let staging_blobs_dir = staging_dir.join("blobs");
            std::fs::create_dir_all(&staging_blobs_dir)?;

            for sha in &pinned_refs {
                if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(
                        format!("backup aborted: invalid pinned artifact sha256 '{}'", sha).into(),
                    );
                }
                let src_blob = src_dir.join(sha);
                if !src_blob.exists() {
                    return Err(
                        format!("backup aborted: missing pinned artifact blob {}", sha).into(),
                    );
                }
                let actual_sha = sha256_file(&src_blob)?;
                if &actual_sha != sha {
                    return Err(format!("backup aborted: blob hash mismatch for {}", sha).into());
                }

                // Stage all pinned blobs inside our private staging dir so publish phase
                // inside BackupStoreLock can reuse or publish safely against current store state.
                let staged_blob = staging_blobs_dir.join(sha);
                std::fs::copy(&src_blob, &staged_blob)?;
                let staged_sha = sha256_file(&staged_blob)?;
                if &staged_sha != sha {
                    return Err(format!(
                        "backup aborted: staged blob verification failed for {}",
                        sha
                    )
                    .into());
                }
                staged_blobs.push((sha.clone(), staged_blob));
            }
        }

        let sibling_in_backup = backup_parent.join("secrets");
        let same_dir_as_src_secrets = blobs_src_dir
            .and_then(|s| s.parent())
            .map(|p| p.join("secrets") == sibling_in_backup)
            .unwrap_or(false);
        if sibling_in_backup.exists() && !same_dir_as_src_secrets {
            return Err("backup aborted: secrets directory found in backup output root".into());
        }

        let db_sha256 = sha256_file(&staging_db)?;

        if let Some(ref checkpoint_path) = hooks.abort_before_publish_checkpoint {
            use std::io::Write;
            if let Some(parent) = checkpoint_path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            let mut f = std::fs::File::create(checkpoint_path)?;
            f.write_all(b"REACHED_BACKUP_STAGING_ABORT_CHECKPOINT\n")?;
            f.sync_all()?;
            std::process::abort();
        }

        // Serialized critical section (CDX-021): acquire exclusive canonicalized backup-store lock
        // BEFORE PublishCleanupGuard so LIFO Drop guarantees failure cleanup finishes BEFORE lock release.
        let lock_dir = blobs_dst_dir.unwrap_or(backup_parent);
        let _store_lock =
            BackupStoreLock::acquire_with_timeout(lock_dir, Duration::from_secs(30)).await?;
        let mut publish_guard = PublishCleanupGuard::new();

        let mut copied_blob_count = 0usize;
        if let Some(dst_dir) = blobs_dst_dir {
            for (sha, staged_blob) in &staged_blobs {
                let dst_blob = dst_dir.join(sha);
                if dst_blob.exists() {
                    // Existing blob belongs to a prior completed backup: verify integrity without overwriting or tracking for deletion.
                    let existing_sha = sha256_file(&dst_blob)?;
                    if &existing_sha != sha {
                        return Err(format!(
                            "backup aborted: pre-existing destination blob '{}' failed integrity check",
                            sha
                        )
                        .into());
                    }
                    reused_count += 1;
                    continue;
                }

                let temp_in_dst = dst_dir.join(format!(
                    ".tmp.{}.{}.{}",
                    sha,
                    std::process::id(),
                    Uuid::now_v7()
                ));
                std::fs::copy(staged_blob, &temp_in_dst)?;
                let link_res = std::fs::hard_link(&temp_in_dst, &dst_blob);
                let _ = std::fs::remove_file(&temp_in_dst);
                match link_res {
                    Ok(()) => {
                        publish_guard.track_published_blob(dst_blob);
                        copied_blob_count += 1;
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        let concurrent_sha = sha256_file(&dst_blob)?;
                        if &concurrent_sha != sha {
                            return Err(format!(
                                "backup aborted: concurrent destination blob '{}' failed integrity check",
                                sha
                            )
                            .into());
                        }
                        reused_count += 1;
                    }
                    Err(e) => return Err(e.into()),
                }
            }
        }

        if let Some(ref notify) = hooks.notify_after_blobs_published {
            notify.notify_one();
        }
        if let Some(ref pause) = hooks.pause_before_db_publish {
            pause.notified().await;
        }
        if hooks.fail_db_publish {
            return Err("backup aborted: injected db publish failure".into());
        }

        if backup_db_path.exists() {
            return Err("backup aborted: destination appeared concurrently".into());
        }
        std::fs::hard_link(&staging_db, backup_db_path)?;
        publish_guard.disarm();

        let secrets_excluded = blobs_dst_dir
            .map(|d| !d.join("secrets").exists())
            .unwrap_or(true);
        Ok(BackupManifest {
            schema_version,
            host_id: host_id.to_string(),
            snapshot_watermark_seq: watermark,
            pruned_through_seq: pruned_through,
            db_sha256,
            pinned_artifact_sha256s: pinned_refs,
            copied_blob_count,
            verified_blob_count: copied_blob_count + reused_count,
            secrets_excluded,
            external_repos_separate: true,
        })
    }

    pub async fn search_messages_hybrid(&self, query: &str) -> Result<Vec<i64>, sqlx::Error> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        if trimmed.chars().count() < 3 {
            let escaped = trimmed
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            let pat = format!("%{}%", escaped);
            return sqlx::query_scalar(
                "SELECT doc_id FROM search_docs WHERE content LIKE ? ESCAPE '\\' ORDER BY doc_id ASC",
            )
            .bind(pat)
            .fetch_all(&self.read_pool)
            .await;
        }
        let tri_expr = format!("\"{}\"", trimmed.replace('"', ""));
        sqlx::query_scalar(
            "SELECT rowid FROM search_fts_trigram WHERE search_fts_trigram MATCH ? ORDER BY rowid ASC",
        )
        .bind(tri_expr)
        .fetch_all(&self.read_pool)
        .await
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(sha256_bytes(&bytes))
}

/// Verifies backup DB SHA-256 *before* and *after* opening SQLite in read-only mode
/// (no `.writelock` or WAL side effects), checks `PRAGMA integrity_check`, validates all
/// pinned artifact blobs, and returns the verified message row count (`CLD-019`).
pub async fn verify_backup_readonly(
    backup_db_path: &Path,
    blobs_dir: Option<&Path>,
    manifest: &BackupManifest,
) -> Result<i64, Box<dyn std::error::Error>> {
    let pre_sha = sha256_file(backup_db_path)?;
    if pre_sha != manifest.db_sha256 {
        return Err(format!(
            "backup DB sha256 mismatch before open: expected {}, got {}",
            manifest.db_sha256, pre_sha
        )
        .into());
    }

    if !manifest.pinned_artifact_sha256s.is_empty() {
        let dir = blobs_dir.ok_or("blobs_dir required to verify pinned artifacts")?;
        for sha in &manifest.pinned_artifact_sha256s {
            let p = dir.join(sha);
            if !p.exists() {
                return Err(format!("missing restored artifact blob {}", sha).into());
            }
            let actual = sha256_file(&p)?;
            if &actual != sha {
                return Err(format!("restored artifact blob hash mismatch for {}", sha).into());
            }
        }
    }

    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", backup_db_path.display()))?
        .read_only(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await?;

    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&pool)
        .await?;
    if integrity != "ok" {
        pool.close().await;
        return Err(format!("backup integrity_check failed: {}", integrity).into());
    }
    let msg_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(&pool)
        .await?;
    pool.close().await;

    let post_sha = sha256_file(backup_db_path)?;
    if post_sha != manifest.db_sha256 {
        return Err(format!(
            "backup DB sha256 mutated after read-only open: expected {}, got {}",
            manifest.db_sha256, post_sha
        )
        .into());
    }
    Ok(msg_count)
}
