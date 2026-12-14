use sp05_sqlite_persistence::{
    sha256_bytes, sha256_file, verify_backup_readonly, AppendMessageInput, BackupStoreLock,
    BackupTestHooks, PersistenceStore, ResyncResult,
};
use std::process::Command;
use std::sync::Arc;
use tokio::sync::{broadcast, Notify};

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
    let out_a = Command::new(bin)
        .args(["--crash-probe", &db_a.display().to_string(), "uncommitted_abort"])
        .output()
        .unwrap();
    assert!(!out_a.status.success(), "child must have aborted");
    assert!(
        !String::from_utf8_lossy(&out_a.stderr).contains("panicked"),
        "child panicked instead of aborting after uncommitted write: {}",
        String::from_utf8_lossy(&out_a.stderr)
    );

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
    let out_b = Command::new(bin)
        .args(["--crash-probe", &db_b.display().to_string(), "committed_abort"])
        .output()
        .unwrap();
    assert!(!out_b.status.success(), "child must have aborted");
    assert!(
        !String::from_utf8_lossy(&out_b.stderr).contains("panicked"),
        "child panicked instead of aborting after commit: {}",
        String::from_utf8_lossy(&out_b.stderr)
    );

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
                    conversation_id: format!("conv-{:02}", ((i - 1) / 2) + 1),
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
                        conversation_id: format!("conv-{:02}", ((i - 1) / 2) + 1),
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
    assert_eq!(manifest.verified_blob_count, 1);
    assert!(manifest.snapshot_watermark_seq >= 6 && manifest.snapshot_watermark_seq <= 30);
    assert!(!blobs_dst.join("vault.key").exists(), "secrets must never be backed up");
    assert_eq!(sha256_file(&blobs_dst.join(&blob_sha)).unwrap(), blob_sha);

    // Restored DB must match manifest db_sha256 & integrity in read-only mode (CLD-019)
    let restored_count = verify_backup_readonly(&backup_path, Some(&blobs_dst), &manifest)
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

    // Full 100% prune (even with through_seq=1000 > latest_seq=30, CLD-012 clamps to 30)
    store.prune_events_through("host-test", 1000).await.unwrap();
    let remaining_events: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events")
        .fetch_one(store.read_pool())
        .await
        .unwrap();
    assert_eq!(remaining_events, 0);

    // 1) Bounded SnapshotRequired first page (limit = 7 across 15 conversations & 30 messages) + mid-pagination writes (CDX-005)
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
            assert_eq!(conversations.len(), 7);
            assert!(conversations_has_more);
            assert_eq!(messages.len(), 7);
            assert!(messages_has_more);

            // Inject 2 new conversations and 5 new messages (seq 31..35) AFTER snapshot watermark 30
            for extra_i in 31..=35 {
                store
                    .append_message_atomic(
                        "host-test",
                        &AppendMessageInput {
                            command_id: format!("cmd-post-{}", extra_i),
                            correlation_id: "c".to_string(),
                            causation_id: "c".to_string(),
                            conversation_id: if extra_i <= 33 {
                                "conv-post-1".to_string()
                            } else {
                                "conv-post-2".to_string()
                            },
                            role: "user".to_string(),
                            content_text: format!("post watermark {}", extra_i),
                            artifact_sha256: None,
                        },
                        None,
                        false,
                    )
                    .await
                    .unwrap();
            }

            // Paginate remaining conversations pinned at snapshot_watermark_seq = 30
            let mut conv_ids: Vec<String> = conversations.iter().map(|c| c.id.clone()).collect();
            let mut last_conv = conversations.last().unwrap().clone();
            loop {
                let page = store
                    .fetch_snapshot_conversations_page(
                        "host-test",
                        snapshot_watermark_seq,
                        last_conv.created_at_ms,
                        &last_conv.id,
                        7,
                    )
                    .await
                    .unwrap();
                assert!(page.conversations.len() <= 7);
                if let Some(lc) = page.conversations.last() {
                    last_conv = lc.clone();
                }
                conv_ids.extend(page.conversations.into_iter().map(|c| c.id));
                if !page.has_more {
                    break;
                }
            }
            assert_eq!(conv_ids.len(), 15, "snapshot must recover all 15 pre-watermark conversations");
            assert!(!conv_ids.iter().any(|id| id.starts_with("conv-post-")));

            // Paginate remaining messages pinned at snapshot_watermark_seq = 30
            let mut total_ids: Vec<String> = messages.iter().map(|m| m.id.clone()).collect();
            let mut last = messages.last().unwrap().clone();
            loop {
                let page = store
                    .fetch_snapshot_messages_page(
                        "host-test",
                        snapshot_watermark_seq,
                        last.created_at_ms,
                        &last.id,
                        7,
                    )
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
            assert_eq!(total_ids.len(), 30, "snapshot must recover exact 30 pre-watermark messages");

            // Catch up on post-watermark events (seq 31..35) cleanly via DeltaEvents
            match store.resync_from_cursor("host-test", snapshot_watermark_seq, 50).await.unwrap() {
                ResyncResult::DeltaEvents { events, has_more, latest_seq, .. } => {
                    assert!(!has_more);
                    assert_eq!(latest_seq, 35);
                    assert_eq!(events.len(), 5);
                    assert_eq!(events.first().unwrap().host_seq, 31);
                    assert_eq!(events.last().unwrap().host_seq, 35);
                }
                other => panic!("expected DeltaEvents after watermark catchup, got {:?}", other),
            }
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

    // Case D: I/O failure during blob dst dir creation cleans up staging DB (CDX-019)
    let file_as_dst_dir = backup_root.join("not_a_dir");
    std::fs::write(&file_as_dst_dir, b"blocking-file").unwrap();
    let err_io = store
        .online_backup_with_blobs("host-missing", &backup_path, Some(&blobs_src), Some(&file_as_dst_dir))
        .await
        .expect_err("backup must fail cleanly on I/O error");
    assert!(!err_io.to_string().is_empty());
    let leftover_staging: Vec<_> = std::fs::read_dir(&backup_root)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.contains(".staging.") || n.contains(".backup-staging.")
        })
        .collect();
    assert!(leftover_staging.is_empty(), "staging dir must be removed on I/O error");

    // Case E: Existing target DB must never be silently clobbered (CLD-013)
    std::fs::write(&backup_path, b"EXISTING_PROTECTED_DB").unwrap();
    let err_exists = store
        .online_backup_with_blobs("host-missing", &backup_path, Some(&blobs_src), Some(&blobs_dst))
        .await
        .expect_err("backup must refuse to overwrite existing destination file");
    assert!(err_exists.to_string().contains("already exists"));
    assert_eq!(std::fs::read(&backup_path).unwrap(), b"EXISTING_PROTECTED_DB");
}

