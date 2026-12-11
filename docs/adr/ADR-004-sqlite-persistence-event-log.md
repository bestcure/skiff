# ADR-004: SQLite WAL Persistence, Outbox Event Log & Korean FTS5 Strategy (Proposed)

- **Status**: Proposed (Pending M0 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (SP-05, Round 2 Rework)
- **Candidate Technology**: SQLite (WAL mode) + SQLx (`PersistenceStore` encapsulated single-writer pool + read pool) + FTS5 (`trigram` + `<3` char `LIKE` fallback)

## Context
Skiff requires local-first ACID persistence with crash resilience, enforced single-writer serialization with ordered post-commit event dispatch, idempotent command receipts, fail-closed online backups with pinned artifact verification, bounded snapshot-based resync even when 100% of old events are pruned, bounded delta pagination, and fast Korean/English search.

## Proposed Decision
1. Encapsulate SQLite access inside a single authoritative `PersistenceStore` per database (enforced across processes via `SP-01` `ExclusiveRuntimeLock`), keeping `write_pool` **private** behind an async `write_mutex` (held through `BEGIN -> COMMIT -> broadcast::send`) with read queries directed to a read-only `read_pool` (`WAL`, `foreign_keys = ON`, `busy_timeout = 5000ms`).
2. Maintain a durable `host_state (host_id, latest_host_seq, pruned_through_seq)` table updated atomically alongside `events` inserts and `prune_events_through` deletes so snapshot resync remains deterministic even when `events` is completely empty.
3. Execute `resync_from_cursor` inside a single read transaction, returning bounded `DeltaEvents` (`LIMIT + 1` -> `has_more`) when `requested_after_seq >= pruned_through_seq`, or bounded `SnapshotRequired` (`page_limit` with `conversations_has_more`, `messages_has_more`, and `snapshot_watermark_seq`) paired with `fetch_snapshot_messages_page` keyset pagination otherwise.
4. Perform online consistent backups via `VACUUM INTO` paired with a JSON manifest (`schema_version`, `db_sha256`, `snapshot_watermark_seq`, `pruned_through_seq`, `pinned_artifact_sha256s`, `secrets_excluded`) and **mandatory fail-closed SHA-256 verification** of every pinned artifact blob before/after copy (aborting and cleaning partial backup artifacts if any pinned blob is missing, unconfigured, hash-mismatched, or destination contains secret files).
5. Use **FTS5 `tokenize='trigram'`** for 3+ character Korean/English/code search with automatic fallback to `LIKE` for `< 3` character queries.

## Consequences & Limitations
- **Pros**: Enforced write serialization (no public writable pool bypass) and ordered event dispatch verified under parallel tasks; 100% event-prune bounded snapshot recovery verified; missing/corrupted blob backup failure verified; exact `doc_id` set parity for Korean compounds and `< 3` char queries verified on 5,000-doc fixture.
- **Constraints**: `trigram` increases index footprint; short `< 3`-char queries scan via `LIKE`; real 100k+ message database size and backup throughput remain to be benchmarked in M10.
- **Alternatives**: Custom Korean morphological analyzer (MeCab/Lindera) if `trigram` index size or `< 3` char `LIKE` scan latency becomes significant at 100k+ rows.
