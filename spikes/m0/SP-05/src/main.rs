use sp05_sqlite_persistence::{
    append_message_atomic, init_schema, online_backup, open_pool, resync_from_cursor,
    AppendMessageInput, ResyncResult,
};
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
    if args.get(1).map(|s| s.as_str()) == Some("--crash-probe") {
        let db_path = PathBuf::from(&args[2]);
        let mode = args[3].as_str();
        let pool = open_pool(&db_path, 4).await.expect("open");
        init_schema(&pool).await.expect("init");

        // Always ensure baseline committed row #1 exists
        let _ = append_message_atomic(
            &pool,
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
                let mut tx = pool.begin().await.expect("begin");
                sqlx::query("INSERT INTO messages (id, conversation_id, role, created_at_ms) VALUES ('uncommitted-msg', 'conv-crash', 'agent', 999)")
                    .execute(&mut *tx)
                    .await
                    .expect("insert msg");
                sqlx::query("INSERT INTO events (event_id, host_id, event_type, correlation_id, causation_id, payload_json, created_at_ms) VALUES ('uncommitted-ev', 'host-sp05', 'message.appended', 'c', 'c', '{}', 999)")
                    .execute(&mut *tx)
                    .await
                    .expect("insert ev");
                // Intentionally drop/abort process BEFORE commit
                std::process::abort();
            }
            "committed_abort" => {
                let _ = append_message_atomic(
                    &pool,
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
                // Immediately abort before explicit WAL checkpoint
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
        let pool = open_pool(&db_path, 8).await.expect("open");
        init_schema(&pool).await.expect("init");

        // 1. Seed 5,000 realistic Korean + English developer messages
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

        let mut tx = pool.begin().await.expect("begin seed");
        for i in 0..5000usize {
            let text = format!(
                "{} (iteration #{}, module=skiff_core::runtime_{}, sha=a8f3e9d{:04x})",
                samples[i % samples.len()],
                i,
                i % 25,
                i
            );
            let msg_id = format!("msg-{:05}", i);
            let res = sqlx::query("INSERT INTO search_docs (message_id, content) VALUES (?, ?)")
                .bind(&msg_id)
                .bind(&text)
                .execute(&mut *tx)
                .await
                .expect("insert doc");
            let doc_id = res.last_insert_rowid();
            sqlx::query("INSERT INTO search_fts_unicode61 (rowid, content) VALUES (?, ?)")
                .bind(doc_id)
                .bind(&text)
                .execute(&mut *tx)
                .await
                .expect("fts unicode61");
            sqlx::query("INSERT INTO search_fts_trigram (rowid, content) VALUES (?, ?)")
                .bind(doc_id)
                .bind(&text)
                .execute(&mut *tx)
                .await
                .expect("fts trigram");
        }
        tx.commit().await.expect("commit seed");

        // Benchmark queries covering exact KR, compound KR partial substring, mixed KR/EN, code identifiers
        let queries = vec![
            ("exact_kr_word", "환경에서", "환경에서"),
            ("compound_kr_full", "배포파이프라인", "배포파이프라인"),
            ("compound_kr_partial", "파이프라인", "파이프라인"),
            ("compound_kr_partial_2", "핸들링", "핸들링"),
            ("compound_kr_partial_3", "워크트리", "워크트리"),
            ("mixed_kr_en", "SQLite WAL", "SQLite"),
            ("code_symbol", "AuthService", "AuthService"),
            ("code_snake", "skiff_core", "skiff_core"),
            ("kr_ime", "한국어 IME", "한국어"),
            ("kr_partial_4", "스크롤", "스크롤"),
            ("kr_partial_5", "재시도", "재시도"),
            ("kr_partial_6", "인스펙터", "인스펙터"),
            ("hex_sha", "a8f3e9d0100", "a8f3e9d0100"),
            ("kr_suffix", "최적화", "최적화"),
            ("kr_partial_7", "의존성", "의존성"),
        ];

        let mut query_results = Vec::new();
        let mut lat_u61 = Vec::new();
        let mut lat_tri = Vec::new();
        let mut lat_like = Vec::new();

        for (label, fts_q, like_q) in &queries {
            // Warm up + measure unicode61
            let t0 = Instant::now();
            let u61_count: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM search_fts_unicode61 WHERE search_fts_unicode61 MATCH ?",
            )
            .bind(fts_q)
            .fetch_one(&pool)
            .await
            .unwrap_or(-1);
            let u61_ms = t0.elapsed().as_secs_f64() * 1000.0;
            lat_u61.push(u61_ms);

            // trigram requires >= 3 chars per token; handle phrase safely with quotes
            let tri_expr = format!("\"{}\"", fts_q.replace('"', ""));
            let t1 = Instant::now();
            let tri_count: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM search_fts_trigram WHERE search_fts_trigram MATCH ?",
            )
            .bind(&tri_expr)
            .fetch_one(&pool)
            .await
            .unwrap_or(-1);
            let tri_ms = t1.elapsed().as_secs_f64() * 1000.0;
            lat_tri.push(tri_ms);

            let like_pat = format!("%{}%", like_q);
            let t2 = Instant::now();
            let like_count: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM search_docs WHERE content LIKE ?")
                    .bind(&like_pat)
                    .fetch_one(&pool)
                    .await
                    .unwrap_or(-1);
            let like_ms = t2.elapsed().as_secs_f64() * 1000.0;
            lat_like.push(like_ms);

            query_results.push(serde_json::json!({
                "label": label,
                "query": fts_q,
                "like_ground_truth_hits": like_count,
                "unicode61_hits": u61_count,
                "trigram_hits": tri_count,
                "unicode61_ms": (u61_ms * 1000.0).round() / 1000.0,
                "trigram_ms": (tri_ms * 1000.0).round() / 1000.0,
                "like_ms": (like_ms * 1000.0).round() / 1000.0,
            }));
        }

        lat_u61.sort_by(|a, b| a.partial_cmp(b).unwrap());
        lat_tri.sort_by(|a, b| a.partial_cmp(b).unwrap());
        lat_like.sort_by(|a, b| a.partial_cmp(b).unwrap());

        let bench_json = serde_json::json!({
            "corpus_docs": 5000,
            "query_count": queries.len(),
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
        });
        std::fs::write(
            raw_dir.join("fts5-korean-benchmark.json"),
            serde_json::to_string_pretty(&bench_json).unwrap(),
        )
        .unwrap();

        // 2. Online backup + restore + pruning snapshot resync evidence
        let (tx_bus, _rx) = broadcast::channel(64);
        for k in 1..=10 {
            let _ = append_message_atomic(
                &pool,
                "host-sp05",
                &AppendMessageInput {
                    command_id: format!("cmd-bkp-{}", k),
                    correlation_id: Uuid::now_v7().to_string(),
                    causation_id: Uuid::now_v7().to_string(),
                    conversation_id: "conv-bkp".to_string(),
                    role: if k % 2 == 1 { "user" } else { "agent" }.to_string(),
                    content_text: format!("backup message #{}", k),
                    artifact_sha256: if k == 1 {
                        Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".to_string())
                    } else {
                        None
                    },
                },
                Some(&tx_bus),
                false,
            )
            .await
            .expect("append bkp");
        }

        let backup_path = tmp.path().join("online-backup.db");
        let manifest = online_backup(&pool, "host-sp05", &backup_path)
            .await
            .expect("backup");
        std::fs::write(
            raw_dir.join("backup-manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        // Verify restored DB integrity and counts
        let restored_pool = open_pool(&backup_path, 2).await.expect("open backup");
        let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&restored_pool)
            .await
            .expect("integrity");
        assert_eq!(integrity, "ok");

        // Verify 90-day event pruning triggers SnapshotRequired for stale cursor
        sqlx::query("DELETE FROM events WHERE host_seq <= 5")
            .execute(&pool)
            .await
            .expect("prune");
        match resync_from_cursor(&pool, 2).await.expect("resync") {
            ResyncResult::SnapshotRequired {
                reason,
                earliest_available_seq,
                snapshot_watermark_seq,
                message_count,
                ..
            } => {
                assert_eq!(reason, "cursor_pruned");
                assert_eq!(earliest_available_seq, 6);
                assert_eq!(snapshot_watermark_seq, 10);
                assert_eq!(message_count, 10);
            }
            other => panic!("expected SnapshotRequired, got {:?}", other),
        }

        // Verify fresh cursor still gets delta events
        match resync_from_cursor(&pool, 7).await.expect("delta") {
            ResyncResult::DeltaEvents { events, .. } => {
                assert_eq!(events.len(), 3);
            }
            other => panic!("expected DeltaEvents, got {:?}", other),
        }

        println!("SP-05 BENCHMARKS AND BACKUP/PRUNING VERIFIED");
    }
}
