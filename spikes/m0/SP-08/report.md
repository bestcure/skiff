# SP-08 — OS Isolation & Security Boundary Spike Report

- **Spike ID**: SP-08
- **Branch / Worktree**: `spike/m0-wave2` (`.orchestration/worktrees/wave2`, isolated from Track A)
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1`, `windows-sys 0.59.0`, `icacls`, Docker Engine `29.1.3` (`alpine:3.22` local image)
- **Verdict**: **Validated with Constraints** (`L0`/`L1` canonicalized path/junction containment + Win32 Job Object process-tree kill, `L2` NTFS ACL deny boundary, `L3` Docker `--read-only --network none` isolation, single-use exact approval verification, and unattended `Autonomous` policy gate all empirically verified on Windows; Windows AppContainer token spawning remains to be evaluated if native non-Docker L2 sandboxing is needed)

## 1. Objective
Empirically verify Skiff's L0–L3 defense-in-depth enforcement boundaries against disposable fixtures (`tmp/`): path traversal (`..`), NTFS directory junction escapes, secret path blocking, child+grandchild process tree cleanup (`KillOnCloseJob`), Windows L2 ACL denial (`icacls`), L3 container isolation (`docker`), exact single-use approval anti-replay/tamper/expiry verification, and defaulting unattended `Autonomous` execution to denied when verified enforcement is `< L2`.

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
| Path Traversal, NTFS Junction & Secret Block (`L0`/`L1`) | `resolve_confined_worktree_path` blocks `..`, `secrets/`, `.pem` files, and NTFS `mklink /J` junction pointing outside `worktree_allowed` | Passed (`3/3` unit/integration tests in `1.02s`) | [`raw/isolation-tests.log`](raw/isolation-tests.log) |
| Win32 Job Object Grandchild Kill (`L1`) | Closing `CreateJobObjectW` + `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` immediately kills parent + spawned sleeping grandchild PowerShell PID (`0` orphans) | Passed (`windows_job_object_terminates_parent_and_grandchild_zero_orphans`) | [`raw/isolation-tests.log`](raw/isolation-tests.log) |
| Exact Approval Anti-Replay, Expiry & Tamper Gate | Valid single-use token succeeds once, replay fails (`approval_replay_rejected`), command/revision tamper fails, expired token fails | Passed (`exact_approval_single_use_tamper_expiry_and_unattended_policy_gate`) | [`raw/isolation-tests.log`](raw/isolation-tests.log) |
| Unattended `Autonomous` Policy Gate | `Autonomous` denied when verified level is `L0None` or `L1ProcessTreeAndPathAcl`; allowed at `L2OsSandbox`/`L3ContainerVm` | Passed (`evaluate_unattended_execution`) | [`raw/isolation-tests.log`](raw/isolation-tests.log) |
| Windows NTFS ACL Boundary (`L2`) | Disposable `icacls /deny` blocks `std::fs::read` on protected secret (`PermissionDenied`) | Observed **`enforced`** (`read denied cleanly (PermissionDenied)`) | [`raw/os-isolation-probe.json`](raw/os-isolation-probe.json) |
| Container Isolation (`L3`, Docker `alpine:3.22`) | `--read-only --network none --cap-drop ALL --security-opt no-new-privileges` writes to mounted `/work` while blocking `/etc/pwn` and outbound `wget` | Observed **`enforced`** (`ROOTFS_BLOCKED | NET_BLOCKED`) | [`raw/os-isolation-probe.json`](raw/os-isolation-probe.json) |

## 4. Technical Constraints & Limitations
1. **CLI Vendor Flags Do Not Equal OS Isolation**: Per `SP-03`, Claude `--restricted` is tool-level only, AGY `--sandbox` timed out (`error`), and Codex `-s read-only` blocks disk writes rather than outbound network reads of secret files. Skiff therefore separates `PermissionProfile` (`ReadOnly`/`Balanced`/`Autonomous`/`Custom`) from `EnforcementLevel` (`L0`–`L3`) and blocks unattended `Autonomous` unless wrapped in verified `>= L2` isolation.
2. **Docker / Container Availability**: `L3ContainerVm` requires Docker Desktop (`29.1.3` observed running here); on hosts without Docker, fallback must downgrade `EnforcementLevel` to `L1`/`L2` rather than claiming container isolation.
3. **Privilege / ACL Cleanup Scope**: Explicit `icacls` denies on existing files require careful cleanup/ACL ownership in production; per-user dedicated sandbox SID / AppContainer (`CreateRestrictedToken` / `CreateAppContainerProfile`) should be benchmarked before relying on native Windows `L2` without Docker.