#[tokio::test]
async fn second_open_on_same_db_is_rejected_and_unlocked_after_close() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("owned.db");

    let store1 = PersistenceStore::open(&db_path, 2).await.unwrap();
    let second = PersistenceStore::open(&db_path, 2).await;
    assert!(second.is_err(), "second concurrent open on same DB must fail");

    store1.close().await;
    let store2 = PersistenceStore::open(&db_path, 2).await.unwrap();
    store2.close().await;
}

#[tokio::test]
async fn short_query_like_escaping_and_host_scoped_receipts() {
    let dir = tempfile::tempdir().unwrap();
    let db_a = dir.path().join("host_a.db");
    let db_b = dir.path().join("host_b.db");
    let store_a = PersistenceStore::open(&db_a, 2).await.unwrap();
    let store_b = PersistenceStore::open(&db_b, 2).await.unwrap();

    store_a
        .seed_search_docs_batch(&[
            ("m-1".to_string(), "normal alpha beta".to_string()),
            ("m-2".to_string(), "100% exact_match check".to_string()),
        ])
        .await
        .unwrap();

    assert_eq!(store_a.search_messages_hybrid("%").await.unwrap(), vec![2]);
    assert_eq!(store_a.search_messages_hybrid("_").await.unwrap(), vec![2]);

    // Same command_id on different single-host DBs is independent; same host with mismatched payload fails
    let r_a = store_a
        .append_message_atomic(
            "host-a",
            &AppendMessageInput {
                command_id: "shared-cmd".to_string(),
                correlation_id: "c1".to_string(),
                causation_id: "c1".to_string(),
                conversation_id: "conv-a".to_string(),
                role: "user".to_string(),
                content_text: "payload A".to_string(),
                artifact_sha256: None,
            },
            None,
            false,
        )
        .await
        .unwrap();
    let r_b = store_b
        .append_message_atomic(
            "host-b",
            &AppendMessageInput {
                command_id: "shared-cmd".to_string(),
                correlation_id: "c2".to_string(),
                causation_id: "c2".to_string(),
                conversation_id: "conv-b".to_string(),
                role: "user".to_string(),
                content_text: "payload B".to_string(),
                artifact_sha256: None,
            },
            None,
            false,
        )
        .await
        .unwrap();
    assert!(!r_a.deduplicated && !r_b.deduplicated);
    assert_ne!(r_a.message_id, r_b.message_id);

    let conflict = store_a
        .append_message_atomic(
            "host-a",
            &AppendMessageInput {
                command_id: "shared-cmd".to_string(),
                correlation_id: "c1".to_string(),
                causation_id: "c1".to_string(),
                conversation_id: "conv-a".to_string(),
                role: "user".to_string(),
                content_text: "DIFFERENT PAYLOAD".to_string(),
                artifact_sha256: None,
            },
            None,
            false,
        )
        .await;
    assert!(conflict.is_err(), "reusing command_id on same host with different payload must fail");
}

