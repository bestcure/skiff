**Verdict: `REWORK_REQUIRED`**

**5 Blocking findings; 4 Non-Blocking findings**, additional to the preserved residual blockers.

This was a read-only source/diff review. No builds, tests, launchers, or benchmarks were executed; no files or background daemons were modified. Findings below are based on inspected control flow, not reproduced macOS execution.

**Checked SHAs & Diff Inspection Summary**

All four detached HEADs matched the requested SHAs. `git show HEAD` and the affected source/tests were inspected; tracked files matched HEAD.

Paths below are relative to each worktree.

| Worktree | Exact SHA | Files reviewed |
|---|---|---|
| `w1` | `669259a4e75c5d9641c7238d7710861bbf0691f0` | SP-01 `Cargo.toml`, `Cargo.lock`, `src/lib.rs`, `tests/identity_tests.rs`; SP-02 `pnpm-workspace.yaml`; SP-05 `Cargo.toml`, `Cargo.lock`, `src/lib.rs`, `tests/persistence_tests.rs` |
| `w2` | `5b43a41688ce86723fdda97ddcb6519ca38595af` | SP-04 `pty-host/{Cargo.toml,Cargo.lock,src/lib.rs,tests/conpty_tests.rs}`; SP-09 `pnpm-workspace.yaml`; SP-08 policy implementation/report |
| `w3` | `9ed5f6def2a2198142cdbbaea1879c36ad61155e` | SP-12 `Cargo.toml`, `Cargo.lock`, `src/main.rs`; SP-13 `src/lib.rs`, `tests/recovery_tests.rs`, `report.md` |
| `w4` | `acc8440bfcb1d7d1f5a063025440be1ba1d9f767` | SP-14 `kit/run-macbook-wave4.sh`, `kit/test-kit-sanitizer.sh`, `kit/MACBOOK_RUNBOOK.md`, `kit/sanitize_log.py`; `Cargo.toml` and relevant `src/lib.rs` event-publication paths |

Compared against `SKIFF_FINAL_DESIGN/docs/{02-architecture,03-delivery,04-acceptance,05-open-decisions}.md`, repository decision/verification documents, ADR statuses, and the retained finding register.

**Findings Table**

`w1`–`w4` below mean `.orchestration/worktrees/review-macos-closure/w1`–`w4`.

| ID | Severity | Category | File/Line | Concrete impact and fix |
|---|---|---|---|---|
| **CDX-MAC-001** | **Blocking** | Security / Data Loss | `w1/spikes/m0/SP-05/src/lib.rs:238–249,445–449` | **Database leaf aliases bypass single-writer ownership.** For `alias.db → real.db`, only the parent is canonicalized, producing distinct `alias.db.writelock` and `real.db.writelock` locks while SQLite opens the same database. The new test covers directory symlinks only. Reject leaf symlinks or resolve existing DB identity consistently before deriving the lock and opening SQLite; retain canonical-parent handling for nonexistent DBs. Add a leaf-alias contention test. |
| **CDX-MAC-002** | **Blocking** | Core Capability Failure | `w2/spikes/m0/SP-04/pty-host/src/lib.rs:348–351,431–465` | **Dropping the manager does not guarantee process-group cleanup.** The reader thread retains a strong `Arc<PaneState>` while blocked reading an idle shell. Dropping `PtyHostManager` therefore leaves the process-group guard alive, so its `Drop` never runs until the reader finishes. Explicitly terminate owned panes during manager teardown or separate containment ownership from reader state. Test dropping a manager with a live shell and descendant. This ownership issue also affects the existing Windows Job Object path. |
| **CDX-MAC-003** | **Blocking** | Security / Data Loss | `w2/spikes/m0/SP-04/pty-host/src/lib.rs:258–271` | **`from_child_pid` fails open on `ESRCH`.** It returns an armed guard for an unverified `pgid = pid`; excluding the caller’s group does not establish ownership. Later cleanup can signal a reused/unrelated group. Return an error when identity cannot be established, or capture verified containment identity during spawn. Add an ordinary nonexistent-PID test, beyond `0`/`u32::MAX`. |
| **CDX-MAC-004** | **Blocking** | Invalid Technical Evidence | `w3/spikes/m0/SP-12/src/main.rs:595–607` | **Child-memory sampling errors still become apparent zero/partial totals.** `if let Ok(sample)` silently discards failures while `children_alive` is incremented. Four alive children can therefore accompany zero measured child memory. Propagate sampling failure, or serialize an explicitly incomplete result with per-child errors and no valid aggregate. Applies to both OS samplers. |
| **CDX-MAC-005** | **Blocking** | Security / Data Loss | `w4/spikes/m0/SP-14/kit/run-macbook-wave4.sh:544–604` | **`--dry-run` can perform live writes.** The live-probe section checks `MODE` but never `DRY_RUN`. With credentials set, `--dry-run --all` or `--dry-run --live-probe-only` consumes a pairing code and posts a command. Guard the entire live operation and test that dry-run makes zero network requests. |
| **CDX-MAC-006** | Non-Blocking | Product Hardening | `w4/spikes/m0/SP-14/kit/run-macbook-wave4.sh:362–374,440–441` | **`--failed-only` omits environment failures recorded as `SKIPPED`.** Missing-worktree steps increment `STEP_FAILS` but are excluded by the rerun parser, which can subsequently report “0 failed steps.” Select unsuccessful rows by status/failure kind, including `SKIPPED failure_kind=ENV_FAIL`, and test that case. |
| **CDX-MAC-007** | Non-Blocking | Invalid Technical Evidence | `w4/spikes/m0/SP-14/kit/run-macbook-wave4.sh:201–215,391–401,493–494` | **Recorded revisions are not bound to the executed checkout.** SHAs are captured first, but branches are resolved again for worktree creation; local branches also take precedence over fetched remote branches. SP-12 can fall back to the current repository while reporting Wave 3’s SHA. Create worktrees from the captured immutable SHA, verify their HEADs, and record any fallback’s actual revision. |
| **CDX-MAC-008** | Non-Blocking | Invalid Technical Evidence | `w4/spikes/m0/SP-14/kit/run-macbook-wave4.sh:91–94,124,246,406` | **Explicit `OUT_DIR` permits overwriting evidence.** Reusing the documented override truncates prerequisite/summary/matrix files and selected logs. Default timestamped directories avoid ordinary reuse, but the override has no protection. Reject an existing populated directory or always create a unique child directory. |
| **CDX-MAC-009** | Non-Blocking | Product Hardening | `w1/spikes/m0/SP-05/src/lib.rs:82–88,278–284`; `w3/spikes/m0/SP-13/src/lib.rs:277–282` | **`0o600` is only applied at creation.** Existing permissive lock files retain their modes; leaf lock symlinks are also followed. Open without following symlinks, validate the opened file, and enforce/verify permissions through its descriptor before use. Test preexisting `0644` files and symlink leaves. |

