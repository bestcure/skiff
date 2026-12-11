# M0 Wave 1 Independent Verification Summary (Round 4 Exception — Loop Terminated)

- **Candidate SHA**: `4a2e999231486baea66951f8f100bb0b2e5e7572`
- **Branch**: `spike/m0-wave1`
- **Generated At**: 2026-12-11T12:31:00+09:00
- **Auto-Rework Iteration**: `4 / 3` (User-authorized Round 4 exception — **Auto-Rework Loop Terminated**)
- **Overall Gate Status**: **`REWORK_REQUIRED`** (`Codex`: `REWORK_REQUIRED` with 1 High & 3 Medium; `Claude Code`: **`PASS_WITH_CONSTRAINTS`** with 0 High, 1 Medium, 2 Low + carryover `CLD-015`)

## 1. Execution Status & Integrity

| Stage | Status | Elapsed | Worktree Clean | Bypass Flags | Raw Artifact & SHA-256 |
|---|---|---|---|---|---|
| Codex Independent Review (`invoke-codex-review.ps1`) | `COMPLETED` (`REWORK_REQUIRED`) | `386.3s` (`386320ms`) | `true` | `false` (`-s read-only`) | [`codex/raw-report.md`](codex/raw-report.md) (`c706071d6637dcf4f36cf60256e2a7944ad8c149c95f61fe0bac8f9c6bf3e39b`) |
| Claude Code Independent Verification (`invoke-claude-verify.ps1`) | `COMPLETED` (`PASS_WITH_CONSTRAINTS`) | `718.2s` (`718190ms`) | `true` (`git status` empty) | `false` (`dontAsk + disallowedTools`, `DENIALS=0`) | [`claude/raw-report.md`](claude/raw-report.md) (`e9b14f9cb86de9ad26729f65f56eed6db8ec28b607b63738915c32405d640296`) |

> **Baseline & Provenance Integrity (`4a2e999`)**: Both Codex and Claude Code verified zero changes to `SKIFF_FINAL_DESIGN/`, zero M1 root scaffolding (`apps/`, `crates/`, `packages/`), all four ADRs remaining `Proposed`, clean worktrees, `node spikes/m0/generate-provenance.mjs --verify` (`50 sources, 54 raw files`), and **zero PII/secrets in `HEAD`** (with one environment metadata exposure noted in `CLD-021`).

## 2. Per-Artifact Status Summary (`4a2e999`)

| Artifact | Codex (`4a2e999`) | Claude Code (`4a2e999`) | Notes |
|---|---|---|---|
| **Wave 0** | **Acceptable** | **Passed with Constraints** | Spec preserved; `env-msvc.ps1` toolchain paths are host-specific |
| **SP-01** | **Acceptable** (`ADR-001` **Acceptable**) | **Passed with Constraints** | `8/8` unit tests + external `run-sp01.ps1 -RawDir/-TmpDir` passed cleanly (`CLD-018` resolved); non-Windows stubs explicit |
| **SP-02 (Win / macOS)** | **Blocked / Incomplete** (`ADR-002` **Acceptable**) | **Win: Passed with Constraints / macOS: Blocked** | `CLD-020` SHA resolved; warm `567–683ms` > 500ms hypothesis, native keys unverified, `macOS` `Blocked` ([macos-platform-repro.md](../../../docs/verification/macos-platform-repro.md)) |
| **SP-03** | **Needs Rework** (`ADR-003` **Needs Rework**) | **Passed with Constraints** (`CLD-021` Medium) | `CDX-022`/`CLD-017` & `CDX-020` resolved (`05-file` fresh reprobe passed across all 3 CLIs); remaining `CDX-006`, `CDX-014`, `CLD-021` |
| **SP-05** | **Needs Rework** (`ADR-004` **Needs Rework**) | **Passed with Constraints** | `CDX-023` single-host isolation & `CLD-019` read-only verify & sequential `CDX-021` resolved (`10/10` tests); remaining concurrent-publish race `CDX-021` & crash checkpoint `CDX-024` |

## 3. Prior Findings Resolved vs Remaining Open