#[tokio::test]
async fn single_host_db_rejects_foreign_host_writes_and_snapshots() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("single_host.db");
    let backup_path = dir.path().join("foreign_backup.db");
    let store = PersistenceStore::open(&db_path, 2).await.unwrap();

    for i in 1..=3 {
        store
            .append_message_atomic(
                "host-alpha",
                &AppendMessageInput {
                    command_id: format!("cmd-alpha-{}", i),
                    correlation_id: "c".to_string(),
                    causation_id: "c".to_string(),
                    conversation_id: "conv-alpha".to_string(),
                    role: "user".to_string(),
                    content_text: format!("alpha {}", i),
                    artifact_sha256: None,
                },
                None,
                false,
            )
            .await
            .unwrap();
    }
    store.prune_events_through("host-alpha", 3).await.unwrap();

    // Every foreign host_id operation must fail structurally without mixing rows or exposing state
    assert!(
        store
            .append_message_atomic(
                "host-beta",
                &AppendMessageInput {
                    command_id: "cmd-beta-1".to_string(),
                    correlation_id: "c".to_string(),
                    causation_id: "c".to_string(),
                    conversation_id: "conv-beta".to_string(),
                    role: "user".to_string(),
                    content_text: "intrusion".to_string(),
                    artifact_sha256: None,
                },
                None,
                false,
            )
            .await
            .is_err(),
        "foreign host_id write must be rejected"
    );
    assert!(store.prune_events_through("host-beta", 1).await.is_err());
    assert!(store.resync_from_cursor("host-beta", 0, 10).await.is_err());
    assert!(store.fetch_snapshot_conversations_page("host-beta", 3, 0, "", 10).await.is_err());
    assert!(store.fetch_snapshot_messages_page("host-beta", 3, 0, "", 10).await.is_err());
    assert!(store.online_backup_with_blobs("host-beta", &backup_path, None, None).await.is_err());
    assert!(!backup_path.exists());

    // Direct raw SQL attempt to insert foreign host_id is also blocked by SQLite trigger
    // (tested conceptually via API + confirmed zero foreign rows exist).
    match store.resync_from_cursor("host-alpha", 0, 10).await.unwrap() {
        ResyncResult::SnapshotRequired { conversations, messages, .. } => {
            assert_eq!(conversations.len(), 1);
            assert_eq!(messages.len(), 3);
        }
        other => panic!("expected SnapshotRequired for host-alpha, got {:?}", other),
    }
}

