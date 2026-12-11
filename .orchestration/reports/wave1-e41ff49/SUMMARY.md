# M0 Wave 1 Independent Verification Summary (Round 2)

- **Candidate SHA**: `e41ff493e5a3a83b723cf4381c7ad517bb22c65e`
- **Branch**: `spike/m0-wave1`
- **Generated At**: 2026-12-11T11:26:00+09:00
- **Overall Gate Status**: **`REWORK_REQUIRED`** / **`PASS_WITH_CONSTRAINTS`** (Codex reported 0 Critical, 1 High [`CDX-005`], 6 Medium; Claude Code completed cleanly with **`PASS_WITH_CONSTRAINTS`**: 0 Critical, 0 High, 1 Medium [`CLD-011`], 5 Low [`CLD-012..016`])

## 1. Execution Status & Integrity

| Stage | Status | Elapsed | Worktree Clean | Bypass Flags | Raw Artifact & SHA-256 |
|---|---|---|---|---|---|
| Codex Independent Review (`invoke-codex-review.ps1`) | `COMPLETED` (`REWORK_REQUIRED`) | `308.6s` (`308609ms`) | `true` | `false` (`-s read-only`) | [`codex/raw-report.md`](codex/raw-report.md) (`5409ff1993fd0a37f402f50e483664e1894005500c241715eb2c4741c30d1927`) |
| Claude Code Independent Verification (`invoke-claude-verify.ps1`) | `COMPLETED` (`PASS_WITH_CONSTRAINTS`) | `1029.2s` (`1029166ms`) | `true` (`git status` clean) | `false` (`dontAsk + disallowedTools`) | [`claude/raw-report.md`](claude/raw-report.md) (`a2e8a5e921278d6e92b105d4bee84edb026879a74fc89ac1e0af5d19a5b5f87b`) |

## 2. Consolidated Findings (Unmodified Verifier Classification)

### 2.1 Blocking Findings (Critical: 0, High: 1 — Source: Codex)
- **`CDX-005`** (**High**, `data-integrity/recovery`, `codex`, `spikes/m0/SP-05/src/lib.rs:497,539,587`, `ADR-004:13`): `SnapshotRequired` caps conversations at 500 with `conversations_has_more` without a conversation continuation API, and `fetch_snapshot_messages_page` starts a fresh read without watermark filtering (allowing post-watermark messages to bleed into snapshot pages or missing conversations > 500).

### 2.2 Non-Blocking Findings (Medium: 7, Low: 5)
- **`CDX-004`** (Medium, `concurrency/architecture`, `codex`, `SP-05/src/lib.rs:107,133`, `ADR-004:11`): `PersistenceStore` serializes clones sharing one store instance, but separate `PersistenceStore::open` calls on the same DB do not share a mutex or acquire an exclusive DB lock yet.
- **`CDX-006`** (Medium, `test-quality/capability integrity`, `codex`, `SP-03/classify-matrix.mjs:152,197`, `lib-probes.mjs:130`): General capability predicates use substring checks instead of strict JSON/schema validation, allowing `{"type":"result","is_error":true,...}` or `{"type":"result",CORRUPTED` (with valid header and exit 0) to classify as `stream=supported` / `usage=supported`.
- **`CDX-010`** (Medium, `security`, `codex`, `SP-01/src/lib.rs:296,313,529,538`): Temp lockfile uses predictable `<lock>.tmp.<pid>` with `CREATE_ALWAYS`, which reuses an existing file without resetting its ACL before writing secret bytes.
- **`CDX-014` & `CLD-014`** (Medium `codex` / Low `claude`, `provenance`): Reports lack source SHA/run provenance; `SP-03/report.md` links nonexistent `wave0-env/raw/00-versions.log` instead of `agy-cli-check.log`, `agy.version` is hardcoded under `generated_from_logs: true`, `os` reflects runner host rather than probed host, some Codex/AGY raw `COMMAND:` headers still have `...`, and `SP-05/report.md` should distinguish `backup-manifest.json` (`pruned_through_seq=0`) from unit test `pruned_through_seq=30`.
- **`CDX-019`** (Medium, `data-integrity/recovery`, `codex`, `SP-05/src/lib.rs:688-711`): `online_backup_with_blobs` uses `?` outside a unified cleanup guard and adds `dst_blob` only after copy/hash check, leaving staging DB or partial blobs on mid-operation I/O failure.
- **`CDX-020`** (Medium, `test-quality`, `codex`, `SP-03/run-probes.mjs:171,366,518`, `classify-matrix.mjs:169,310`): `05-file` prompts mention `SKIFF_SP03_FILE_TOKEN_9481` directly rather than keeping the token undisclosed inside `hello.txt` only.
- **`CLD-011`** (Medium, `lifecycle`, `claude`, `SP-01/src/bin/runtime.rs:89-115`): Detached daemon inherits caller's stdout/stderr pipes, blocking callers that wait for pipe EOF until the daemon shuts down.
- **`CLD-012`** (Low, `SP-05`): `prune_events_through` past `latest_host_seq` leaves `pruned_through_seq > latest_host_seq` instead of clamping to `latest_host_seq`.
- **`CLD-013`** (Low, `SP-05`): Short `< 3`-char `LIKE` fails to escape `%`/`_`, `command_receipts` is not scoped by `host_id`, backup overwrites existing `backup_db_path` without check, and dual `open()` causes `SQLITE_BUSY` failures.
- **`CLD-015`** (Low, `security/PII`, `git history`): `HEAD` is clean (0 PII/secret hits), while ancestor commits (`abd7f23`, `7b28fdd`, `2c0982f`) in local history retain unredacted Windows paths (history rewrite requires explicit user approval before any push).
- **`CLD-016`** (Low, `SP-02`): Startup timing begins at Rust `run()` entry (observed 1 cold outlier of 4072ms wall clock vs 674ms probe metric).

### 2.3 Blocked / Unverified Items
- **SP-02 macOS Shell & Native Accelerators**: **`Blocked`** (no macOS host accessible locally; manual reproduction instructions included in `claude/raw-report.md` §5).
- **SP-01 Non-Windows Runtime Portability**: Unimplemented stubs (`#[cfg(not(windows))]`) documented in `ADR-001`.

## 3. Next Action Required
- Execute **Final Auto-Rework Round 3/3** addressing `CDX-005`, `CDX-004`, `CDX-006`, `CDX-010`, `CDX-014`/`CLD-014`, `CDX-019`, `CDX-020`, `CLD-011`, `CLD-012`, `CLD-013`, pin `CANDIDATE_SHA_R3`, and run final sequential Codex + Claude Code verification.
