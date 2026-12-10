# SP-05 — SQLite Persistence & Event Log Spike Report

- **Spike ID**: SP-05
- **Branch**: `spike/m0-wave1` (base `d23f7e8`)
- **Environment**: Windows 11 (`10.0.26300.0`, `x86_64`), Rust `1.100.1`, SQLx `0.8.6` (`libsqlite3-sys 0.30.1`)
- **Verdict**: **Validated with Constraints**

## 1. Objective
Verify SQLite WAL concurrency, atomic relational state + persistent domain event log (commit-then-dispatch), forced process-abort crash recovery, command receipt deduplication, online consistent backup/restore, snapshot resync after 90-day event pruning, and Korean/English FTS5 search behavior.

## 2. Commands & Fixtures
- Fixture: Isolated crate [`spikes/m0/SP-05/`](.) using temporary directories (`tempfile::tempdir()`), 5,000 synthetic Korean/English developer messages, and a child crash-probe mode (`--crash-probe`).
- Commands:
  ```powershell
  . <REPO_ROOT>\scripts\env-msvc.ps1
  cargo test --manifest-path <REPO_ROOT>\spikes\m0\SP-05\Cargo.toml
  cargo test --manifest-path <REPO_ROOT>\spikes\m0\SP-05\Cargo.toml crash_abort_atomicity_and_wal_recovery -- --nocapture
  cargo run --release --manifest-path <REPO_ROOT>\spikes\m0\SP-05\Cargo.toml -- --run-benchmarks <REPO_ROOT>\spikes\m0\SP-05\raw
  ```

## 3. Expected vs Observed

| Test / Benchmark | Expected | Observed | Evidence |
|---|---|---|---|
| WAL + FK + Concurrent Readers | `journal_mode=wal`, `foreign_keys=1`, 50 concurrent writes + 4 reader tasks without `SQLITE_BUSY` | Passed (`wal`, `fk=1`, 50/50 rows committed) | [`raw/test-output.log`](raw/test-output.log) |
| Atomic State + Event Log (Commit-then-Dispatch) | Rolled-back tx stores 0 rows & dispatches 0 events; committed tx dispatches matching `host_seq` | Passed | [`raw/test-output.log`](raw/test-output.log) |
| Forced Crash (`std::process::abort`) | Aborting mid-tx leaves `integrity_check=ok` & 0 uncommitted rows; aborting post-commit before checkpoint preserves WAL rows | Passed (`5 passed; 0 failed` in `9.41s`; crash test `6.48s`) | [`raw/crash-recovery.log`](raw/crash-recovery.log) |
| Command Receipt Dedup | Replaying same `command_id` returns original `message_id`/`host_seq` with `deduplicated=true` and 1 stored message | Passed | [`raw/test-output.log`](raw/test-output.log) |
| Online Backup + Snapshot Resync | `VACUUM INTO` produces clean backup manifest (`secrets_excluded: true`, `db_sha256`, pinned artifacts); pruning events `host_seq <= 5` triggers `SnapshotRequired (reason=cursor_pruned)` for stale cursor `2` | Passed (`integrity_check=ok`, `earliest_available_seq=6`, `snapshot_watermark_seq=10`) | [`raw/backup-manifest.json`](raw/backup-manifest.json) |
| Korean/English FTS5 Benchmark (5,000 docs, 15 queries) | Measure recall vs `LIKE` ground truth and p50/p95/p99 query latency | **Critical Finding**: `unicode61` scored **0 hits** on compound Korean nouns (`배포파이프라인`, `파이프라인`, `핸들링`) because Korean lacks whitespace inside compounds/particles. `trigram` matched **100% of `LIKE` ground truth** across all 15 queries (`p50=0.20ms`, `p95=0.57ms`, `p99=2.88ms` vs `LIKE` `p50=1.20ms`, `p95=1.52ms`) | [`raw/fts5-korean-benchmark.json`](raw/fts5-korean-benchmark.json) |

## 4. Technical Constraints & Limitations
1. **FTS5 `unicode61` Insufficient for Korean**: `unicode61` fails on compound Korean nouns and attached particles (`0/625` hits on `배포파이프라인` when stored with postposition or suffix).
2. **FTS5 `trigram` 3-Character Minimum**: SQLite FTS5 `trigram` cannot index 1–2 character queries (`길`, `AI`, `DB`). Queries shorter than 3 characters must automatically fall back to `LIKE '%q%'` (or `unicode61` for ASCII tokens).
3. **Backup & Secrets Boundary**: `VACUUM INTO` keeps backups online without blocking WAL readers, and `backup-manifest.json` explicitly tracks pinned artifact SHA256s while excluding secrets and external Git repositories.

## 5. Alternatives Considered
- **FTS5 `unicode61` alone**: Rejected for Korean UX (unacceptable false negatives).
- **External Korean morphological analyzer (e.g., MeCab/Lindera)**: Adds large dictionary/binary overhead (~30–50MB). Recommended as optional P1 enhancement only if `trigram + short-query LIKE fallback` proves insufficient.