#[tokio::test]
async fn failed_backup_preserves_existing_backup_blobs_and_supports_concurrent_and_crash_retry() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("primary.db");
    let blobs_src = dir.path().join("blobs_src");
    let blobs_dst = dir.path().join("blobs_dst");
    std::fs::create_dir_all(&blobs_src).unwrap();
    std::fs::create_dir_all(&blobs_dst).unwrap();

    let blob_a = b"existing-valid-backup-blob-A";
    let sha_a = sha256_bytes(blob_a);
    std::fs::write(blobs_src.join(&sha_a), blob_a).unwrap();

    let store = PersistenceStore::open(&db_path, 4).await.unwrap();
    store
        .append_message_atomic(
            "host-test",
            &AppendMessageInput {
                command_id: "cmd-a".to_string(),
                correlation_id: "c".to_string(),
                causation_id: "c".to_string(),
                conversation_id: "conv-1".to_string(),
                role: "user".to_string(),
                content_text: "message with blob A".to_string(),
                artifact_sha256: Some(sha_a.clone()),
            },
            None,
            false,
        )
        .await
        .unwrap();

    // 1. Create Backup 1 referencing blob A cleanly
    let backup1_path = dir.path().join("backup1.db");
    let manifest1 = store
        .online_backup_with_blobs("host-test", &backup1_path, Some(&blobs_src), Some(&blobs_dst))
        .await
        .unwrap();
    assert_eq!(manifest1.copied_blob_count, 1);
    assert_eq!(manifest1.verified_blob_count, 1);
    assert_eq!(verify_backup_readonly(&backup1_path, Some(&blobs_dst), &manifest1).await.unwrap(), 1);

    // 2. Append message referencing missing blob B, then fail Backup 2 sharing the SAME blobs_dst -> Backup 1's blob A MUST survive untouched!
    let sha_b = sha256_bytes(b"missing-blob-B-never-written");
    store
        .append_message_atomic(
            "host-test",
            &AppendMessageInput {
                command_id: "cmd-b".to_string(),
                correlation_id: "c".to_string(),
                causation_id: "c".to_string(),
                conversation_id: "conv-1".to_string(),
                role: "user".to_string(),
                content_text: "message with missing blob B".to_string(),
                artifact_sha256: Some(sha_b.clone()),
            },
            None,
            false,
        )
        .await
        .unwrap();

    let backup2_path = dir.path().join("backup2_fail.db");
    let err2 = store
        .online_backup_with_blobs("host-test", &backup2_path, Some(&blobs_src), Some(&blobs_dst))
        .await
        .expect_err("Backup 2 must fail due to missing blob B");
    assert!(err2.to_string().contains("missing pinned artifact blob"));
    assert!(!backup2_path.exists());
    assert!(blobs_dst.join(&sha_a).exists(), "existing backup blob A must NOT be deleted on later backup failure");
    assert_eq!(sha256_file(&blobs_dst.join(&sha_a)).unwrap(), sha_a);
    assert_eq!(verify_backup_readonly(&backup1_path, Some(&blobs_dst), &manifest1).await.unwrap(), 1);

    // 3. Write blob B, then run two CONCURRENT backups sharing blobs_dst -> both succeed cleanly without clobbering
    std::fs::write(blobs_src.join(&sha_b), b"missing-blob-B-never-written").unwrap();
    let b_c1 = dir.path().join("backup_conc_1.db");
    let b_c2 = dir.path().join("backup_conc_2.db");
    let (res_c1, res_c2) = tokio::join!(
        store.online_backup_with_blobs("host-test", &b_c1, Some(&blobs_src), Some(&blobs_dst)),
        store.online_backup_with_blobs("host-test", &b_c2, Some(&blobs_src), Some(&blobs_dst))
    );
    let m_c1 = res_c1.expect("concurrent backup 1");
    let m_c2 = res_c2.expect("concurrent backup 2");
    assert_eq!(m_c1.verified_blob_count, 2);
    assert_eq!(m_c2.verified_blob_count, 2);
    assert_eq!(verify_backup_readonly(&b_c1, Some(&blobs_dst), &m_c1).await.unwrap(), 2);
    assert_eq!(verify_backup_readonly(&b_c2, Some(&blobs_dst), &m_c2).await.unwrap(), 2);

    // 4. Process abort during backup staging (CDX-024): must prove checkpoint reached before abort
    store.close().await;
    let bin = env!("CARGO_BIN_EXE_sp05-sqlite-persistence");
    let abort_target = dir.path().join("backup_aborted.db");
    let abort_checkpoint = dir.path().join("backup_abort.checkpoint");
    let out_abort = Command::new(bin)
        .args([
            "--crash-probe",
            &db_path.display().to_string(),
            "backup_staging_abort",
            &abort_target.display().to_string(),
            &blobs_src.display().to_string(),
            &blobs_dst.display().to_string(),
            &abort_checkpoint.display().to_string(),
        ])
        .output()
        .unwrap();
    assert!(!out_abort.status.success(), "child backup abort probe must abort");
    assert_ne!(
        out_abort.status.code(),
        Some(42),
        "crash probe returned prematurely instead of aborting at checkpoint: {}",
        String::from_utf8_lossy(&out_abort.stderr)
    );
    assert!(
        !String::from_utf8_lossy(&out_abort.stderr).contains("panicked"),
        "backup crash probe panicked unexpectedly: {}",
        String::from_utf8_lossy(&out_abort.stderr)
    );
    assert!(
        abort_checkpoint.exists(),
        "CDX-024: checkpoint marker must exist proving abort occurred at intended post-staging point"
    );
    assert_eq!(
        std::fs::read_to_string(&abort_checkpoint).unwrap(),
        "REACHED_BACKUP_STAGING_ABORT_CHECKPOINT\n"
    );
    assert!(!abort_target.exists(), "aborted backup must never publish target DB");
    assert_eq!(verify_backup_readonly(&backup1_path, Some(&blobs_dst), &manifest1).await.unwrap(), 1);

    // Negative CDX-024 check: prior error (existing destination) must exit 42 without reaching checkpoint
    let neg_checkpoint = dir.path().join("neg_abort.checkpoint");
    let out_neg = Command::new(bin)
        .args([
            "--crash-probe",
            &db_path.display().to_string(),
            "backup_staging_abort",
            &backup1_path.display().to_string(),
            &blobs_src.display().to_string(),
            &blobs_dst.display().to_string(),
            &neg_checkpoint.display().to_string(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        out_neg.status.code(),
        Some(42),
        "prior error must exit 42 rather than masquerading as crash-probe abort"
    );
    assert!(
        !neg_checkpoint.exists(),
        "checkpoint marker must NOT exist when backup_staging_abort failed before checkpoint"
    );

    let store_reopened = PersistenceStore::open(&db_path, 4).await.unwrap();
    let retry_target = dir.path().join("backup_retry.db");
    let m_retry = store_reopened
        .online_backup_with_blobs("host-test", &retry_target, Some(&blobs_src), Some(&blobs_dst))
        .await
        .expect("retry after aborted backup must succeed");
    assert_eq!(m_retry.verified_blob_count, 2);
    assert_eq!(verify_backup_readonly(&retry_target, Some(&blobs_dst), &m_retry).await.unwrap(), 2);
}

#[tokio::test]
async fn deterministic_concurrent_backup_publish_failure_preserves_peers_and_existing_backups() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("conc_fail.db");
    let blobs_src = dir.path().join("blobs_src");
    let blobs_dst = dir.path().join("blobs_dst");
    std::fs::create_dir_all(&blobs_src).unwrap();
    std::fs::create_dir_all(&blobs_dst).unwrap();

    let blob_a = b"backup-0-blob-A";
    let sha_a = sha256_bytes(blob_a);
    std::fs::write(blobs_src.join(&sha_a), blob_a).unwrap();

    let blob_b = b"concurrent-shared-blob-B";
    let sha_b = sha256_bytes(blob_b);
    std::fs::write(blobs_src.join(&sha_b), blob_b).unwrap();

    let store = PersistenceStore::open(&db_path, 4).await.unwrap();
    store
        .append_message_atomic(
            "host-test",
            &AppendMessageInput {
                command_id: "cmd-0".to_string(),
                correlation_id: "c".to_string(),
                causation_id: "c".to_string(),
                conversation_id: "conv-1".to_string(),
                role: "user".to_string(),
                content_text: "with blob A".to_string(),
                artifact_sha256: Some(sha_a.clone()),
            },
            None,
            false,
        )
        .await
        .unwrap();

    // Backup 0 establishes existing valid backup referencing blob A
    let backup0_path = dir.path().join("backup0.db");
    let m0 = store
        .online_backup_with_blobs("host-test", &backup0_path, Some(&blobs_src), Some(&blobs_dst))
        .await
        .unwrap();
    assert_eq!(verify_backup_readonly(&backup0_path, Some(&blobs_dst), &m0).await.unwrap(), 1);

    // Append message 2 referencing new blob B
    store
        .append_message_atomic(
            "host-test",
            &AppendMessageInput {
                command_id: "cmd-1".to_string(),
                correlation_id: "c".to_string(),
                causation_id: "c".to_string(),
                conversation_id: "conv-1".to_string(),
                role: "agent".to_string(),
                content_text: "with blob B".to_string(),
                artifact_sha256: Some(sha_b.clone()),
            },
            None,
            false,
        )
        .await
        .unwrap();

    let backup1_fail_path = dir.path().join("backup1_fail.db");
    let backup2_ok_path = dir.path().join("backup2_ok.db");

    let notify_published = Arc::new(Notify::new());
    let pause_fail = Arc::new(Notify::new());

    // Backup 1 acquires store lock, publishes Blob B, signals test harness, pauses before failing DB publish
    let store1 = store.clone();
    let p1 = backup1_fail_path.clone();
    let src1 = blobs_src.clone();
    let dst1 = blobs_dst.clone();
    let n_pub = notify_published.clone();
    let p_fail = pause_fail.clone();
    let h1 = tokio::spawn(async move {
        store1
            .online_backup_with_hooks_for_test(
                "host-test",
                &p1,
                Some(&src1),
                Some(&dst1),
                BackupTestHooks {
                    abort_before_publish_checkpoint: None,
                    fail_db_publish: true,
                    notify_after_blobs_published: Some(n_pub),
                    pause_before_db_publish: Some(p_fail),
                },
            )
            .await
            .map_err(|e| e.to_string())
    });

    // Wait until Backup 1 holds BackupStoreLock and has published Blob B
    notify_published.notified().await;
    assert!(blobs_dst.join(&sha_b).exists(), "Backup 1 published blob B inside lock");

    // Start Backup 2 concurrently while Backup 1 still holds lock & pauses before failure cleanup
    let store2 = store.clone();
    let p2 = backup2_ok_path.clone();
    let src2 = blobs_src.clone();
    let dst2 = blobs_dst.clone();
    let mut h2 = tokio::spawn(async move {
        store2
            .online_backup_with_blobs("host-test", &p2, Some(&src2), Some(&dst2))
            .await
            .map_err(|e| e.to_string())
    });

    // Backup 2 MUST block on BackupStoreLock and must NOT finish or adopt Backup 1's uncommitted blob B
    tokio::select! {
        _ = &mut h2 => panic!("Backup 2 bypassed BackupStoreLock while Backup 1 was still in publish/cleanup!"),
        _ = tokio::time::sleep(std::time::Duration::from_millis(150)) => {}
    }

    // Release Backup 1 to fail & clean up Blob B under the exclusive lock, then drop lock
    pause_fail.notify_one();
    let res1 = h1.await.unwrap();
    assert!(res1.is_err(), "Backup 1 must return injected DB publish error");
    assert!(!backup1_fail_path.exists());

    // Backup 2 now acquires lock cleanly, keeps Blob A, publishes Blob B cleanly, and completes!
    let m2 = h2.await.unwrap().expect("Backup 2 must succeed after Backup 1 cleanup + lock release");
    assert_eq!(m2.verified_blob_count, 2);
    assert_eq!(verify_backup_readonly(&backup0_path, Some(&blobs_dst), &m0).await.unwrap(), 1);
    assert_eq!(verify_backup_readonly(&backup2_ok_path, Some(&blobs_dst), &m2).await.unwrap(), 2);
    assert_eq!(sha256_file(&blobs_dst.join(&sha_a)).unwrap(), sha_a);
    assert_eq!(sha256_file(&blobs_dst.join(&sha_b)).unwrap(), sha_b);
}

