use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Row, SqlitePool};
use std::path::Path;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, Mutex};
use uuid::Uuid;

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
    pub secrets_excluded: bool,
    pub external_repos_separate: bool,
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
        messages: Vec<SnapshotMessage>,
    },
}

#[derive(Clone)]
pub struct PersistenceStore {
    read_pool: SqlitePool,
    write_pool: SqlitePool,
    write_mutex: Arc<Mutex<()>>,
}

impl PersistenceStore {
    pub async fn open(db_path: &Path, read_connections: u32) -> Result<Self, sqlx::Error> {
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
        };
        store.init_schema().await?;
        Ok(store)
    }

    pub fn read_pool(&self) -> &SqlitePool {
        &self.read_pool
    }

    pub fn write_pool(&self) -> &SqlitePool {
        &self.write_pool
    }

    pub async fn close(&self) {
        self.read_pool.close().await;
        self.write_pool.close().await;
    }

    async fn init_schema(&self) -> Result<(), sqlx::Error> {
        let _guard = self.write_mutex.lock().await;
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS host_state (
                host_id TEXT PRIMARY KEY,
                latest_host_seq INTEGER NOT NULL,
                pruned_through_seq INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS conversations (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
                role TEXT NOT NULL,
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
                command_id TEXT PRIMARY KEY,
                message_id TEXT NOT NULL,
                host_seq INTEGER NOT NULL,
                created_at_ms INTEGER NOT NULL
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

        if let Some(existing) = sqlx::query(
            "SELECT command_id, message_id, host_seq FROM command_receipts WHERE command_id = ?",
        )
        .bind(&input.command_id)
        .fetch_optional(&mut *tx)
        .await?
        {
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

        sqlx::query("INSERT OR IGNORE INTO conversations (id, title, created_at_ms) VALUES (?, ?, ?)")
            .bind(&input.conversation_id)
            .bind("Spike Conversation")
            .bind(ts)
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            "INSERT INTO messages (id, conversation_id, role, created_at_ms) VALUES (?, ?, ?, ?)",
        )
        .bind(&msg_id)
        .bind(&input.conversation_id)
        .bind(&input.role)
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
            "INSERT INTO command_receipts (command_id, message_id, host_seq, created_at_ms) VALUES (?, ?, ?, ?)",
        )
        .bind(&input.command_id)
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

        let del = sqlx::query("DELETE FROM events WHERE host_id = ? AND host_seq <= ?")
            .bind(host_id)
            .bind(through_seq)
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
        .bind(through_seq)
        .bind(through_seq)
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
        // Consistent read transaction across host_state, events, and snapshot tables
        let mut tx = self.read_pool.begin().await?;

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
                "SELECT id, title, created_at_ms FROM conversations ORDER BY created_at_ms ASC, id ASC",
            )
            .fetch_all(&mut *tx)
            .await?;
            let conversations = conv_rows
                .into_iter()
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
                ORDER BY m.created_at_ms ASC, m.id ASC
                "#,
            )
            .fetch_all(&mut *tx)
            .await?;
            let messages = msg_rows
                .into_iter()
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
                messages,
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

    pub async fn online_backup_with_blobs(
        &self,
        host_id: &str,
        backup_db_path: &Path,
        blobs_src_dir: Option<&Path>,
        blobs_dst_dir: Option<&Path>,
    ) -> Result<BackupManifest, Box<dyn std::error::Error>> {
        if backup_db_path.exists() {
            std::fs::remove_file(backup_db_path)?;
        }
        let escaped = backup_db_path.display().to_string().replace('\'', "''");
        let sql = format!("VACUUM INTO '{}'", escaped);
        sqlx::query(&sql).execute(&self.read_pool).await?;

        let backup_opts =
            SqliteConnectOptions::from_str(&format!("sqlite://{}", backup_db_path.display()))?
                .read_only(true)
                .foreign_keys(true);
        let backup_pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(backup_opts)
            .await?;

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

        let mut copied_blob_count = 0usize;
        if let (Some(src_dir), Some(dst_dir)) = (blobs_src_dir, blobs_dst_dir) {
            std::fs::create_dir_all(dst_dir)?;
            for sha in &pinned_refs {
                let src_blob = src_dir.join(sha);
                if src_blob.exists() {
                    let actual_sha = sha256_file(&src_blob)?;
                    if &actual_sha != sha {
                        return Err(format!("blob hash mismatch for {}", sha).into());
                    }
                    std::fs::copy(&src_blob, dst_dir.join(sha))?;
                    copied_blob_count += 1;
                }
            }
        }

        let db_sha256 = sha256_file(backup_db_path)?;
        Ok(BackupManifest {
            schema_version,
            host_id: host_id.to_string(),
            snapshot_watermark_seq: watermark,
            pruned_through_seq: pruned_through,
            db_sha256,
            pinned_artifact_sha256s: pinned_refs,
            copied_blob_count,
            secrets_excluded: true,
            external_repos_separate: true,
        })
    }

    pub async fn search_messages_hybrid(&self, query: &str) -> Result<Vec<i64>, sqlx::Error> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        if trimmed.chars().count() < 3 {
            let pat = format!("%{}%", trimmed);
            return sqlx::query_scalar(
                "SELECT doc_id FROM search_docs WHERE content LIKE ? ORDER BY doc_id ASC",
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
