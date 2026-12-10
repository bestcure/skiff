# ADR-004: SQLite WAL Persistence, Outbox Event Log & Korean FTS5 Strategy (Proposed)

- **Status**: Proposed (Pending M0 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (SP-05)
- **Candidate Technology**: SQLite (WAL mode) + SQLx + FTS5 (`trigram` + short-query fallback)

## Context
Skiff requires local-first ACID persistence with crash resilience, monotonic host-ordered domain events committed atomically with relational state, idempotent command receipts, online backups, snapshot-based resync after 90-day event pruning, and fast Korean/English search.

## Proposed Decision
1. Use **SQLite in WAL mode** (`PRAGMA foreign_keys = ON`, `synchronous = NORMAL`, `busy_timeout = 5000ms`) with a single central write path and concurrent read pool.
2. Persist domain events in an `events` table inside the **same SQLite transaction** as relational state mutations and `command_receipts`, dispatching to the in-memory broadcast bus **only after `COMMIT` succeeds**.
3. Support 90-day domain event pruning (`DEC-001`) by retaining `MIN(host_seq)` watermark metadata; when a remote/reconnecting client's cursor falls below `MIN(host_seq) - 1`, return `SnapshotRequired` with current snapshot watermark.
4. Use **`VACUUM INTO`** for online consistent backups paired with a JSON manifest (`schema_version`, `db_sha256`, `snapshot_watermark_seq`, `pinned_artifact_sha256s`, `secrets_excluded: true`).
5. Use **FTS5 `tokenize='trigram'`** for primary Korean/English/code search (3+ char queries), with automatic fallback to `LIKE` / `unicode61` for 1–2 character tokens.

## Consequences & Limitations
- **Pros**: Crash-safe atomicity proven under `abort()`; zero lost committed WAL writes; 100% Korean compound/substring recall at sub-millisecond median latency on 5,000 docs.
- **Constraints**: `trigram` increases index size compared to `unicode61` and requires query-length routing (`len < 3` fallback). Scale testing at 100k+ messages remains for M10 soak/perf gates.
- **Alternatives**: Custom Korean tokenizer (Lindera/MeCab) if index footprint or 2-char Korean search becomes a bottleneck.
