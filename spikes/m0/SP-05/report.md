# SP-05 — SQLite Persistence & Event Log Spike Report (Track A Remediation)

- **Spike ID**: SP-05
- **Provenance & Code Commit Policy**: Track A remediation over Candidate `4a2e999231486baea66951f8f100bb0b2e5e7572` (`spike/m0-wave1`); exact source/raw hashes and Candidate Code Commit vs Report Archive Commit separation are recorded in [`../provenance-manifest.json`](../provenance-manifest.json).
- **Environment**: Windows 11 (`10.0.26300.0`, `x86_64`), Rust `1.100.1`, Cargo `1.100.1`, SQLx `0.8.6` (`libsqlite3-sys 0.30.1`)
- **Verdict**: **Validated with Constraints** (Windows `.writelock` and canonicalized `.backup-store.lock` exclusive OS locks verified across processes and junction/dot-dot aliases; non-Windows POSIX `flock` remains in-process stub)

## 1. Objective
Verify SQLite WAL concurrency with DB-scoped single-writer ownership (`<db>.writelock` + private `write_pool` behind `write_mutex`), structural single-host database isolation (`host_identity` singleton + SQLite `BEFORE INSERT` triggers + `host_id`-filtered snapshots), ordered commit-then-dispatch, forced `std::process::abort()` crash recovery, host- and payload-scoped command receipt deduplication, **canonicalized backup-store-level exclusive OS locking (`BackupStoreLock`) serializing publish and failure cleanup (`CDX-021`)**, **verified pre-abort checkpoint proof in `backup_staging_abort` (`CDX-024`)**, read-only pre/post `db_sha256` restore verification (`verify_backup_readonly`), watermark-coherent paginated snapshot recovery across multiple conversations with mid-pagination writes, and Korean/English FTS5 search (`trigram` + `< 3`-char escaped `LIKE` fallback).

## 2. Commands & Fixtures
- Fixture: Isolated crate [`spikes/m0/SP-05/`](.) using temporary directories (`tempfile::tempdir()`), 5,000 synthetic Korean/English developer messages, real content-addressed artifact bytes, shared-destination deterministic publish-failure concurrency + NTFS junction/alias cross-process lock + child crash/retry harnesses, foreign-host rejection checks, and `--crash-probe` / `--backup-lock-probe` subprocesses.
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
| Full Integration Suite (`tests/persistence_tests.rs`) | All 12 integration tests compile cleanly (0 warnings) and pass | Passed (`12 passed; 0 failed` in `7.94s`; 0 compiler warnings) | [`raw/test-output.log`](raw/test-output.log) |
| Forced Crash (`crash_abort_atomicity_and_wal_recovery` + `backup_staging_abort` `CDX-024`) | Aborting mid-tx leaves `integrity_check=ok` & 0 uncommitted rows; `backup_staging_abort` writes `REACHED_BACKUP_STAGING_ABORT_CHECKPOINT` before `abort()` and exits `42` without checkpoint on premature return | Passed (`crash_abort_atomicity_and_wal_recovery` + positive & negative `backup_staging_abort` checkpoint proofs in `failed_backup_preserves_existing_backup_blobs_and_supports_concurrent_and_crash_retry`) | [`raw/crash-recovery.log`](raw/crash-recovery.log), [`raw/test-output.log`](raw/test-output.log) |
| Exclusive Backup Store Lock & Deterministic Concurrency Failure (`CDX-021`) | `BackupStoreLock` (`std::fs::canonicalize` + `share_mode(0)`) serializes publish & failure cleanup across threads/processes and NTFS junction/`..` aliases, releases cleanly on hard child crash, blocks concurrent peer during held lock, and preserves Backup 0 & succeeding Backup 2 | Passed (`deterministic_concurrent_backup_publish_failure_preserves_peers_and_existing_backups`, `cross_process_backup_lock_blocks_path_aliases_and_recovers_after_crash`, `failed_backup_preserves_existing_backup_blobs_and_supports_concurrent_and_crash_retry`) | [`raw/test-output.log`](raw/test-output.log) |
| Single-Host DB Isolation (`CDX-023`) | First write binds immutable `host_identity`; foreign `host_id` rejected across all writes, reads, pagination, and backups | Passed (`single_host_db_rejects_foreign_host_writes_and_snapshots`) | [`raw/test-output.log`](raw/test-output.log) |
| Coherent Paginated Snapshot + Prune Clamp (`CDX-005` / `CLD-012`) | `prune_events_through(1000)` clamps to `30`; paginated conversation/message snapshot recovers all 15 conversations & 30 messages despite mid-pagination writes, then `DeltaEvents` delivers `31..35` | Passed (15 conversations, 30 messages, then `DeltaEvents` `31..35`) | [`raw/test-output.log`](raw/test-output.log) |
| Release Benchmark Backup + Korean FTS5 (5,000 docs, 15 queries × 10 reps + 3 `<3` char queries) | Backup passes `verify_backup_readonly`; `trigram` matches exact `LIKE` `doc_id` sets and `<3` char queries match `LIKE` | Passed (metrics recorded in [`raw/fts5-korean-benchmark.json`](raw/fts5-korean-benchmark.json) & [`raw/backup-manifest.json`](raw/backup-manifest.json)) | [`raw/backup-manifest.json`](raw/backup-manifest.json), [`raw/fts5-korean-benchmark.json`](raw/fts5-korean-benchmark.json) |

## 4. Technical Constraints & Limitations
1. **Serialized Backup Store Publish & Cleanup (`CDX-021`)**: `online_backup_with_blobs` prepares per-attempt staging (`VACUUM INTO` + hashed blobs in `.backup-staging.<pid>.<uuid>/`) lock-free, then acquires `BackupStoreLock` on the canonicalized store directory (`std::fs::canonicalize` resolving `..`, relative segments, and NTFS junctions) **before** creating `PublishCleanupGuard`. Rust LIFO drop order guarantees failure cleanup finishes **before** `.backup-store.lock` is released; OS kernel automatically releases the lock on child crash/kill.
2. **Crash Probe Checkpoint (`CDX-024`)**: `crash_probe_backup_staging_abort` syncs `REACHED_BACKUP_STAGING_ABORT_CHECKPOINT\n` immediately before `std::process::abort()`; if execution ever returns prematurely, `--crash-probe` exits with code `42` instead of masking errors with `abort()`.
3. **Single-Host DB Enforcement (`CDX-023`) & Read-Only Verify (`CLD-019`)**: `host_identity (singleton=1)` + triggers enforce host isolation; `verify_backup_readonly` hashes `backup.db` before and after read-only SQLite inspection.
4. **Platform & Scale Constraints**: Windows `.writelock` and `.backup-store.lock` are verified cross-process; `#[cfg(not(windows))]` POSIX `flock` uses an in-process stub until M1. 5,000 synthetic docs benchmark (`AI` = 0 hits) must be supplemented by 100k+ message DB measurements in M10.