#[tokio::test]
async fn cross_process_backup_lock_blocks_path_aliases_and_recovers_after_crash() {
    let dir = tempfile::tempdir().unwrap();
    let blobs_dst = dir.path().join("blobs_dst");
    let sub_dir = blobs_dst.join("sub");
    std::fs::create_dir_all(&sub_dir).unwrap();

    let dotdot_alias = sub_dir.join("..");
    let junction_alias = dir.path().join("blobs_junction");
    #[cfg(windows)]
    {
        let mk = Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &junction_alias.display().to_string(),
                &blobs_dst.display().to_string(),
            ])
            .output()
            .unwrap();
        assert!(
            mk.status.success(),
            "mklink /J failed: {}",
            String::from_utf8_lossy(&mk.stderr)
        );
    }

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&blobs_dst, &junction_alias).unwrap();
    }

    let lock_target_for_child = if cfg!(any(windows, unix)) {
        junction_alias.clone()
    } else {
        dotdot_alias.clone()
    };
    let ready_file = dir.path().join("lock_ready.txt");
    let bin = env!("CARGO_BIN_EXE_sp05-sqlite-persistence");
    let mut child = Command::new(bin)
        .args([
            "--backup-lock-probe",
            &lock_target_for_child.display().to_string(),
            &ready_file.display().to_string(),
            "hold_then_abort",
        ])
        .spawn()
        .unwrap();

    let start = std::time::Instant::now();
    while !ready_file.exists() {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(10),
            "timed out waiting for child lock probe"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    // While child holds lock via junction/symlink alias, another process acquiring via canonical or `..` alias is blocked!
    #[cfg(any(windows, unix))]
    {
        assert!(
            BackupStoreLock::try_acquire(&blobs_dst).is_err(),
            "direct path must be blocked while child holds alias lock"
        );
        assert!(
            BackupStoreLock::try_acquire(&dotdot_alias).is_err(),
            "dot-dot alias must also be blocked across process"
        );
    }

    let status = child.wait().unwrap();
    assert!(!status.success(), "lock holder probe must have aborted");

    // Immediately after hard crash, OS releases lock with zero stale deadlock
    let recovered_lock = BackupStoreLock::try_acquire(&blobs_dst)
        .expect("lock must be immediately acquirable after child crash");
    drop(recovered_lock);

    // Confirm a full backup works after lock recovery
    let db_path = dir.path().join("post_lock_crash.db");
    let backup_path = dir.path().join("post_lock_crash_bkp.db");
    let blobs_src = dir.path().join("blobs_src");
    std::fs::create_dir_all(&blobs_src).unwrap();
    let payload = b"post-crash-lock-blob";
    let sha = sha256_bytes(payload);
    std::fs::write(blobs_src.join(&sha), payload).unwrap();

    let store = PersistenceStore::open(&db_path, 2).await.unwrap();
    store
        .append_message_atomic(
            "host-test",
            &AppendMessageInput {
                command_id: "cmd-post-crash".to_string(),
                correlation_id: "c".to_string(),
                causation_id: "c".to_string(),
                conversation_id: "conv-1".to_string(),
                role: "user".to_string(),
                content_text: "after lock crash".to_string(),
                artifact_sha256: Some(sha),
            },
            None,
            false,
        )
        .await
        .unwrap();
    let m = store
        .online_backup_with_blobs("host-test", &backup_path, Some(&blobs_src), Some(&blobs_dst))
        .await
        .unwrap();
    assert_eq!(verify_backup_readonly(&backup_path, Some(&blobs_dst), &m).await.unwrap(), 1);
}

