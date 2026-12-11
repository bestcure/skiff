# SP-05 — SQLite Persistence & Event Log Spike Report (Round 2 Rework)

- **Spike ID**: SP-05
- **Branch**: `spike/m0-wave1` (Rework Round 2 addressing `CDX-004`, `CDX-013`, `CDX-014`, `CDX-016`, `CLD-008`)
- **Environment**: Windows 11 (`10.0.26300.0`, `x86_64`), Rust `1.100.1`, Cargo `1.100.1`, SQLx `0.8.6` (`libsqlite3-sys 0.30.1`)
- **Verdict**: **Validated with Constraints**

## 1. Objective
Verify SQLite WAL concurrency with encapsulated single-writer serialization (no public raw write-pool escape hatch) and ordered commit-then-dispatch, forced `std::process::abort()` crash recovery, duplicate command receipt deduplication, concurrent online backup with mandatory pinned-blob integrity/existence verification, full 100% event-pruning recovery with bounded snapshot pagination, and Korean/English FTS5 search (`trigram` + `< 3`-char fallback).

## 2. Commands & Fixtures
- Fixture: Isolated crate [`spikes/m0/SP-05/`](.) using temporary directories (`tempfile::tempdir()`), 5,000 synthetic Korean/English developer messages, real content-addressed artifact bytes, missing/corrupt blob failure cases, and `--crash-probe` subprocess.
- Commands executed in this run:
  ```powershell
  . .\scripts\env-msvc.ps1
  cargo test --manifest-path .\spikes\m0\SP-05\Cargo.toml
  cargo test --manifest-path .\spikes\m0\SP-05\Cargo.toml --test persistence_tests crash_abort_atomicity_and_wal_recovery -- --nocapture
  cargo run --release --manifest-path .\spikes\m0\SP-05\Cargo.toml -- --run-benchmarks .\spikes\m0\SP-05\raw
  ```

## 3. Expected vs Observed

| Test / Benchmark | Expected | Observed | Evidence |
|---|---|---|---|
| Full Integration Suite (`tests/persistence_tests.rs`) | All 6 integration tests compile cleanly (0 warnings) and pass (`wal_foreign_keys_and_true_concurrent_writers_and_readers`, `atomic_event_commit_then_dispatch_and_rollback_emits_zero`, `duplicate_command_receipt_dedup`, `crash_abort_atomicity_and_wal_recovery`, `concurrent_online_backup_real_blob_restore_full_prune_and_pagination`, `backup_fails_when_pinned_blob_is_missing`) | Passed (`6 passed; 0 failed` in `6.77s`; 0 compiler warnings) | [`raw/test-output.log`](raw/test-output.log) |
| Forced Crash (`crash_abort_atomicity_and_wal_recovery`) | Aborting mid-tx leaves `integrity_check=ok` & 0 uncommitted rows; aborting post-commit before checkpoint preserves WAL rows | Passed (`1 passed; 0 failed; 5 filtered out` in `6.17s`) | [`raw/crash-recovery.log`](raw/crash-recovery.log) |
| Concurrent Backup + Pinned Blob Fail-Closed + Bounded Snapshot Pagination | Missing blob / `None` blob dir / hash mismatch aborts backup and deletes partial `backup.db` + partial blobs; valid backup copies real SHA-256 blob and verifies no `secrets/` artifacts; `SnapshotRequired` respects `page_limit=7` (`messages_has_more=true`) and `fetch_snapshot_messages_page` fetches all 30 rows | Passed (`copied_blob_count=1`, `secrets_excluded=true`, `pruned_through_seq=30`, paginated `7 -> 30` rows) | [`raw/test-output.log`](raw/test-output.log), [`raw/backup-manifest.json`](raw/backup-manifest.json) |
| Korean/English FTS5 Benchmark (5,000 docs, 15 queries × 10 reps + 3 short `<3` char queries) | Compare exact `doc_id` set equality vs `LIKE` ground truth and repeated latency | `unicode61` missed compound Korean terms (`배포파이프라인`, `파이프라인`, `핸들링` = `0` hits); `trigram` matched exact `LIKE` `doc_id` sets on all 15 queries (`p50=0.47ms`, `p95=4.37ms`, `p99=4.82ms`); `search_messages_hybrid` matched exact `LIKE` results on `<3` char queries (`에러`, `AI`, `DB`) | [`raw/fts5-korean-benchmark.json`](raw/fts5-korean-benchmark.json) |

## 4. Technical Constraints & Limitations
1. **Encapsulated Write Serialization & Single Store Ownership**: `PersistenceStore` keeps `write_pool` private (`pub fn write_pool` removed) and exposes only mutex-guarded operations (`append_message_atomic`, `prune_events_through`, `seed_search_docs_batch`, and test-only `crash_probe_uncommitted_abort`). Cross-process mutual exclusion on the database file relies on SP-01's `ExclusiveRuntimeLock` so only one authoritative `PersistenceStore` process opens a given DB in write mode.
2. **Fail-Closed Pinned Blob Verification**: `online_backup_with_blobs` verifies every `artifact_refs.sha256` exists, passes SHA-256 verification before and after copy, rejects omitted blob dirs when pinned refs exist, inspects the destination for disallowed secret files, and deletes partial backup artifacts on any error.
3. **Bounded Snapshot Resync**: Both `conversations` and `messages` inside `ResyncResult::SnapshotRequired` are bounded by `page_limit` (`LIMIT + 1` -> `conversations_has_more`, `messages_has_more`), paired with keyset-paginated `fetch_snapshot_messages_page`.
4. **FTS5 `trigram` 3-Character Minimum & Scale Scope**: `< 3`-char queries (`에러`, `AI`, `DB`) route through `LIKE` in `search_messages_hybrid`; `AI` has `0` hits in this 5,000-doc synthetic corpus. Real 100k+ message DBs and backup throughput remain to be measured in M10.
