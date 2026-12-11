# ADR-004: SQLite WAL Persistence, Outbox Event Log & Korean FTS5 Strategy (Proposed)

- **Status**: Proposed (Pending M0 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (SP-05, Round 4 Rework)
- **Candidate Technology**: SQLite (WAL mode) + SQLx (`PersistenceStore` single-host DB-locked writer pool + read pool) + FTS5 (`trigram` + escaped `<3` char `LIKE` fallback)

## Context
Skiff requires local-first ACID persistence with crash resilience, single-authoritative-writer ownership per single-host database with ordered post-commit event dispatch, structural host isolation, host/payload-scoped idempotent command receipts, non-destructive fail-closed online backups that preserve pre-existing valid artifacts across shared blob stores, read-only restore verification, watermark-coherent paginated snapshot resync, bounded delta pagination, and fast Korean/English search.

## Proposed Decision
1. Enforce single-authoritative `PersistenceStore` ownership per database (`<db_path>.writelock` via exclusive OS share mode on Windows; POSIX `flock` still unimplemented in non-Windows stub, guarded in-process only), keeping `write_pool` **private** behind an async `write_mutex` (held through `BEGIN -> COMMIT -> broadcast::send`) with read queries directed to a read-only `read_pool` (`WAL`, `foreign_keys = ON`, `busy_timeout = 5000ms`).
2. Enforce **Single-Host DB Isolation**: bind an immutable `host_identity (singleton=1, host_id)` on first write, add SQLite `BEFORE INSERT` triggers and transaction/read checks across `conversations`, `messages`, `events`, `command_receipts`, and `host_state`, and filter all snapshot/delta/backup operations strictly by `host_id`.
3. Tag `conversations.created_seq` and `messages.created_seq` with `host_seq` so `resync_from_cursor` and follow-up pagination APIs (`fetch_snapshot_conversations_page`, `fetch_snapshot_messages_page`) reconstruct bounded, **host-filtered and watermark-coherent** (`host_id = ? AND created_seq <= snapshot_watermark_seq`) snapshots without leaking mid-pagination writes, before catching up on post-watermark changes via bounded `DeltaEvents` (`LIMIT + 1`).
4. Stage online consistent backups (`VACUUM INTO` + SHA-256-verified blobs) inside an exclusive per-attempt directory (`.backup-staging.<pid>.<uuid>/`), verify pre-existing blobs in shared `blobs_dst_dir` in-place **without overwriting or registering them for cleanup**, publish newly staged blobs and target DB atomically via `hard_link`, clean ONLY attempt-owned staging/newly-published paths on failure, and verify restored DBs via read-only `verify_backup_readonly` (checking `db_sha256` before and after SQLite inspection).
5. Scope `command_receipts` by `(host_id, command_id)` with payload SHA-256 conflict detection, and use **FTS5 `tokenize='trigram'`** for 3+ character Korean/English/code search with wildcard-escaped `LIKE` fallback for `< 3` character queries.

## Consequences & Limitations
- **Pros**: Enforced DB-scoped single-writer ownership verified on Windows; structural foreign-host rejection verified; existing backup blobs preserved under mid-backup failure, concurrent backups, and process abort/retry; `db_sha256` invariant preserved across read-only verification; watermark-coherent multi-conversation/message pagination verified.
- **Constraints**: Non-Windows cross-process DB `flock` remains unimplemented stub until M1; `trigram` increases index footprint; real 100k+ message DBs and backup throughput remain to be benchmarked in M10.
- **Alternatives**: Custom Korean morphological analyzer (MeCab/Lindera) if `trigram` index size or `< 3` char `LIKE` scan latency becomes significant at 100k+ rows.
