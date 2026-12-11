use sp05_sqlite_persistence::{
    sha256_bytes, verify_backup_readonly, AppendMessageInput, BackupStoreLock, PersistenceStore,
    ResyncResult,
};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;
use tokio::sync::broadcast;
use uuid::Uuid;

fn percentile(sorted_ms: &[f64], p: f64) -> f64 {
    if sorted_ms.is_empty() {
        return 0.0;
    }
    let idx = ((sorted_ms.len() - 1) as f64 * p).round() as usize;
    sorted_ms[idx.min(sorted_ms.len() - 1)]
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("--backup-lock-probe") {
        use std::io::Write;
        let lock_dir = PathBuf::from(&args[2]);
        let ready_file = PathBuf::from(&args[3]);
        let mode = args.get(4).map(|s| s.as_str()).unwrap_or("hold_then_abort");
        let _lock = BackupStoreLock::try_acquire(&lock_dir).expect("acquire backup store lock");
        let mut f = std::fs::File::create(&ready_file).expect("create ready file");
        f.write_all(b"LOCK_HELD\n").expect("write ready");
        f.sync_all().expect("sync ready");
        std::thread::sleep(std::time::Duration::from_millis(400));
        if mode == "hold_then_abort" {
            std::process::abort();
        }
        return;
    }

    if args.get(1).map(|s| s.as_str()) == Some("--crash-probe") {
        let db_path = PathBuf::from(&args[2]);
        let mode = args[3].as_str();
        let store = PersistenceStore::open(&db_path, 4).await.expect("open");

        if mode == "backup_staging_abort" {
            let backup_path = PathBuf::from(&args[4]);
            let blobs_src = PathBuf::from(&args[5]);
            let blobs_dst = PathBuf::from(&args[6]);
            let checkpoint_path = PathBuf::from(&args[7]);
            let res = store
                .crash_probe_backup_staging_abort(
                    "host-test",
                    &backup_path,
                    Some(&blobs_src),
                    Some(&blobs_dst),
                    &checkpoint_path,
                )
                .await;
            eprintln!("BACKUP_STAGING_ABORT_DID_NOT_REACH_CHECKPOINT: {:?}", res);
            std::process::exit(42);
        }

        let _ = store
            .append_message_atomic(
                "host-sp05",
                &AppendMessageInput {
                    command_id: "cmd-baseline-1".to_string(),
                    correlation_id: "corr-1".to_string(),
                    causation_id: "cause-1".to_string(),
                    conversation_id: "conv-crash".to_string(),
                    role: "user".to_string(),
                    content_text: "committed baseline message".to_string(),
                    artifact_sha256: None,
                },
                None,
                false,
            )
            .await
            .expect("baseline");

        match mode {
            "uncommitted_abort" => {
                store
                    .crash_probe_uncommitted_abort(
                        "host-sp05",
                        "conv-crash",
                        "uncommitted-msg",
                        "uncommitted-ev",
                    )
                    .await
                    .expect("crash probe abort");
            }
            "committed_abort" => {
                let _ = store
                    .append_message_atomic(
                        "host-sp05",
                        &AppendMessageInput {
                            command_id: "cmd-committed-2".to_string(),
                            correlation_id: "corr-2".to_string(),
                            causation_id: "cause-2".to_string(),
                            conversation_id: "conv-crash".to_string(),
                            role: "agent".to_string(),
                            content_text: "committed must survive WAL abort".to_string(),
                            artifact_sha256: None,
                        },
                        None,
                        false,
                    )
                    .await
                    .expect("commit 2");
                std::process::abort();
            }
            other => panic!("unknown crash mode: {}", other),
        }
    }

    if args.get(1).map(|s| s.as_str()) == Some("--run-benchmarks") {
        let raw_dir = PathBuf::from(&args[2]);
        std::fs::create_dir_all(&raw_dir).expect("mkdir raw");

        let tmp = tempfile::tempdir().expect("tempdir");
        let db_path = tmp.path().join("bench.db");
        let store = PersistenceStore::open(&db_path, 8).await.expect("open");

        let samples = [
            "배포파이프라인에서 Docker Compose 헬스체크 실패 원인 분석 요청",
            "워크트리 격리 환경에서 AuthService::verify_token 단위 테스트 통과",
            "에러핸들링 미들웨어 수정 후 SQLite WAL 트랜잭션 지연시간 측정",
            "컨텍스트 윈도우 초과 방지를 위한 메시지 가상 스크롤 최적화",
            "모바일 PWA 원격 승인 카드 레이아웃 및 한국어 IME 입력 점검",
            "깃허브 액션 워크플로우 캐시 무효화 및 pnpm 의존성 잠금 확인",
            "백그라운드 워커 타임아웃 재시도 정책과 데드락 방지 슬롯 예약",
            "프로젝트 인스펙터 AST 파서 및 모듈 의존성 그래프 추출 완료",
        ];

        let mut seed_docs = Vec::with_capacity(5000);
        for i in 0..5000usize {
            let text = format!(
                "{} (iteration #{}, module=skiff_core::runtime_{}, sha=a8f3e9d{:04x})",
                samples[i % samples.len()],
                i,
                i % 25,
                i
            );
            seed_docs.push((format!("msg-{:05}", i), text));
        }
        store
            .seed_search_docs_batch(&seed_docs)
            .await
            .expect("seed docs");

        // Equivalent single-term / phrase semantics across LIKE, unicode61, trigram (3+ chars)
        let queries = vec![
            ("exact_kr_word", "환경에서"),
            ("compound_kr_full", "배포파이프라인"),
            ("compound_kr_partial", "파이프라인"),
            ("compound_kr_partial_2", "핸들링"),
            ("compound_kr_partial_3", "워크트리"),
            ("mixed_kr_en_phrase", "SQLite WAL"),
            ("code_symbol", "AuthService"),
            ("code_snake", "skiff_core"),
            ("kr_ime_phrase", "한국어 IME"),
            ("kr_partial_4", "스크롤"),
            ("kr_partial_5", "재시도"),
            ("kr_partial_6", "인스펙터"),
            ("hex_sha", "a8f3e9d0100"),
            ("kr_suffix", "최적화"),
            ("kr_partial_7", "의존성"),
        ];

        let reps = 10usize;
        let mut query_results = Vec::new();
        let mut lat_u61 = Vec::new();
        let mut lat_tri = Vec::new();
        let mut lat_like = Vec::new();

        for (label, term) in &queries {
            let fts_phrase = format!("\"{}\"", term.replace('"', ""));
            let like_pat = format!("%{}%", term);

            // Exact doc_id sets for set equality verification
            let like_ids: BTreeSet<i64> = sqlx::query_scalar(
                "SELECT doc_id FROM search_docs WHERE content LIKE ? ORDER BY doc_id ASC",
            )
            .bind(&like_pat)
            .fetch_all(store.read_pool())
            .await
            .expect("like query")
            .into_iter()
            .collect();

            let u61_ids: BTreeSet<i64> = sqlx::query_scalar(
                "SELECT rowid FROM search_fts_unicode61 WHERE search_fts_unicode61 MATCH ? ORDER BY rowid ASC",
            )
            .bind(&fts_phrase)
            .fetch_all(store.read_pool())
            .await
            .expect("u61 query")
            .into_iter()
            .collect();

            let tri_ids: BTreeSet<i64> = sqlx::query_scalar(
                "SELECT rowid FROM search_fts_trigram WHERE search_fts_trigram MATCH ? ORDER BY rowid ASC",
            )
            .bind(&fts_phrase)
            .fetch_all(store.read_pool())
            .await
            .expect("trigram query")
            .into_iter()
            .collect();

            assert_eq!(
                tri_ids, like_ids,
                "trigram doc_id set must exactly equal LIKE ground truth for {}",
                term
            );

            // Repeated latency measurements
            let mut u_runs = Vec::with_capacity(reps);
            let mut t_runs = Vec::with_capacity(reps);
            let mut l_runs = Vec::with_capacity(reps);
            for _ in 0..reps {
                let t0 = Instant::now();
                let _: Vec<i64> = sqlx::query_scalar(
                    "SELECT rowid FROM search_fts_unicode61 WHERE search_fts_unicode61 MATCH ?",
                )
                .bind(&fts_phrase)
                .fetch_all(store.read_pool())
                .await
                .expect("u61 bench");
                let u_ms = t0.elapsed().as_secs_f64() * 1000.0;
                u_runs.push(u_ms);
                lat_u61.push(u_ms);

                let t1 = Instant::now();
                let _: Vec<i64> = sqlx::query_scalar(
                    "SELECT rowid FROM search_fts_trigram WHERE search_fts_trigram MATCH ?",
                )
                .bind(&fts_phrase)
                .fetch_all(store.read_pool())
                .await
                .expect("tri bench");
                let t_ms = t1.elapsed().as_secs_f64() * 1000.0;
                t_runs.push(t_ms);
                lat_tri.push(t_ms);

                let t2 = Instant::now();
                let _: Vec<i64> =
                    sqlx::query_scalar("SELECT doc_id FROM search_docs WHERE content LIKE ?")
                        .bind(&like_pat)
                        .fetch_all(store.read_pool())
                        .await
                        .expect("like bench");
                let l_ms = t2.elapsed().as_secs_f64() * 1000.0;
                l_runs.push(l_ms);
                lat_like.push(l_ms);
            }
            u_runs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            t_runs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            l_runs.sort_by(|a, b| a.partial_cmp(b).unwrap());

            query_results.push(serde_json::json!({
                "label": label,
                "query": term,
                "like_ground_truth_hits": like_ids.len(),
                "unicode61_hits": u61_ids.len(),
                "trigram_hits": tri_ids.len(),
                "trigram_exact_set_match": tri_ids == like_ids,
                "unicode61_p50_ms": (percentile(&u_runs, 0.50) * 1000.0).round() / 1000.0,
                "trigram_p50_ms": (percentile(&t_runs, 0.50) * 1000.0).round() / 1000.0,
                "like_p50_ms": (percentile(&l_runs, 0.50) * 1000.0).round() / 1000.0,
            }));
        }

        // Verify short-query (< 3 chars) hybrid fallback
        let short_queries = ["에러", "AI", "DB"];
        let mut short_results = Vec::new();
        for sq in &short_queries {
            let hybrid_hits = store
                .search_messages_hybrid(sq)
                .await
                .expect("short hybrid");
            let pat = format!("%{}%", sq);
            let like_hits: Vec<i64> = sqlx::query_scalar(
                "SELECT doc_id FROM search_docs WHERE content LIKE ? ORDER BY doc_id ASC",
            )
            .bind(&pat)
            .fetch_all(store.read_pool())
            .await
            .expect("short like");
            assert_eq!(hybrid_hits, like_hits);
            short_results.push(serde_json::json!({
                "query": sq,
                "char_len": sq.chars().count(),
                "hybrid_hits": hybrid_hits.len(),
                "exact_match": hybrid_hits == like_hits,
            }));
        }

        lat_u61.sort_by(|a, b| a.partial_cmp(b).unwrap());
        lat_tri.sort_by(|a, b| a.partial_cmp(b).unwrap());
        lat_like.sort_by(|a, b| a.partial_cmp(b).unwrap());

        let bench_json = serde_json::json!({
            "corpus_docs": 5000,
            "query_count": queries.len(),
            "repetitions_per_query": reps,
            "summary_ms": {
                "unicode61": {
                    "p50": percentile(&lat_u61, 0.50),
                    "p95": percentile(&lat_u61, 0.95),
                    "p99": percentile(&lat_u61, 0.99),
                },
                "trigram": {
                    "p50": percentile(&lat_tri, 0.50),
                    "p95": percentile(&lat_tri, 0.95),
                    "p99": percentile(&lat_tri, 0.99),
                },
                "like_scan": {
                    "p50": percentile(&lat_like, 0.50),
                    "p95": percentile(&lat_like, 0.95),
                    "p99": percentile(&lat_like, 0.99),
                }
            },
            "queries": query_results,
            "short_query_fallback": short_results,
        });
        std::fs::write(
            raw_dir.join("fts5-korean-benchmark.json"),
            serde_json::to_string_pretty(&bench_json).unwrap(),
        )
        .unwrap();

        // Online backup with real blob + full prune snapshot verification
        let blobs_src = tmp.path().join("blobs");
        let blobs_dst = tmp.path().join("backup_blobs");
        std::fs::create_dir_all(&blobs_src).unwrap();
        let blob_bytes = b"SKIFF_SP05_REAL_ARTIFACT_PNG_BYTES";
        let blob_sha = sha256_bytes(blob_bytes);
        std::fs::write(blobs_src.join(&blob_sha), blob_bytes).unwrap();

        let (tx_bus, _rx) = broadcast::channel(64);
        for k in 1..=10 {
            let _ = store
                .append_message_atomic(
                    "host-sp05",
                    &AppendMessageInput {
                        command_id: format!("cmd-bkp-{}", k),
                        correlation_id: Uuid::now_v7().to_string(),
                        causation_id: Uuid::now_v7().to_string(),
                        conversation_id: "conv-bkp".to_string(),
                        role: if k % 2 == 1 { "user" } else { "agent" }.to_string(),
                        content_text: format!("backup message #{}", k),
                        artifact_sha256: if k == 1 { Some(blob_sha.clone()) } else { None },
                    },
                    Some(&tx_bus),
                    false,
                )
                .await
                .expect("append bkp");
        }

        let backup_path = tmp.path().join("online-backup.db");
        let manifest = store
            .online_backup_with_blobs("host-sp05", &backup_path, Some(&blobs_src), Some(&blobs_dst))
            .await
            .expect("backup");
        assert_eq!(manifest.copied_blob_count, 1);
        std::fs::write(
            raw_dir.join("backup-manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        // Verify restored DB hash + integrity in read-only mode BEFORE opening RW store (CLD-019)
        let verified_count = verify_backup_readonly(&backup_path, Some(&blobs_dst), &manifest)
            .await
            .expect("verify backup readonly");
        assert_eq!(verified_count, 10);

        // Prune ALL 10 events -> events table is completely empty, yet SnapshotRequired triggers cleanly
        let pruned = store.prune_events_through("host-sp05", 10).await.expect("prune all");
        assert_eq!(pruned, 10);
        let ev_left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events")
            .fetch_one(store.read_pool())
            .await
            .unwrap();
        assert_eq!(ev_left, 0);

        match store.resync_from_cursor("host-sp05", 2, 50).await.expect("resync") {
            ResyncResult::SnapshotRequired {
                reason,
                pruned_through_seq,
                snapshot_watermark_seq,
                messages,
                ..
            } => {
                assert_eq!(reason, "cursor_pruned");
                assert_eq!(pruned_through_seq, 10);
                assert_eq!(snapshot_watermark_seq, 10);
                assert_eq!(messages.len(), 10);
            }
            other => panic!("expected SnapshotRequired after full prune, got {:?}", other),
        }

        println!("SP-05 BENCHMARKS AND BACKUP/PRUNING VERIFIED");
    }
}
