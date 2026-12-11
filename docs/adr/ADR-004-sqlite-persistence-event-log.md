# ADR-004: SQLite WAL Persistence, Outbox Event Log & Korean FTS5 Strategy (Proposed)

- **Status**: Proposed (Pending M0 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (SP-05, Round 1 Rework)
- **Candidate Technology**: SQLite (WAL mode) + SQLx (`PersistenceStore` single-writer pool + read pool) + FTS5 (`trigram` + `<3` char `LIKE` fallback)

## Context
Skiff requires local-first ACID persistence with crash resilience, strict single-writer serialization with ordered post-commit event dispatch, idempotent command receipts, online backups, snapshot-based resync even when 100% of old events are pruned, bounded delta pagination, and fast Korean/English search.

## Proposed Decision
1. Encapsulate SQLite access inside a `PersistenceStore` with a **single-connection `write_pool` guarded by an async `write_mutex`** (held through `BEGIN -> COMMIT -> broadcast::send`) and a **read-only multi-connection `read_pool`** (`WAL`, `foreign_keys = ON`, `busy_timeout = 5000ms`).
2. Maintain a durable `host_state (host_id, latest_host_seq, pruned_through_seq)` table updated atomically alongside `events` inserts and `prune_events_through` deletes so snapshot resync remains deterministic even when `events` is completely empty.
3. Execute `resync_from_cursor` inside a single read transaction, returning bounded `DeltaEvents` (`LIMIT + 1` -> `has_more`) when `requested_after_seq >= pruned_through_seq`, or `SnapshotRequired` carrying recoverable state and `snapshot_watermark_seq` otherwise.
4. Perform online consistent backups via `VACUUM INTO` paired with a JSON manifest (`schema_version`, `db_sha256`, `snapshot_watermark_seq`, `pruned_through_seq`, `pinned_artifact_sha256s`, `secrets_excluded: true`) and verified SHA-256 blob copying.
5. Use **FTS5 `tokenize='trigram'`** for 3+ character Korean/English/code search with automatic fallback to `LIKE` for `< 3` character queries.

## Consequences & Limitations
- **Pros**: Enforced write serialization and ordered event dispatch verified under parallel tasks; 100% event-prune snapshot recovery verified; concurrent backup + real blob restore verified; exact `doc_id` set parity for Korean compounds and `< 3` char queries verified on 5,000-doc fixture.
- **Constraints**: `trigram` increases index footprint; real 100k+ message database size and backup throughput remain to be benchmarked in M10.
- **Alternatives**: Custom Korean morphological analyzer (MeCab/Lindera) if `trigram` index size or `< 3` char `LIKE` scan latency becomes significant at 100k+ rows.
