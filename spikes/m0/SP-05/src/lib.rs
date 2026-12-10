use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Row, SqlitePool};
use std::path::Path;
use std::str::FromStr;
use std::time::Duration;
use tokio::sync::broadcast;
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
pub struct BackupManifest {
    pub schema_version: i64,
    pub host_id: String,
    pub snapshot_watermark_seq: i64,
    pub db_sha256: String,
    pub pinned_artifact_sha256s: Vec<String>,
    pub secrets_excluded: bool,
    pub external_repos_separate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ResyncResult {
    DeltaEvents {
        from_seq: i64,
        latest_seq: i64,
        events: Vec<DomainEvent>,
    },
    SnapshotRequired {
        reason: String,
        requested_after_seq: i64,
        earliest_available_seq: i64,
        snapshot_watermark_seq: i64,
        message_count: i64,
    },
}

pub async fn open_pool(db_path: &Path, max_connections: u32) -> Result<SqlitePool, sqlx::Error> {
    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.display()))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_millis(5000));

    SqlitePoolOptions::new()
        .max_connections(max_connections)
        .connect_with(opts)
        .await
}

pub async fn init_schema(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at_ms INTEGER NOT NULL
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
    .execute(pool)
    .await?;
    Ok(())
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub async fn append_message_atomic(
    pool: &SqlitePool,
    host_id: &str,
    input: &AppendMessageInput,
    bus: Option<&broadcast::Sender<DomainEvent>>,
    simulate_rollback: bool,
) -> Result<CommandResult, sqlx::Error> {
    let mut tx = pool.begin().await?;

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

    sqlx::query("INSERT INTO messages (id, conversation_id, role, created_at_ms) VALUES (?, ?, ?, ?)")
        .bind(&msg_id)
        .bind(&input.conversation_id)
        .bind(&input.role)
        .bind(ts)
        .execute(&mut *tx)
        .await?;

    if let Some(sha) = &input.artifact_sha256 {
        sqlx::query("INSERT OR IGNORE INTO artifacts (sha256, size_bytes, mime_type) VALUES (?, 128, 'image/png')")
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

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{:02x}", b)).collect())
}

pub async fn online_backup(
    pool: &SqlitePool,
    host_id: &str,
    backup_db_path: &Path,
) -> Result<BackupManifest, Box<dyn std::error::Error>> {
    if backup_db_path.exists() {
        std::fs::remove_file(backup_db_path)?;
    }
    let escaped = backup_db_path.display().to_string().replace('\'', "''");
    let sql = format!("VACUUM INTO '{}'", escaped);
    sqlx::query(&sql).execute(pool).await?;

    let backup_pool = open_pool(backup_db_path, 1).await?;
    let schema_version: i64 =
        sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM schema_migrations")
            .fetch_one(&backup_pool)
            .await?;
    let watermark: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(host_seq), 0) FROM events")
        .fetch_one(&backup_pool)
        .await?;
    let pinned_refs: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT sha256 FROM artifact_refs ORDER BY sha256")
            .fetch_all(&backup_pool)
            .await?;
    backup_pool.close().await;

    let db_sha256 = sha256_file(backup_db_path)?;

    Ok(BackupManifest {
        schema_version,
        host_id: host_id.to_string(),
        snapshot_watermark_seq: watermark,
        db_sha256,
        pinned_artifact_sha256s: pinned_refs,
        secrets_excluded: true,
        external_repos_separate: true,
    })
}

pub async fn resync_from_cursor(
    pool: &SqlitePool,
    requested_after_seq: i64,
) -> Result<ResyncResult, sqlx::Error> {
    let row = sqlx::query(
        "SELECT COALESCE(MIN(host_seq), 0) AS min_seq, COALESCE(MAX(host_seq), 0) AS max_seq FROM events",
    )
    .fetch_one(pool)
    .await?;
    let min_seq: i64 = row.get("min_seq");
    let max_seq: i64 = row.get("max_seq");
    let msg_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(pool)
        .await?;

    // If events were pruned beyond what client has seen (min_seq > requested_after_seq + 1)
    if max_seq > 0 && requested_after_seq + 1 < min_seq {
        return Ok(ResyncResult::SnapshotRequired {
            reason: "cursor_pruned".to_string(),
            requested_after_seq,
            earliest_available_seq: min_seq,
            snapshot_watermark_seq: max_seq,
            message_count: msg_count,
        });
    }

    let rows = sqlx::query(
        "SELECT host_seq, event_id, host_id, event_type, correlation_id, causation_id, payload_json, created_at_ms FROM events WHERE host_seq > ? ORDER BY host_seq ASC",
    )
    .bind(requested_after_seq)
    .fetch_all(pool)
    .await?;

    let events = rows
        .into_iter()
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
        latest_seq: max_seq,
        events,
    })
}
