# SP-08 Security Probe — `CDX-W2-030` & `CLD-W2-028` Technical Feasibility

- **Spike ID**: `SP-08-security-probe` (Follow-up probe per [`DEC-003`](../../../docs/decisions/DEC-003-wave2-conditional-closure.md))
- **Formal Wave 2 `SP-08` Status**: **`REWORK_REQUIRED` Retained** (Full Security Broker implementation remains in `M1`; real-agent `L2`/`L3` OS isolation remains **`Not Verified`** and unattended `Autonomous` / `Custom` remain **Denied**)
- **Environment**: Windows 11 (`x86_64`), Rust `1.100.1`, `windows-sys 0.59.0`, `ntdll!NtCreateFile`
- **Verdict**: **Feasible (`3/3` Probe Tests Passed, Zero Warnings, Zero Escapes)**

---

## 1. Objective & Deterministic Findings

1. **Deterministic Reproduction of `CDX-W2-030`**: Confirmed that holding a parent directory handle with `FILE_SHARE_WRITE` and then opening `post_parent.join(leaf)` by pathname allows a concurrent `FSCTL_SET_REPARSE_POINT` (`IO_REPARSE_TAG_MOUNT_POINT`) mutation on the empty parent directory to create a file outside the worktree (`outside\leaked_by_cdx030.txt`) before post-open handle validation runs.
2. **Comparison of Host Confinement Mechanisms**:

| Mechanism Tested | Safety Result | Practical Compatibility Result | Verdict |
|---|---|---|---|
| Wave 2 R3 Pathname Open + `FILE_SHARE_WRITE` (Baseline Repro) | **Unsafe under `FSCTL_SET_REPARSE_POINT`**: Created outside file `outside\leaked_by_cdx030.txt` before post-check aborted (`CDX-W2-030` reproduced deterministically) | High | **Rejected** |
| **Approach A: `NtCreateFile(RootDirectory = parent_handle)` + `FILE_OPEN_REPARSE_POINT_NT`** | **Kernel-Safe (`0` outside files created)**: Even when `FSCTL_SET_REPARSE_POINT` ran under `FILE_SHARE_WRITE` without pre-`NtCreateFile` recheck, kernel returned **`NTSTATUS=0xc0000280`** and refused outside traversal/creation | High (`CreateFile`-equivalent relative handle open; clean `GetFileInformationByHandle` / `GetFinalPathNameByHandleW` with `FILE_READ_ATTRIBUTES` `0x80`) | **Selected Primary** (`M1` Broker) |
| **Approach B: Parent Handle Without `FILE_SHARE_WRITE` (`share_mode(FILE_SHARE_READ)`)** | **Upfront Prevention (`ERROR_SHARING_VIOLATION` / Win32 `32`)**: Blocks `FSCTL_SET_REPARSE_POINT` write-handle acquisition completely while parent is pinned | **Compatible with tested scenarios**: Concurrent read-only directory watchers (`share_mode(1\|2\|4)`) AND concurrent sibling regular-file writes (`sibling.txt`) inside the same directory both succeeded | **Recommended Defense-in-Depth Pairing** |
| **Approach C: NTFS ADS Block (`CLD-W2-028`) + Link/Reparse Checks** | Rejects `:` in any relative path/leaf (`.env:x`, `.env::$DATA`, `allowed.txt:hidden` -> `ntfs_ads_blocked`), rejects hardlinks (`nNumberOfLinks > 1`) before truncation, rejects dangling symlinks | Transparent for valid filenames inside worktree; host drive prefix not in relative component | **Required** (`M1` Broker) |

---

## 2. Commands & Evidence

```powershell
. .\scripts\env-msvc.ps1
cargo test --manifest-path .\spikes\m0\SP-08-security-probe\Cargo.toml -- --nocapture
```

- Raw log: [`raw/sp08-security-probe.log`](raw/sp08-security-probe.log) (`3 passed; 0 failed` in `0.07s`, zero compiler warnings).
- Security boundary invariant preserved: Host-broker file confinement protects host-mediated file I/O ONLY; external agent CLIs executing direct OS syscalls still require verified `L2`/`L3` isolation boundaries (`SP-08` `Not Verified` until CLI wrappers are empirically validated).
