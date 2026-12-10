use sp05_sqlite_persistence::{
    append_message_atomic, init_schema, online_backup, open_pool, resync_from_cursor,
    AppendMessageInput, ResyncResult,
};
use sqlx::Row;
use std::process::Command;
use tokio::sync::broadcast;

#[tokio::test]
async fn wal_foreign_keys_and_concurrent_readers() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("wal.db");
    let pool = open_pool(&db_path, 8).await.unwrap();
    init_schema(&pool).await.unwrap();

    let jm: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(jm.to_lowercase(), "wal");

    let fk: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(fk, 1);

    let (tx, _rx) = broadcast::channel(128);
    // Run writer and concurrent readers simultaneously
    let writer_pool = pool.clone();
    let writer = tokio::spawn(async move {
        for i in 0..50 {
            append_message_atomic(
                &writer_pool,
                "host-test",
                &AppendMessageInput {
                    command_id: format!("cmd-conc-{}", i),
                    correlation_id: "corr".to_string(),
                    causation_id: "cause".to_string(),
                    conversation_id: "conv-1".to_string(),
                    role: "user".to_string(),
                    content_text: format!("msg {}", i),
                    artifact_sha256: None,
                },
                Some(&tx),
                false,
            )
            .await
            .unwrap();
        }
    });

    let mut readers = Vec::new();
    for _ in 0..4 {
        let rp = pool.clone();
        readers.push(tokio::spawn(async move {
            for _ in 0..40 {
                let _cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
                    .fetch_one(&rp)
                    .await
                    .unwrap();
                tokio::task::yield_now().await;
            }
        }));
    }

    writer.await.unwrap();
    for r in readers {
        r.await.unwrap();
    }

    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total, 50);
}

#[tokio::test]
async fn atomic_event_commit_then_dispatch_and_rollback_emits_zero() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("atomic.db");
    let pool = open_pool(&db_path, 4).await.unwrap();
    init_schema(&pool).await.unwrap();

    let (tx, mut rx) = broadcast::channel(32);

    // Rolled-back transaction must persist nothing and emit zero events
    let err = append_message_atomic(
        &pool,
        "host-test",
        &AppendMessageInput {
            command_id: "cmd-rollback".to_string(),
            correlation_id: "c1".to_string(),
            causation_id: "c0".to_string(),
            conversation_id: "conv-atomic".to_string(),
            role: "user".to_string(),
            content_text: "should roll back".to_string(),
            artifact_sha256: None,
        },
        Some(&tx),
        true,
    )
    .await;
    assert!(err.is_err());
    assert!(rx.try_recv().is_err(), "rolled back tx must not dispatch event");

    let ev_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(ev_cnt, 0);

    // Committed transaction persists state + event and dispatches after commit
    let ok = append_message_atomic(
        &pool,
        "host-test",
        &AppendMessageInput {
            command_id: "cmd-commit".to_string(),
            correlation_id: "c2".to_string(),
            causation_id: "c1".to_string(),
            conversation_id: "conv-atomic".to_string(),
            role: "agent".to_string(),
            content_text: "committed ok".to_string(),
            artifact_sha256: None,
        },
        Some(&tx),
        false,
    )
    .await
    .unwrap();
    assert!(!ok.deduplicated);
    let dispatched = rx.try_recv().expect("event dispatched after commit");
    assert_eq!(dispatched.host_seq, ok.host_seq);
}

#[tokio::test]
async fn duplicate_command_receipt_dedup() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("dedup.db");
    let pool = open_pool(&db_path, 4).await.unwrap();
    init_schema(&pool).await.unwrap();

    let input = AppendMessageInput {
        command_id: "cmd-idempotent-1".to_string(),
        correlation_id: "corr".to_string(),
        causation_id: "cause".to_string(),
        conversation_id: "conv-dedup".to_string(),
        role: "user".to_string(),
        content_text: "hello once".to_string(),
        artifact_sha256: None,
    };

    let first = append_message_atomic(&pool, "host-test", &input, None, false)
        .await
        .unwrap();
    let second = append_message_atomic(&pool, "host-test", &input, None, false)
        .await
        .unwrap();

    assert!(!first.deduplicated);
    assert!(second.deduplicated);
    assert_eq!(first.message_id, second.message_id);
    assert_eq!(first.host_seq, second.host_seq);

    let msg_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(msg_count, 1);
}

