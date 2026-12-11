# SP-05 — SQLite Persistence & Event Log Spike Report (Round 3 Rework)

- **Spike ID**: SP-05
- **Parent Revision Tested**: `e41ff493e5a3a83b723cf4381c7ad517bb22c65e` -> Round 3 changes verified on `2026-12-11` (`spike/m0-wave1`)
- **Branch**: `spike/m0-wave1` (Rework Round 3 addressing `CDX-005`, `CDX-004`, `CDX-014`, `CDX-019`, `CLD-012`, `CLD-013`, `CLD-014`)
- **Environment**: Windows 11 (`10.0.26300.0`, `x86_64`), Rust `1.100.1`, Cargo `1.100.1`, SQLx `0.8.6` (`libsqlite3-sys 0.30.1`)
- **Verdict**: **Validated with Constraints** (Windows OS exclusive `.writelock` verified; non-Windows POSIX `flock` stub documented)

## 1. Objective
Verify SQLite WAL concurrency with DB-scoped single-writer ownership (`<db>.writelock` + private `write_pool` behind `write_mutex`), ordered commit-then-dispatch, forced `std::process::abort()` crash recovery, host- and payload-scoped command receipt deduplication, RAII staging-guarded online backup (fail-closed on missing blobs, hash mismatch, I/O errors, or existing target overwrite), watermark-coherent paginated snapshot recovery across multiple conversations with mid-pagination writes, and Korean/English FTS5 search (`trigram` + `< 3`-char escaped `LIKE` fallback).

## 2. Commands & Fixtures
- Fixture: Isolated crate [`spikes/m0/SP-05/`](.) using temporary directories (`tempfile::tempdir()`), 5,000 synthetic Korean/English developer messages, real content-addressed artifact bytes, I/O/missing-blob failure injections, dual-open ownership checks, and `--crash-probe` subprocess.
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
| Full Integration Suite (`tests/persistence_tests.rs`) | All 8 integration tests compile cleanly (0 warnings) and pass (`wal_foreign_keys_and_true_concurrent_writers_and_readers`, `atomic_event_commit_then_dispatch_and_rollback_emits_zero`, `duplicate_command_receipt_dedup`, `crash_abort_atomicity_and_wal_recovery`, `concurrent_online_backup_real_blob_restore_full_prune_and_pagination`, `backup_fails_when_pinned_blob_is_missing`, `second_open_on_same_db_is_rejected_and_unlocked_after_close`, `short_query_like_escaping_and_host_scoped_receipts`) | Passed (`8 passed; 0 failed` in `10.49s`; 0 compiler warnings) | [`raw/test-output.log`](raw/test-output.log) |
| Forced Crash (`crash_abort_atomicity_and_wal_recovery`) | Aborting mid-tx leaves `integrity_check=ok` & 0 uncommitted rows; aborting post-commit before checkpoint preserves WAL rows | Passed (`1 passed; 0 failed; 7 filtered out` in `7.29s`) | [`raw/crash-recovery.log`](raw/crash-recovery.log) |
| Coherent Paginated Snapshot + Prune Clamp (`CDX-005` / `CLD-012`) | Pruning `through_seq=1000` clamps `pruned_through_seq` to `30`; `resync_from_cursor(5, 7)` + `fetch_snapshot_conversations_page` + `fetch_snapshot_messages_page` recover all 15 conversations & 30 messages despite 2 new conversations + 5 messages (`seq 31..35`) inserted mid-pagination, followed by `DeltaEvents` for `seq 31..35` | Passed (`15` conversations, `30` messages recovered, zero post-watermark bleed, then `DeltaEvents` `31..35`) | [`raw/test-output.log`](raw/test-output.log) |
| DB-Scoped Ownership + RAII Backup Guard (`CDX-004` / `CDX-019` / `CLD-013`) | Second `PersistenceStore::open` on same DB rejected until `close()`; I/O error or missing/corrupt blob deletes `.staging` DB & partial blobs; pre-existing backup destination refused; `< 3`-char `%`/`_` escaped; `command_receipts` scoped by `(host_id, command_id)` + payload digest | Passed (all assertions verified) | [`raw/test-output.log`](raw/test-output.log) |
| Release Benchmark Backup + Korean FTS5 (5,000 docs, 15 queries × 10 reps + 3 `<3` char queries) | Online backup produces `backup-manifest.json` (unpruned benchmark run: `watermark=10`, `pruned_through_seq=0`, `copied_blob_count=1`); `trigram` matches exact `LIKE` `doc_id` sets and short `<3` char queries match `LIKE` | Passed (`trigram`: `p50=0.73ms`, `p95=7.27ms`, `p99=8.07ms`; `unicode61` missed Korean compounds `0` hits; `<3` char `에러=625`, `AI=0`, `DB=35` matched `LIKE`) | [`raw/backup-manifest.json`](raw/backup-manifest.json), [`raw/fts5-korean-benchmark.json`](raw/fts5-korean-benchmark.json) |

## 4. Technical Constraints & Limitations
1. **Windows Single-Owner Lock & Non-Windows Stub**: `PersistenceStore::open` acquires an exclusive Windows share-mode-0 OS lock on `<db_path>.writelock`, enforcing single authoritative writer ownership across clones and separate opens/processes on Windows; on `#[cfg(not(windows))]`, the OS-level `flock` guard uses an in-process set stub until POSIX `flock` is implemented in M1.
2. **Coherent Snapshot Contract**: `SnapshotRequired` pins `snapshot_watermark_seq`, filtering both initial pages and `fetch_snapshot_conversations_page` / `fetch_snapshot_messages_page` by `created_seq <= snapshot_watermark_seq`, so writes occurring mid-pagination are excluded cleanly and replayed afterwards via `DeltaEvents`.
3. **RAII Staging Backup Guard**: `online_backup_with_blobs` stages `VACUUM INTO` and verified blob copies under a `BackupStagingGuard` that removes `.staging` DB and destination blobs on any error before atomic publish (`fs::rename`), and refuses to clobber an existing `backup_db_path`.
4. **FTS5 `trigram` Scale Scope**: 5,000 synthetic messages from 8 repeating templates (`AI` has `0` hits in corpus); M10 performance gates must measure 100k+ real messages and backup throughput.
