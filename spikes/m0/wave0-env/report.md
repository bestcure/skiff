# Wave 0 — Environment & Baseline Verification Report

- **Date**: 2026-12-10
- **Branch / Base Commit**: `spike/m0-wave1` (based on `main` / `develop` @ `d23f7e8`)
- **Host OS**: Windows 11 (`Microsoft Windows NT 10.0.26300.0`, `x86_64`)

## 1. Repository & Governance Setup
- Initialized Git repository with `main`, `develop`, and `spike/m0-wave1`.
- Preserved `SKIFF_FINAL_DESIGN/` unmodified as Single Source of Truth.
- Recorded approved retention, permission profile, baseline, and mockup conflict resolutions in [`docs/decisions/DEC-001-m0-baseline.md`](../../../docs/decisions/DEC-001-m0-baseline.md).

## 2. Environment Matrix

| Component | Observed Version / Path | Status | Notes / Constraints |
|---|---|---|---|
| Git | `2.52.0.windows.1` | Ready | `core.autocrlf=true` configured globally |
| Node.js / pnpm | `v24.13.0` / `pnpm 10.33.0` | Ready | `pnpm install` must run outside sandbox on Windows |
| Rust / Cargo | `1.100.1` (`stable-x86_64-pc-windows-msvc`) | Ready | Requires MSVC environment vars inside sandbox |
| MSVC Build Tools & Win10 SDK | MSVC `14.44.35207`, SDK `10.0.26100.0` | Ready with helper | `vswhere.exe` returns `[]` inside sandbox; [`scripts/env-msvc.ps1`](../../../scripts/env-msvc.ps1) resolves `link.exe`/`cl.exe`/`LIB`/`INCLUDE` inside sandbox |
| Edge WebView2 Runtime | `158.0.4370.61` | Ready | Runtime installed; Tauri v2 compatibility verified in SP-02 |
| Claude Code CLI | `2.1.341 (Claude Code)` | Ready | Probed in SP-03 |
| Codex CLI | `codex-cli 0.175.0` | Ready | Probed in SP-03 |
| AGY CLI | `1.5.27` (`AppData\Local\agy\bin\agy.exe`) | Ready outside sandbox | `Get-Command agy` fails inside sandbox due to unreadable PATH entries and sandbox ACLs; executable works outside sandbox |
| Tailscale | `1.104.7` (`BackendState: Running`) | Ready outside sandbox | Named pipe `tailscaled` denied inside sandbox; Tailnet active with macOS & iOS peers online |
| Orca CLI | `1.4.304` | Ready | Available for later benchmark comparison |
| macOS / iOS / Android hosts | Not directly controllable by local agent | Blocked for local automation | Tailscale peers exist (macOS, iOS); device tests require user/external execution or documented reproduction steps |

## 3. Raw Evidence
- MSVC + `rustc` verification: [`raw/msvc-rustc-check.log`](raw/msvc-rustc-check.log)
- AGY CLI investigation (sanitized): [`raw/agy-cli-check.log`](raw/agy-cli-check.log)
- Tailscale status (sanitized): [`raw/tailscale-check.log`](raw/tailscale-check.log)
- MSVC helper script: [`scripts/env-msvc.ps1`](../../../scripts/env-msvc.ps1)

## 4. Verdict
- **Wave 0 Verdict**: **Validated with Constraints** (MSVC works inside sandbox via `scripts/env-msvc.ps1`; `agy.exe` and `tailscale` require non-sandbox execution on Windows).
