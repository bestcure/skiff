use sp05_sqlite_persistence::{
    sha256_bytes, sha256_file, AppendMessageInput, PersistenceStore, ResyncResult,
};
use std::process::Command;
use tokio::sync::broadcast;

#[tokio::test]
async fn wal_foreign_keys_and_true_concurrent_writers_and_readers() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("wal_conc.db");
    let store = PersistenceStore::open(&db_path, 8).await.unwrap();

    let jm = store.journal_mode().await.unwrap();
    assert_eq!(jm.to_lowercase(), "wal");

    let fk: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
        .fetch_one(store.read_pool())
        .await
        .unwrap();
    assert_eq!(fk, 1);

    let (tx, mut rx) = broadcast::channel(256);

    // Spawn 10 parallel writer tasks + 5 duplicate-command tasks + 4 concurrent reader tasks
    let mut writers = Vec::new();
    for w in 0..10usize {
        let st = store.clone();
        let tx_c = tx.clone();
        writers.push(tokio::spawn(async move {
            for k in 0..5usize {
                st.append_message_atomic(
                    "host-test",
                    &AppendMessageInput {
                        command_id: format!("cmd-w{}-{}", w, k),
                        correlation_id: "corr".to_string(),
                        causation_id: "cause".to_string(),
                        conversation_id: "conv-1".to_string(),
                        role: "user".to_string(),
                        content_text: format!("msg {}-{}", w, k),
                        artifact_sha256: None,
                    },
                    Some(&tx_c),
                    false,
                )
                .await
                .unwrap();
            }
        }));
    }

    // 5 concurrent tasks all submitting the SAME command_id simultaneously
    for _ in 0..5usize {
        let st = store.clone();
        let tx_c = tx.clone();
        writers.push(tokio::spawn(async move {
            st.append_message_atomic(
                "host-test",
                &AppendMessageInput {
                    command_id: "cmd-race-shared".to_string(),
                    correlation_id: "corr-shared".to_string(),
                    causation_id: "cause-shared".to_string(),
                    conversation_id: "conv-1".to_string(),
                    role: "user".to_string(),
                    content_text: "shared once".to_string(),
                    artifact_sha256: None,
                },
                Some(&tx_c),
                false,
            )
            .await
            .unwrap();
        }));
    }

    let mut readers = Vec::new();
    for _ in 0..4 {
        let rp = store.read_pool().clone();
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

    for w in writers {
        w.await.unwrap();
    }
    for r in readers {
        r.await.unwrap();
    }

    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(store.read_pool())
        .await
        .unwrap();
    assert_eq!(total, 51, "50 distinct + 1 deduplicated shared command");

    // Verify broadcast events arrived in strictly monotonic host_seq order
    let mut prev_seq = 0i64;
    let mut received = 0usize;
    while let Ok(ev) = rx.try_recv() {
        assert_eq!(ev.host_seq, prev_seq + 1, "out-of-order broadcast detected");
        prev_seq = ev.host_seq;
        received += 1;
    }
    assert_eq!(received, 51);
}

#[tokio::test]
async fn atomic_event_commit_then_dispatch_and_rollback_emits_zero() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("atomic.db");
    let store = PersistenceStore::open(&db_path, 4).await.unwrap();

    let (tx, mut rx) = broadcast::channel(32);

    let err = store
        .append_message_atomic(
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
        .fetch_one(store.read_pool())
        .await
        .unwrap();
    assert_eq!(ev_cnt, 0);

    let ok = store
        .append_message_atomic(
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
    let store = PersistenceStore::open(&db_path, 4).await.unwrap();

    let input = AppendMessageInput {
        command_id: "cmd-idempotent-1".to_string(),
        correlation_id: "corr".to_string(),
        causation_id: "cause".to_string(),
        conversation_id: "conv-dedup".to_string(),
        role: "user".to_string(),
        content_text: "hello once".to_string(),
        artifact_sha256: None,
    };

    let first = store
        .append_message_atomic("host-test", &input, None, false)
        .await
        .unwrap();
    let second = store
        .append_message_atomic("host-test", &input, None, false)
        .await
        .unwrap();

    assert!(!first.deduplicated);
    assert!(second.deduplicated);
    assert_eq!(first.message_id, second.message_id);
    assert_eq!(first.host_seq, second.host_seq);

    let msg_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(store.read_pool())
        .await
        .unwrap();
    assert_eq!(msg_count, 1);
}

#[tokio::test]
async fn crash_abort_atomicity_and_wal_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let bin = env!("CARGO_BIN_EXE_sp05-sqlite-persistence");

    let db_a = dir.path().join("crash_uncommitted.db");
    let status_a = Command::new(bin)
        .args(["--crash-probe", &db_a.display().to_string(), "uncommitted_abort"])
        .status()
        .unwrap();
    assert!(!status_a.success(), "child must have aborted");

    let store_a = PersistenceStore::open(&db_a, 2).await.unwrap();
    let integrity_a: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(store_a.read_pool())
        .await
        .unwrap();
    assert_eq!(integrity_a, "ok");
    let count_a: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(store_a.read_pool())
        .await
        .unwrap();
    assert_eq!(count_a, 1);
    let uncomm_ev: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events WHERE event_id = 'uncommitted-ev'")
        .fetch_one(store_a.read_pool())
        .await
        .unwrap();
    assert_eq!(uncomm_ev, 0);

    let db_b = dir.path().join("crash_committed.db");
    let status_b = Command::new(bin)
        .args(["--crash-probe", &db_b.display().to_string(), "committed_abort"])
        .status()
        .unwrap();
    assert!(!status_b.success(), "child must have aborted");

    let store_b = PersistenceStore::open(&db_b, 2).await.unwrap();
    let integrity_b: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(store_b.read_pool())
        .await
        .unwrap();
    assert_eq!(integrity_b, "ok");
    let count_b: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(store_b.read_pool())
        .await
        .unwrap();
    assert_eq!(count_b, 2);
}