**Coverage of the eight required dimensions**

1. **Platform contract:** SP-01/SP-13 contain macOS `PROC_PIDTBSDINFO`, start-time comparison and `SZOMB` checks. Kernel nonblocking `flock`, in-process registries and retained file ownership are present. Canonical-parent resolution handles nonexistent files and directory aliases such as `/var` versus `/private/var`. Leaf-alias and existing-permission gaps remain above. SP-13’s contention test now polls for five conflict exits and one surviving winner.

2. **Dependency policy:** Both workspace files contain exactly the project-local `packages: ['.']` and `allowBuilds: { esbuild: true }` policy. No global build-script allowance or pnpm lockfile change appears in these commits. The project-local configuration approach agrees with [pnpm’s configuration model](https://pnpm.io/settings). pnpm 11 installation was not executed.

3. **PTY lifecycle:** Unix and Windows branches are separated. Unix cleanup implements `SIGTERM`, a 150 ms polling window and `SIGKILL` against `-pgid`. POSIX tests cover multipane spawn/I/O, ANSI/Korean UTF-8, resize with `stty size`, lease revocation, explicit cancellation, grandchild cleanup and bounded scrollback. Guard acquisition and owner teardown remain blocking.

4. **Performance:** The macOS sampler uses `mach_timebase_info` and `proc_pid_rusage(RUSAGE_INFO_V4)` with the requested fields, consistent with [Apple’s structure definition](https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/bsd/sys/resource.h). OS-specific metric names and `Option` fields preserve semantic separation. Unix uses `/bin/sh`; **50 MB / 200 MB / 1.5 s / 500 ms** targets remain unchanged. Aggregate error handling defeats complete fail-closed measurement.

5. **Kit:** All requested flags, shared `CARGO_TARGET_DIR`, default `run-*` directories, SHA recording, test-count parsing, failure classifications, sanitizer tests and runbook are present. The defects above prevent accepting their full operational guarantees.

6. **Windows regression:** Windows identity/locking branches and `PaneJobObject`/ConPTY test gates remain. SP-02/SP-09 changes are configuration-only; SP-14’s candidate changes only kit files. No Windows runtime regression pass is claimed. The shared PTY ownership and benchmark aggregation findings also apply to Windows.

7. **Security boundaries:** ADRs remain **Proposed**. Targeted tracked-content inspection found placeholders and synthetic network fixtures, with no confirmed real Tailscale IP/certificate/pairing secret or OS username in the examined payloads; this was not a complete history-level secret audit.

8. **Hardware boundary:** All macOS conclusions are static/API inspection only. **Apple Silicon macOS runtime execution: `Blocked / Pending Physical MacBook`.**

**Residual Boundary Confirmation**

- **SP-08:** remains **`REWORK_REQUIRED`**; real-agent **L2/L3 `Not Verified`**; unattended **Autonomous/Custom `Denied`** without verified isolation.
- **CLD-W3R6-001:** remains **OPEN**. SP-13’s absent-target restore branch still checks orphan `-wal` but omits `-journal`.
- **CDX-W4R5-001:** remains **OPEN**. SP-14 still publishes live events after releasing the DB mutex.
- **SP-13 restore remains excluded from SP-14 integration.** The kit explicitly labels SP-13 as an independent POSIX compile/test probe.
- **Physical MacBook validation remains pending** and cannot be replaced by Windows results or this review.