#[tokio::test]
async fn crash_abort_atomicity_and_wal_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let bin = env!("CARGO_BIN_EXE_sp05-sqlite-persistence");

    // Case A: abort BEFORE commit -> uncommitted data must vanish
    let db_a = dir.path().join("crash_uncommitted.db");
    let status_a = Command::new(bin)
        .args(["--crash-probe", &db_a.display().to_string(), "uncommitted_abort"])
        .status()
        .unwrap();
    assert!(!status_a.success(), "child must have aborted");

    let pool_a = open_pool(&db_a, 2).await.unwrap();
    let integrity_a: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&pool_a)
        .await
        .unwrap();
    assert_eq!(integrity_a, "ok");
    let count_a: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(&pool_a)
        .await
        .unwrap();
    assert_eq!(count_a, 1, "only baseline committed row may exist");
    let uncomm_ev: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events WHERE event_id = 'uncommitted-ev'")
        .fetch_one(&pool_a)
        .await
        .unwrap();
    assert_eq!(uncomm_ev, 0);

    // Case B: commit THEN abort before checkpoint -> committed data must survive via WAL recovery
    let db_b = dir.path().join("crash_committed.db");
    let status_b = Command::new(bin)
        .args(["--crash-probe", &db_b.display().to_string(), "committed_abort"])
        .status()
        .unwrap();
    assert!(!status_b.success(), "child must have aborted");

    let pool_b = open_pool(&db_b, 2).await.unwrap();
    let integrity_b: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&pool_b)
        .await
        .unwrap();
    assert_eq!(integrity_b, "ok");
    let count_b: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(&pool_b)
        .await
        .unwrap();
    assert_eq!(count_b, 2, "both committed messages must survive WAL crash");
}

#[tokio::test]
async fn online_backup_restore_and_event_prune_resync() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("live.db");
    let backup_path = dir.path().join("backup.db");
    let pool = open_pool(&db_path, 4).await.unwrap();
    init_schema(&pool).await.unwrap();

    for i in 1..=6 {
        append_message_atomic(
            &pool,
            "host-test",
            &AppendMessageInput {
                command_id: format!("cmd-{}", i),
                correlation_id: "c".to_string(),
                causation_id: "c".to_string(),
                conversation_id: "conv-1".to_string(),
                role: "user".to_string(),
                content_text: format!("msg {}", i),
                artifact_sha256: Some("abc123sha".to_string()),
            },
            None,
            false,
        )
        .await
        .unwrap();
    }

    let manifest = online_backup(&pool, "host-test", &backup_path).await.unwrap();
    assert!(manifest.secrets_excluded);
    assert_eq!(manifest.snapshot_watermark_seq, 6);
    assert_eq!(manifest.pinned_artifact_sha256s, vec!["abc123sha".to_string()]);

    let restored = open_pool(&backup_path, 2).await.unwrap();
    let row = sqlx::query("SELECT COUNT(*) AS cnt FROM messages")
        .fetch_one(&restored)
        .await
        .unwrap();
    let cnt: i64 = row.get("cnt");
    assert_eq!(cnt, 6);

    sqlx::query("DELETE FROM events WHERE host_seq <= 3")
        .execute(&pool)
        .await
        .unwrap();
    match resync_from_cursor(&pool, 1).await.unwrap() {
        ResyncResult::SnapshotRequired {
            earliest_available_seq,
            ..
        } => assert_eq!(earliest_available_seq, 4),
        other => panic!("expected SnapshotRequired, got {:?}", other),
    }
}