#[tokio::test]
async fn concurrent_online_backup_real_blob_restore_full_prune_and_pagination() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("live.db");
    let backup_path = dir.path().join("backup.db");
    let blobs_src = dir.path().join("blobs_src");
    let blobs_dst = dir.path().join("blobs_dst");
    let secrets_dir = dir.path().join("secrets");
    std::fs::create_dir_all(&blobs_src).unwrap();
    std::fs::create_dir_all(&secrets_dir).unwrap();
    std::fs::write(secrets_dir.join("vault.key"), b"DO_NOT_COPY_SECRET").unwrap();

    let blob_data = b"real-artifact-bytes-for-restore-test";
    let blob_sha = sha256_bytes(blob_data);
    std::fs::write(blobs_src.join(&blob_sha), blob_data).unwrap();

    let store = PersistenceStore::open(&db_path, 4).await.unwrap();
    for i in 1..=6 {
        store
            .append_message_atomic(
                "host-test",
                &AppendMessageInput {
                    command_id: format!("cmd-init-{}", i),
                    correlation_id: "c".to_string(),
                    causation_id: "c".to_string(),
                    conversation_id: "conv-1".to_string(),
                    role: "user".to_string(),
                    content_text: format!("msg {}", i),
                    artifact_sha256: if i == 1 { Some(blob_sha.clone()) } else { None },
                },
                None,
                false,
            )
            .await
            .unwrap();
    }

    // Spawn concurrent writes while taking online_backup_with_blobs
    let writer_store = store.clone();
    let writer = tokio::spawn(async move {
        for i in 7..=30 {
            writer_store
                .append_message_atomic(
                    "host-test",
                    &AppendMessageInput {
                        command_id: format!("cmd-bg-{}", i),
                        correlation_id: "c".to_string(),
                        causation_id: "c".to_string(),
                        conversation_id: "conv-1".to_string(),
                        role: "agent".to_string(),
                        content_text: format!("bg {}", i),
                        artifact_sha256: None,
                    },
                    None,
                    false,
                )
                .await
                .unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        }
    });

    let manifest = store
        .online_backup_with_blobs("host-test", &backup_path, Some(&blobs_src), Some(&blobs_dst))
        .await
        .unwrap();
    writer.await.unwrap();

    assert!(manifest.secrets_excluded);
    assert_eq!(manifest.copied_blob_count, 1);
    assert!(manifest.snapshot_watermark_seq >= 6 && manifest.snapshot_watermark_seq <= 30);
    assert!(!blobs_dst.join("vault.key").exists(), "secrets must never be backed up");
    assert_eq!(sha256_file(&blobs_dst.join(&blob_sha)).unwrap(), blob_sha);

    // Restored DB must be internally consistent with exact count == watermark
    let restored = PersistenceStore::open(&backup_path, 2).await.unwrap();
    let restored_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(restored.read_pool())
        .await
        .unwrap();
    assert_eq!(restored_count, manifest.snapshot_watermark_seq);

    // Bounded pagination test (page_limit = 7 across 30 events)
    let mut cursor = 0i64;
    let mut fetched = Vec::new();
    loop {
        match store.resync_from_cursor("host-test", cursor, 7).await.unwrap() {
            ResyncResult::DeltaEvents {
                events, has_more, ..
            } => {
                assert!(events.len() <= 7);
                for ev in events {
                    cursor = ev.host_seq;
                    fetched.push(ev.host_seq);
                }
                if !has_more {
                    break;
                }
            }
            other => panic!("expected DeltaEvents, got {:?}", other),
        }
    }
    assert_eq!(fetched.len(), 30);

    // Full 100% prune -> events table empty, SnapshotRequired returns full state snapshot
    store.prune_events_through("host-test", 30).await.unwrap();
    let remaining_events: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events")
        .fetch_one(store.read_pool())
        .await
        .unwrap();
    assert_eq!(remaining_events, 0);

    // 1) Bounded SnapshotRequired first page (limit = 7 < 30 messages) + keyset pagination
    match store.resync_from_cursor("host-test", 5, 7).await.unwrap() {
        ResyncResult::SnapshotRequired {
            reason,
            pruned_through_seq,
            snapshot_watermark_seq,
            conversations,
            conversations_has_more,
            messages,
            messages_has_more,
            ..
        } => {
            assert_eq!(reason, "cursor_pruned");
            assert_eq!(pruned_through_seq, 30);
            assert_eq!(snapshot_watermark_seq, 30);
            assert_eq!(conversations.len(), 1);
            assert!(!conversations_has_more);
            assert_eq!(messages.len(), 7);
            assert!(messages_has_more);

            let mut total_ids: Vec<String> = messages.iter().map(|m| m.id.clone()).collect();
            let mut last = messages.last().unwrap().clone();
            loop {
                let page = store
                    .fetch_snapshot_messages_page(last.created_at_ms, &last.id, 7)
                    .await
                    .unwrap();
                assert!(page.messages.len() <= 7);
                if let Some(l) = page.messages.last() {
                    last = l.clone();
                }
                total_ids.extend(page.messages.into_iter().map(|m| m.id));
                if !page.has_more {
                    break;
                }
            }
            assert_eq!(total_ids.len(), 30);
        }
        other => panic!("expected SnapshotRequired after 100% prune, got {:?}", other),
    }

    // 2) Full single-page SnapshotRequired when page_limit = 50 >= 30 messages
    match store.resync_from_cursor("host-test", 5, 50).await.unwrap() {
        ResyncResult::SnapshotRequired {
            reason,
            pruned_through_seq,
            snapshot_watermark_seq,
            conversations,
            messages,
            messages_has_more,
            ..
        } => {
            assert_eq!(reason, "cursor_pruned");
            assert_eq!(pruned_through_seq, 30);
            assert_eq!(snapshot_watermark_seq, 30);
            assert_eq!(conversations.len(), 1);
            assert_eq!(messages.len(), 30);
            assert!(!messages_has_more);
        }
        other => panic!("expected SnapshotRequired after 100% prune, got {:?}", other),
    }
}