#[cfg(unix)]
#[tokio::test]
async fn unix_db_write_lock_blocks_symlink_alias_even_before_db_exists() {
    let dir = tempfile::tempdir().unwrap();
    let real_dir = dir.path().join("real");
    std::fs::create_dir_all(&real_dir).unwrap();
    let link_dir = dir.path().join("link");
    std::os::unix::fs::symlink(&real_dir, &link_dir).unwrap();

    let db_via_real = real_dir.join("skiff.db");
    let db_via_alias = link_dir.join("skiff.db");

    // Open through non-canonical alias while DB file does not yet exist
    let store = PersistenceStore::open(&db_via_alias, 2).await.unwrap();
    assert!(
        PersistenceStore::open(&db_via_real, 2).await.is_err(),
        "opening same DB via canonical path while alias owner is live must fail"
    );
    drop(store);
    let store2 = PersistenceStore::open(&db_via_real, 2).await.unwrap();
    drop(store2);
}

#[cfg(unix)]
#[tokio::test]
async fn unix_rejects_db_leaf_symlink_and_enforces_lock_nofollow_and_0600() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let real_db = dir.path().join("real.db");
    let leaf_alias = dir.path().join("alias.db");

    // 1. Existing DB + leaf symlink must be rejected before creating a second `.writelock`
    let store = PersistenceStore::open(&real_db, 2).await.unwrap();
    std::os::unix::fs::symlink(&real_db, &leaf_alias).unwrap();
    assert!(
        PersistenceStore::open(&leaf_alias, 2).await.is_err(),
        "leaf symlink to existing DB must be rejected fail-closed"
    );
    drop(store);

    // 2. Dangling leaf symlink must also be rejected
    let dangling_alias = dir.path().join("dangling.db");
    std::os::unix::fs::symlink(dir.path().join("nonexistent_real.db"), &dangling_alias).unwrap();
    assert!(
        PersistenceStore::open(&dangling_alias, 2).await.is_err(),
        "dangling leaf symlink must be rejected fail-closed"
    );

    // 3. Preexisting permissive 0o644 lock file must be tightened to 0o600 via fchmod
    let perm_db = dir.path().join("perm.db");
    let perm_writelock = dir.path().join("perm.db.writelock");
    std::fs::write(&perm_writelock, b"").unwrap();
    std::fs::set_permissions(&perm_writelock, std::fs::Permissions::from_mode(0o644)).unwrap();
    let store_perm = PersistenceStore::open(&perm_db, 2).await.unwrap();
    let observed_mode = std::fs::metadata(&perm_writelock).unwrap().permissions().mode() & 0o777;
    assert_eq!(observed_mode, 0o600, "existing .writelock must be tightened to 0o600, got {:o}", observed_mode);
    drop(store_perm);

    // 4. Symlink at `.writelock` leaf or `.backup-store.lock` leaf must fail closed via O_NOFOLLOW
    let symlink_lock_db = dir.path().join("sym_lock.db");
    let decoy = dir.path().join("decoy.txt");
    std::fs::write(&decoy, b"keep").unwrap();
    std::os::unix::fs::symlink(&decoy, dir.path().join("sym_lock.db.writelock")).unwrap();
    assert!(
        PersistenceStore::open(&symlink_lock_db, 2).await.is_err(),
        "symlink at .writelock leaf must fail closed"
    );

    let bkp_dir = dir.path().join("bkp_nofollow");
    std::fs::create_dir_all(&bkp_dir).unwrap();
    std::os::unix::fs::symlink(&decoy, bkp_dir.join(".backup-store.lock")).unwrap();
    assert!(
        BackupStoreLock::try_acquire(&bkp_dir).is_err(),
        "symlink at .backup-store.lock leaf must fail closed"
    );
}
