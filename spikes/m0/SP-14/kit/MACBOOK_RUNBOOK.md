# MacBook Wave 4 Integration Runbook (`SP-01..SP-14`)

> **Estimated Total Time**: **~55–75 min** for a full run (selective re-runs with `--failed-only` / `--spike` take **~5–15 min** reusing `CARGO_TARGET_DIR`).
> **Output Location**: Each run creates a non-overwriting folder at `${TMPDIR:-/tmp}/skiff-wave4-macbook-results/run-<UTC>-<PID>/` (`latest.txt` tracks the latest run; override with `OUT_DIR=...`).
> **Policy Reminder**: Do **NOT** pass real Tailscale hostnames/IPs, OS usernames, or local certificates into Git commits.

---

## 1. Division of Responsibilities

### Completed by AGY
- Implemented `SP-14` cross-device host/PWA client & verified Windows harness (`cross_device_tests.rs`).
- Resolved `CLD-W3R4-002` (`std::io::Error::last_os_error()` in `SP-13`) and standalone UTF-8 log sanitizer (`sanitize_log.py`).
- Provided single-command automated launchers (`start-windows-host.ps1`, `run-macbook-wave4.sh`) and real iPhone checklist (`IPHONE_CHECKLIST.md`).

### Executed Directly by User (Physical Hardware Required)
- Starting the Windows Host on your Tailnet/LAN IP (`start-windows-host.ps1`).
- Cloning/pulling the repo on your MacBook and running `run-macbook-wave4.sh` plus brief interactive `Cmd+*` / Korean IME checks.
- Executing Safari/PWA tests & temporary TLS trust setup on your physical iPhone (`IPHONE_CHECKLIST.md`).
- Approving any actual system permission prompt, OS reboot check, or Tailscale network toggle before running it.

---

## 2. Prerequisites & Pre-Install Notice (MacBook)

The script checks tool versions read-only and **never reinstalls tools already present**. Install only missing prerequisites (Homebrew / Xcode install may prompt for macOS admin rights — review before running):

| Tool | Recommended Version | Install Command (If Missing) |
|---|---|---|
| Xcode Command Line Tools | Current macOS SDK | `xcode-select --install` |
| Rust & Cargo | `1.80+` | Official `rustup` installer |
| Node.js, `pnpm`, Python 3 | Node `20 LTS+`, `pnpm 9+`, Python `3.9+` | Homebrew or official installer |
| Tailscale Client (read-only status check) | Current macOS App | Existing user Tailnet session |

---

## 3. Single-Command Execution Flow

### Step A — Start Windows Host (`Windows PC`, ~2 min setup)
Find your Windows Tailnet (`100.x.y.z`) or LAN (`192.168.x.x`) IP, then run (`Public Funnel` remains disabled):

```powershell
powershell -ExecutionPolicy Bypass -File .\spikes\m0\SP-14\kit\start-windows-host.ps1 -BindIp <WINDOWS_TAILNET_OR_LAN_IP> -Port 8443
```
Record the printed **Cert SHA-256 Pin** and **One-Time Pairing Codes #1–#4**.

### Step B — Pull Updates & Run Automated MacBook Suite

If you already cloned earlier, pull all updated spike branches (no re-clone required; re-running also preserves any existing paired device on the Windows Host):

```bash
git fetch origin spike/m0-wave1 spike/m0-wave2 spike/m0-wave3 spike/m0-wave4
git checkout spike/m0-wave4 && git pull --ff-only origin spike/m0-wave4
chmod +x ./spikes/m0/SP-14/kit/run-macbook-wave4.sh ./spikes/m0/SP-14/kit/sanitize_log.py

# Recommended targeted rerun of the 7 previously failed macOS items (reuses CARGO_TARGET_DIR):
./spikes/m0/SP-14/kit/run-macbook-wave4.sh --spike sp01,sp02,sp04,sp05,sp09,sp12,sp13

# Or automatically rerun only steps that failed in the previous run:
./spikes/m0/SP-14/kit/run-macbook-wave4.sh --failed-only

# Or run full suite + live SP-14 HTTPS probe (use a fresh unused pairing code; never resets already-paired devices):
SKIFF_HOST_URL="https://<WINDOWS_TAILNET_OR_LAN_IP>:8443" \
SKIFF_PAIRING_CODE="<PAIRING_CODE>" \
SKIFF_CERT_SHA256="<DISPOSABLE_CERT_SHA256_PIN>" \
./spikes/m0/SP-14/kit/run-macbook-wave4.sh --all

# Live probe only:
SKIFF_HOST_URL="https://<WINDOWS_TAILNET_OR_LAN_IP>:8443" \
SKIFF_PAIRING_CODE="<PAIRING_CODE>" \
SKIFF_CERT_SHA256="<DISPOSABLE_CERT_SHA256_PIN>" \
./spikes/m0/SP-14/kit/run-macbook-wave4.sh --live-probe-only
```

Sanitized results collect in `${TMPDIR:-/tmp}/skiff-wave4-macbook-results/run-<UTC>-<PID>/` without overwriting prior runs:
- `00-prereqs.txt`, `00-summary.json`, `01-tailscale-mode.json`, `02-matrix.txt`, `02-matrix.json`, `sp01..sp13*.log`, `03-sp14-cross-device.json`

### Step C — Interactive MacBook & Physical iPhone Checks (~15 min)
1. Open `https://<WINDOWS_TAILNET_OR_LAN_IP>:8443` in MacBook browser, pair with **Code #2**, verify live streaming, **Acquire Control Lease** (`echo MAC_LEASE_OK` succeeds while unpaired/observe peer gets `403`), **RTT vs ADE** split, and browser close -> reopen session continuity.
2. Check 11 `Cmd+*` hardware shortcuts and Korean IME input interactively in `SP-02` / `SP-04` / `SP-09`.
3. Complete [`IPHONE_CHECKLIST.md`](IPHONE_CHECKLIST.md) using **Code #3**.

### Step D — Mandatory Post-Test Cleanup (~2 min)
1. Press `Ctrl+C` in Windows `start-windows-host.ps1` (automatically deletes `%TEMP%\skiff-sp14-live-host`).
2. Remove the temporary iPhone Home Screen PWA icon, Safari website data, and disposable TLS certificate profile.
3. Clean temporary MacBook results folder once verified: `rm -rf "${TMPDIR:-/tmp}/skiff-wave4-macbook-results"`.