### 3.1 Resolved in Round 4
- **`CDX-020`** (`SP-03` undisclosed file read): Fresh Round 4 `05-file` reprobe across Claude, Codex, and AGY with random nonce SHA-256 + parsed tool-read telemetry.
- **`CDX-022` / `CLD-017`** (`SP-03` AGY stream classifier): Nested `init -> step_update -> result` parser verified; `agy.stream=supported` matches matrix, report, and ADR-003.
- **`CDX-023`** (`SP-05` single-host isolation): `host_identity` singleton + SQLite `BEFORE INSERT` triggers + host-filtered snapshot pagination.
- **`CLD-018`** (`SP-01` external output): `run-sp01.ps1 -RawDir/-TmpDir` verified clean by Claude Code.
- **`CLD-019`** (`SP-05` backup hash verification): Read-only pre/post `db_sha256` verification added (`verify_backup_readonly`).
- **`CLD-020`** (`SP-02` report SHA): Verified SHA added to `SP-02/report.md`.
- Sequential `CDX-021` (existing prior backup blob preservation under later failure) resolved; narrower concurrent publish race remains under `CDX-021` below.

### 3.2 Remaining Open Findings (`4a2e999`)

#### High (Blocking — 1 item, Source: Codex)
- **`CDX-021`** (`SP-05/src/lib.rs:983,1149-1171`): While pre-existing blobs are now preserved intact, if Backup A newly publishes shared blob X, Backup B adopts X and completes its DB, and Backup A then fails linking its DB, A's guard still deletes X (`newly_published_blobs`), breaking Backup B. Also needs a deterministic interleaving test beyond `tokio::join!`.

#### Medium (3 Codex + 1 Claude)
- **`CDX-006`** (`codex`, `SP-03/classify-matrix.mjs`): Edge negative cases remain (`codex.mcp` string scan in error payload, `cancel` exit 0 with `killedAtMs`, `classifyAgyStream` unfinished active step *after* an earlier `result`).
- **`CDX-014`** (`codex`, `SP-03/run-probes.mjs:248`, `SP-03/report.md:43`): Claude `09-live-input` `COMMAND:` omits `--verbose --no-session-persistence --tools ""`, and historical Round 0/1 logs lack exact per-run stdin/invocation reconstruction.
- **`CDX-024`** (`codex`, `SP-05/src/main.rs:30`, `tests/persistence_tests.rs:835`): `let _ = store.crash_probe_backup_staging_abort(...)` discards errors before `std::process::abort()`, so an early error before staging could pass without hitting the intended post-staging crash boundary.
- **`CLD-021`** (`claude`, `SP-03/raw/claude/{03-stream,05-file,09-live-input}.log`): Claude `stream-json` `init` lines retain installed MCP server names (`22`), skills (`63`), plugins (`10`), and sanitized memory path (recommended redaction/allowlist before remote push).

#### Low (2 new Claude + 1 carryover)
- **`CLD-022`** (`claude`, `SP-02`): `--sp02-probe` overwrites system clipboard without save/restore or warning in `SP-02/report.md`.
- **`CLD-023`** (`claude`, `SP-01`): `RECOVERED_STALE_LOCK` writes only to detached child's nulled stderr, not launcher JSON output.
- **`CLD-015`** (carryover, Git history): `HEAD` (`4a2e999`) is clean (`0` hits); 3 ancestor commits on `spike/m0-wave1` (`2c0982f`, `abd7f23`, `7b28fdd`) retain Windows profile path in local history. Cleanup plan ready in [`docs/verification/git-history-cleanup-plan.md`](../../../docs/verification/git-history-cleanup-plan.md) (NOT executed).

## 4. Loop Termination & Next Step (Awaiting User Approval)
- Auto-rework loop is **terminated** per Round 4 exit rule.
- All 4 ADRs remain **`Proposed`**; **Wave 2 and M1 have NOT started**; **no Git history rewrite, push, or merge performed**.
- User decision is requested on Gate disposition (accept remaining constraints/defer non-critical items to Wave 2/M1 vs targeted `CDX-021`/`CDX-006`/`CDX-024`/`CLD-021` closure), macOS execution via `macos-platform-repro.md`, and `CLD-015` history cleanup before GitHub Private Repo push.
