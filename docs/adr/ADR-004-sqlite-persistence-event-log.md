# ADR-004: SQLite WAL Persistence, Outbox Event Log & Korean FTS5 Strategy (Proposed)

- **Status**: Proposed (Pending M0 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (SP-05, Round 3 Rework)
- **Candidate Technology**: SQLite (WAL mode) + SQLx (`PersistenceStore` DB-locked single-writer pool + read pool) + FTS5 (`trigram` + escaped `<3` char `LIKE` fallback)

## Context
Skiff requires local-first ACID persistence with crash resilience, single-authoritative-writer ownership per database with ordered post-commit event dispatch, host/payload-scoped idempotent command receipts, fail-closed online backups with atomic staging cleanup, watermark-coherent paginated snapshot resync even when 100% of old events are pruned, bounded delta pagination, and fast Korean/English search.

## Proposed Decision
1. Enforce single-authoritative `PersistenceStore` ownership per database (`<db_path>.writelock` via exclusive OS share mode on Windows; POSIX `flock` still unimplemented in non-Windows stub, guarded in-process only), keeping `write_pool` **private** behind an async `write_mutex` (held through `BEGIN -> COMMIT -> broadcast::send`) with read queries directed to a read-only `read_pool` (`WAL`, `foreign_keys = ON`, `busy_timeout = 5000ms`).
2. Maintain a durable `host_state (host_id, latest_host_seq, pruned_through_seq)` table updated atomically alongside `events` inserts and `prune_events_through` deletes (clamping `pruned_through_seq <= latest_host_seq`) so snapshot resync remains deterministic even when `events` is completely empty.
3. Tag `conversations.created_seq` and `messages.created_seq` with `host_seq` so `resync_from_cursor` and follow-up pagination APIs (`fetch_snapshot_conversations_page`, `fetch_snapshot_messages_page`) reconstruct bounded, **watermark-coherent** (`created_seq <= snapshot_watermark_seq`) snapshots without leaking mid-pagination writes, before catching up on post-watermark changes via bounded `DeltaEvents` (`LIMIT + 1`).
4. Stage online consistent backups (`VACUUM INTO` + SHA-256-verified pinned blobs) under an RAII cleanup guard (`BackupStagingGuard`), refusing to clobber existing targets and cleaning all staging files on any missing-blob, hash-mismatch, secret-leak, or I/O error before atomic rename.
5. Scope `command_receipts` by `(host_id, command_id)` with payload SHA-256 conflict detection, and use **FTS5 `tokenize='trigram'`** for 3+ character Korean/English/code search with wildcard-escaped `LIKE` fallback for `< 3` character queries.

## Consequences & Limitations
- **Pros**: Enforced DB-scoped single-writer ownership verified on Windows; watermark-coherent multi-conversation/message pagination verified under mid-pagination writes; RAII backup failure cleanup verified; exact `doc_id` set parity verified on 5,000-doc fixture.
- **Constraints**: Non-Windows cross-process DB `flock` remains unimplemented stub until M1; `trigram` increases index footprint; real 100k+ message DBs and backup throughput remain to be benchmarked in M10.
- **Alternatives**: Custom Korean morphological analyzer (MeCab/Lindera) if `trigram` index size or `< 3` char `LIKE` scan latency becomes significant at 100k+ rows.
