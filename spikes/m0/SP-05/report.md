# SP-05 — SQLite Persistence & Event Log Spike Report (Round 1 Rework)

- **Spike ID**: SP-05
- **Branch**: `spike/m0-wave1` (Rework addressing `CDX-004`, `CDX-005`, `CDX-012`, `CDX-013`, `CDX-015`)
- **Environment**: Windows 11 (`10.0.26300.0`, `x86_64`), Rust `1.100.1`, SQLx `0.8.6` (`libsqlite3-sys 0.30.1`)
- **Verdict**: **Validated with Constraints**

## 1. Objective
Verify SQLite WAL concurrency with enforced single-writer serialization and strictly ordered commit-then-dispatch, forced `std::process::abort()` crash recovery, duplicate command receipt deduplication, concurrent online backup with real content-addressed blob restoration, full 100% event-pruning recovery via durable `host_state` watermark, bounded pagination, and Korean/English FTS5 search (`trigram` + `< 3`-char fallback).

## 2. Commands & Fixtures
- Fixture: Isolated crate [`spikes/m0/SP-05/`](.) using temporary directories (`tempfile::tempdir()`), 5,000 synthetic Korean/English developer messages, real content-addressed artifact bytes, and `--crash-probe` subprocess.
- Commands:
  ```powershell
  . .\scripts\env-msvc.ps1
  cargo test --manifest-path .\spikes\m0\SP-05\Cargo.toml
  cargo test --manifest-path .\spikes\m0\SP-05\Cargo.toml crash_abort_atomicity_and_wal_recovery -- --nocapture
  cargo run --release --manifest-path .\spikes\m0\SP-05\Cargo.toml -- --run-benchmarks .\spikes\m0\SP-05\raw
  ```

## 3. Expected vs Observed

| Test / Benchmark | Expected | Observed | Evidence |
|---|---|---|---|
| True Concurrent Writers + Readers | 10 parallel writer tasks (50 commands) + 5 parallel duplicate-command tasks + 4 reader tasks run concurrently with 0 `SQLITE_BUSY`, exact dedup (`51` total), and strictly monotonic broadcast order (`1..51`) | Passed | [`raw/test-output.log`](raw/test-output.log) |
| Atomic State + Event Log | Rolled-back tx emits 0 events & stores 0 rows; committed tx dispatches matching `host_seq` after commit | Passed | [`raw/test-output.log`](raw/test-output.log) |
| Forced Crash (`std::process::abort`) | Aborting mid-tx leaves `integrity_check=ok` & 0 uncommitted rows; aborting post-commit before checkpoint preserves WAL rows | Passed (`5 passed; 0 failed` in `8.45s`; zero warnings) | [`raw/crash-recovery.log`](raw/crash-recovery.log) |
| Command Receipt Dedup | Sequential & concurrent duplicate `command_id` returns original `message_id`/`host_seq` with `deduplicated=true` | Passed | [`raw/test-output.log`](raw/test-output.log) |
| Concurrent Online Backup + Real Blob Restore + Full 100% Prune + Pagination | `VACUUM INTO` during active background writes copies DB + real SHA-256 blob (`secrets/` excluded), restored DB count == `snapshot_watermark_seq`; bounded pagination (`limit=7`) fetches all 30 events; pruning **100%** of `events` still returns `SnapshotRequired` with full `conversations` + `messages` snapshot | Passed (`copied_blob_count=1`, `pruned_through_seq=30`, `messages.len()=30`) | [`raw/test-output.log`](raw/test-output.log), [`raw/backup-manifest.json`](raw/backup-manifest.json) |
| Korean/English FTS5 Benchmark (5,000 docs, 15 queries × 10 reps + 3 short `<3` char queries) | Compare exact `doc_id` set equality vs `LIKE` ground truth and repeated latency | `unicode61` missed compound Korean terms (`배포파이프라인`, `파이프라인`, `핸들링` = `0` hits); `trigram` matched exact `LIKE` `doc_id` sets on all 15 queries (`p50=0.41ms`, `p95=4.46ms`, `p99=4.85ms`); `search_messages_hybrid` matched exact `LIKE` results on `<3` char queries (`에러`, `AI`, `DB`) | [`raw/fts5-korean-benchmark.json`](raw/fts5-korean-benchmark.json) |

## 4. Technical Constraints & Limitations
1. **Durable Pruning Boundary Required**: Pruning 100% of `events` causes `MIN(host_seq)` / `MAX(host_seq)` to become `0`, so a separate `host_state (latest_host_seq, pruned_through_seq)` table updated inside the write/prune transaction is mandatory for snapshot resync.
2. **FTS5 `trigram` 3-Character Minimum**: Verified `< 3` char Korean/ASCII queries (`에러`, `AI`, `DB`) must route through the `LIKE` fallback path (`search_messages_hybrid`).
3. **Scale Scope**: Benchmark tested 5,000 synthetic messages from 8 repeating templates; M10 performance gates must measure real multi-month 100k+ message databases and FTS index size.
