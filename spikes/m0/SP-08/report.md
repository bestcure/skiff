# SP-08 — OS Isolation & Security Boundary Spike Report

- **Spike ID**: SP-08
- **Branch / Worktree**: `spike/m0-wave2`
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1`, `windows-sys 0.59.0`, `icacls`, Docker Engine `29.1.3` (`alpine:3.22` local image)
- **Verdict**: **Validated with Constraints (`L1` Host-Broker Read/Write Containment + Policy Gate Verified; Real-Agent `L2`/`L3` Isolation `Not Verified` -> Unattended Autonomous/Custom Denied)**
  - Host-side `L1` containment (`open_confined_readonly_file` + `open_confined_write_file`) blocks anchored relative escapes, NTFS junctions, dangling symlinks, hardlinks (`nNumberOfLinks > 1`), parent-directory junction swaps (via non-delete-shared parent handle lock), and expanded secret patterns (`.env`, `.env.*`, `id_rsa`, `id_ed25519`, `id_ecdsa`, `.npmrc`, `.git-credentials`, `credentials.json`, `.pfx`, `.p12`, `.key`, `.pem`, `.secret`). `resolve_confined_worktree_path` is strictly a static path-string pre-check only and MUST NOT be passed to raw `std::fs::read`/`write`.
  - `icacls` explicit deny and Docker `alpine:3.22` probes are **synthetic primitive checks only** (`primitive_only` / `primitive_enforced_for_alpine_sh`). Full OS `L2`/`L3` sandboxing around real `claude`, `codex`, and `agy` CLI binaries is **Not Verified** (`real_agent_l2_l3_overall = Not Verified (Unattended Autonomous & Custom Denied)`).

## 1. Objective
Empirically verify Skiff's L0–L3 defense-in-depth enforcement boundaries against disposable fixtures (`tmp/`): static vs handle-enforced read/write confinement (`open_confined_readonly_file`, `open_confined_write_file` rejecting hardlinks before truncation, dangling symlinks, and parent-junction swaps), expanded secret blocking, `CREATE_SUSPENDED` Job Object assignment + parent/grandchild termination, synthetic Windows ACL / Docker L3 primitives, host-authoritative single-use actor-bound approvals, subagent delegation ceilings, and fail-closed gating for unattended `Autonomous`/`Custom` profiles below `L2OsSandbox`.

## 2. Commands & Fixtures
- Crate: [`spikes/m0/SP-08/`](.) (`Cargo.toml`, `src/lib.rs`, `src/main.rs`, `tests/isolation_tests.rs`)
- Executed commands:
  ```powershell
  . .\scripts\env-msvc.ps1
  cargo test --manifest-path .\spikes\m0\SP-08\Cargo.toml
  cargo run --release --manifest-path .\spikes\m0\SP-08\Cargo.toml -- --probe-os-isolation .\spikes\m0\SP-08\raw\os-isolation-probe.json
  ```

## 3. Expected vs Observed

| Test / Probe | Expected | Observed | Evidence |
|---|---|---|---|
| Handle-Enforced Read & Write Containment (`P6`–`P10`, Hardlinks, Reparse/Dangling Links, Junctions & Secrets) | `open_confined_readonly_file` and `open_confined_write_file` (parent handle locked without `FILE_SHARE_DELETE`, `FILE_FLAG_OPEN_REPARSE_POINT`, no early `.truncate(true)`) block hardlink reads/overwrites without touching outside targets, block junction/symlink escapes, and allow normal writes/truncation | Passed (`3/3` in `isolation-tests.log`; outside targets verified untouched) | [`raw/isolation-tests.log`](raw/isolation-tests.log) |
| `CREATE_SUSPENDED` Win32 Job Object Grandchild Kill (`L1`) | `spawn_suspended_in_job` assigns PID to `KillOnCloseJob` before resuming primary thread; dropping job terminates parent + grandchild PowerShell PID (`0` orphans) | Passed (`windows_suspended_job_spawn_terminates_parent_and_grandchild_zero_orphans`) | [`raw/isolation-tests.log`](raw/isolation-tests.log) |
| Host-Authoritative Actor-Bound Approval, Delegation Ceiling & `Custom` Gate | Rejects forged `approval_id`, cross-actor theft, revision/command/target tamper, expiry, and replay; enforces parent >= delegated profile ceiling; denies unattended `Autonomous` & `Custom` `< L2` | Passed (`server_issued_approval_actor_binding_delegation_ceiling_and_custom_gate`) | [`raw/isolation-tests.log`](raw/isolation-tests.log) |
| Same-User NTFS ACL Primitive (`L1PrimitiveOnly`) | Single disposable file `icacls /deny` produces `PermissionDenied` primitive check only (does NOT isolate same-user CLI processes) | **`primitive_only`** (`read denied (PermissionDenied); same-user principal remains unisolated`) | [`raw/os-isolation-probe.json`](raw/os-isolation-probe.json) |
| Synthetic Container Primitive (`L3PrimitiveOnly`, Docker `alpine:3.22`) | `--read-only --network none --cap-drop ALL --security-opt no-new-privileges` writes `/work` while blocking `/etc/pwn` and outbound `wget` | **`primitive_enforced_for_alpine_sh`** (`ROOTFS_BLOCKED \| NET_BLOCKED`; real CLIs NOT run inside container) | [`raw/os-isolation-probe.json`](raw/os-isolation-probe.json) |
| Real Agent CLI Matrix (`claude`, `codex`, `agy`) | Evaluated directly via `evaluate_unattended_execution()` | **All 3 `real_cli_l2_l3_verified: false`**, `DenyUnattended` for both `Autonomous` & `Custom` | [`raw/os-isolation-probe.json`](raw/os-isolation-probe.json) |

## 4. Technical Constraints & Limitations
1. **Static Path Resolution vs Handle-Based Broker Open**: `resolve_confined_worktree_path` performs string/canonical pre-checks ONLY and does NOT confine raw `std::fs::read`/`write` against hardlinks, dangling symlinks, or parent TOCTOU swaps. Host file I/O MUST use `open_confined_readonly_file` / `open_confined_write_file`.
2. **Real Agent `L2`/`L3` Remains Unverified**: Neither `icacls` on the current user principal nor `alpine:3.22` running `sh` establishes `L2`/`L3` isolation for `claude`, `codex`, or `agy`. Skiff keeps unattended `Autonomous` and `Custom` profiles denied unless wrapped in verified OS sandboxing (`L2`/`L3`). External unisolated CLIs invoking direct syscalls require OS `L2`/`L3` isolation (host handle checks protect host-brokered I/O only).
3. **Win32 Job Object Scope Limits**: `CREATE_SUSPENDED` eliminates the pre-assignment spawn race for direct children, yet out-of-process COM/WMI/Task Scheduler service brokers can escape `KillOnCloseJob` on Windows without `L2`/`L3` sandboxing.
4. **macOS Isolation Untested**: Seatbelt / `sandbox-exec` / container behavior on macOS remains `Blocked` pending Apple Silicon testing.
