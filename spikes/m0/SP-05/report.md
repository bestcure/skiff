# SP-05 — SQLite Persistence & Event Log Spike Report (Round 4 Rework)

- **Spike ID**: SP-05
- **Provenance & Code Commit Policy**: Verified on `2026-12-11` over parent `373e37d8afde23340110e8e3fb8bc65d4f096f3f` (`spike/m0-wave1`); exact source/raw hashes and Candidate Code Commit vs Report Archive Commit separation are recorded in [`../provenance-manifest.json`](../provenance-manifest.json).
- **Environment**: Windows 11 (`10.0.26300.0`, `x86_64`), Rust `1.100.1`, Cargo `1.100.1`, SQLx `0.8.6` (`libsqlite3-sys 0.30.1`)
- **Verdict**: **Validated with Constraints** (Windows `.writelock` exclusive owner verified; non-Windows POSIX `flock` stub documented)

## 1. Objective
Verify SQLite WAL concurrency with DB-scoped single-writer ownership (`<db>.writelock` + private `write_pool` behind `write_mutex`), structural single-host database isolation (`host_identity` singleton + SQLite `BEFORE INSERT` triggers + `host_id`-filtered snapshots), ordered commit-then-dispatch, forced `std::process::abort()` crash recovery, host- and payload-scoped command receipt deduplication, attempt-isolated backup staging (`AttemptStagingGuard`) preserving pre-existing backup blobs on later failures, read-only pre/post `db_sha256` restore verification (`verify_backup_readonly`), watermark-coherent paginated snapshot recovery across multiple conversations with mid-pagination writes, and Korean/English FTS5 search (`trigram` + `< 3`-char escaped `LIKE` fallback).

## 2. Commands & Fixtures
- Fixture: Isolated crate [`spikes/m0/SP-05/`](.) using temporary directories (`tempfile::tempdir()`), 5,000 synthetic Korean/English developer messages, real content-addressed artifact bytes, shared-destination failure + concurrent backup + child crash/retry harnesses, foreign-host rejection checks, and `--crash-probe` subprocess.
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
| Full Integration Suite (`tests/persistence_tests.rs`) | All 10 integration tests compile cleanly (0 warnings) and pass | Passed (`10 passed; 0 failed` in `10.99s`; 0 compiler warnings) | [`raw/test-output.log`](raw/test-output.log) |
| Forced Crash (`crash_abort_atomicity_and_wal_recovery`) | Aborting mid-tx (`uncommitted_abort` with `host_id` included, non-panic abort) leaves `integrity_check=ok` & 0 uncommitted rows; aborting post-commit preserves WAL rows | Passed (`1 passed; 0 failed; 9 filtered out` in `8.80s`; zero panics) | [`raw/crash-recovery.log`](raw/crash-recovery.log) |
| Per-Attempt Staging & Pre-Existing Backup Blob Protection (`CDX-021`, `CLD-019`) | Prior backup blob A preserved after Backup 2 fails on missing blob B; Backup 1 DB + blob pass `verify_backup_readonly` with invariant `db_sha256` before/after read-only open; 2 concurrent backups share `blobs_dst`; mid-staging `backup_staging_abort` crash leaves Backup 1 intact and retry succeeds | Passed (`failed_backup_preserves_existing_backup_blobs_and_supports_concurrent_and_crash_retry`, `verified_blob_count=2`) | [`raw/test-output.log`](raw/test-output.log) |
| Single-Host DB Isolation (`CDX-023`) | First write binds immutable `host_identity`; foreign `host_id` rejected across `append_message_atomic`, `prune_events_through`, `resync_from_cursor`, snapshot pagination, and `online_backup_with_blobs`; `conversations`/`messages` also enforce `host_id` triggers | Passed (`single_host_db_rejects_foreign_host_writes_and_snapshots`) | [`raw/test-output.log`](raw/test-output.log) |
| Coherent Paginated Snapshot + Prune Clamp (`CDX-005` / `CLD-012`) | `prune_events_through(1000)` clamps to `30`; `resync_from_cursor(5, 7)` + conversation/message pagination recover all 15 conversations & 30 messages despite 2 new conversations + 5 messages (`seq 31..35`) injected mid-pagination, then `DeltaEvents` delivers `31..35` | Passed (15 conversations, 30 messages, then `DeltaEvents` `31..35`) | [`raw/test-output.log`](raw/test-output.log) |
| Release Benchmark Backup + Korean FTS5 (5,000 docs, 15 queries × 10 reps + 3 `<3` char queries) | Unpruned benchmark backup (`watermark=10`, `pruned_through_seq=0`, `copied_blob_count=1`, `verified_blob_count=1`) passes `verify_backup_readonly`; `trigram` matches exact `LIKE` `doc_id` sets and `<3` char queries match `LIKE` | Passed (`trigram`: `p50=0.70ms`, `p95=6.76ms`, `p99=8.94ms`; `unicode61` missed Korean compounds `0` hits; `<3` char `에러=625`, `AI=0`, `DB=35` matched `LIKE`) | [`raw/backup-manifest.json`](raw/backup-manifest.json), [`raw/fts5-korean-benchmark.json`](raw/fts5-korean-benchmark.json) |

## 4. Technical Constraints & Limitations
1. **Single-Host DB Enforcement (`CDX-023`)**: `host_identity (singleton=1)` + `BEFORE INSERT` triggers + transaction/read checks prevent mixing multiple `host_id` values in one store DB; no multi-host DB multiplexing is allowed.
2. **Attempt-Owned Staging & Non-Destructive Cleanup (`CDX-021`)**: `online_backup_with_blobs` stages `VACUUM INTO` and new blobs inside `.backup-staging.<pid>.<uuid>/`, verifies pre-existing blobs in `blobs_dst_dir` in-place without overwriting or registering them for deletion, publishes new blobs via atomic `hard_link` before target DB `hard_link`, and deletes only its own staging dir / newly published blobs on error.
3. **Read-Only Backup Integrity Check (`CLD-019`)**: `verify_backup_readonly` hashes `backup.db` BEFORE and AFTER read-only SQLite inspection so `.writelock` and WAL mutations cannot invalidate `manifest.db_sha256`.
4. **Platform & Scale Constraints**: Windows exclusive `.writelock` is verified; `#[cfg(not(windows))]` POSIX `flock` uses an in-process stub until M1. 5,000 synthetic docs benchmark (`AI` = 0 hits) must be supplemented by 100k+ message DB measurements in M10.