#[tokio::test]
async fn backup_fails_when_pinned_blob_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("missing_blob.db");
    let backup_root = dir.path().join("backup_out");
    std::fs::create_dir_all(&backup_root).unwrap();
    let backup_path = backup_root.join("backup.db");
    let blobs_src = dir.path().join("blobs_src");
    let blobs_dst = backup_root.join("blobs");
    std::fs::create_dir_all(&blobs_src).unwrap();

    // Put a decoy secret inside blobs_src/secrets to verify it is never copied and never allowed
    let inside_secrets = blobs_src.join("secrets");
    std::fs::create_dir_all(&inside_secrets).unwrap();
    std::fs::write(inside_secrets.join("api.key"), b"DO_NOT_COPY").unwrap();

    let missing_bytes = b"not-present-on-disk";
    let missing_sha = sha256_bytes(missing_bytes);
    // Intentionally do NOT write missing_sha into blobs_src

    let store = PersistenceStore::open(&db_path, 2).await.unwrap();
    store
        .append_message_atomic(
            "host-missing",
            &AppendMessageInput {
                command_id: "cmd-missing-1".to_string(),
                correlation_id: "c".to_string(),
                causation_id: "c".to_string(),
                conversation_id: "conv-m".to_string(),
                role: "user".to_string(),
                content_text: "pinned missing blob".to_string(),
                artifact_sha256: Some(missing_sha.clone()),
            },
            None,
            false,
        )
        .await
        .unwrap();

    // Case A: pinned blob directory provided, but blob file missing on disk -> must fail & remove partial DB
    let err_missing = store
        .online_backup_with_blobs("host-missing", &backup_path, Some(&blobs_src), Some(&blobs_dst))
        .await
        .expect_err("backup must fail when referenced blob file is missing");
    assert!(err_missing.to_string().contains("missing pinned artifact blob"));
    assert!(!backup_path.exists(), "partial backup DB must be deleted on failure");

    // Case B: blobs_src_dir is None while pinned refs exist -> must also fail closed & remove partial DB
    let err_none = store
        .online_backup_with_blobs("host-missing", &backup_path, None, None)
        .await
        .expect_err("backup must fail when blob dirs are omitted with pinned refs");
    assert!(err_none.to_string().contains("blob source/destination directory is missing"));
    assert!(!backup_path.exists(), "partial backup DB must be deleted on omitted-dir failure");

    // Case C: write wrong bytes (hash mismatch) -> must fail & clean up DB and partial destination blob
    std::fs::write(blobs_src.join(&missing_sha), b"corrupted-bytes").unwrap();
    let err_hash = store
        .online_backup_with_blobs("host-missing", &backup_path, Some(&blobs_src), Some(&blobs_dst))
        .await
        .expect_err("backup must fail on blob hash mismatch");
    assert!(err_hash.to_string().contains("blob hash mismatch"));
    assert!(!backup_path.exists(), "partial backup DB must be deleted on hash mismatch");
    assert!(!blobs_dst.join(&missing_sha).exists());
    assert!(!blobs_dst.join("secrets").exists());
}
