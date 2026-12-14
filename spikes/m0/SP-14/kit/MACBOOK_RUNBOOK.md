# MacBook Wave 4 Integration Runbook (`SP-01..SP-14`)

> **Estimated Total Time**: **~55–75 min** (Windows Host start + MacBook automated run + interactive WKWebView/IME/iPhone checks + cleanup).
> **Policy Reminder**: Do **NOT** pass real Tailscale hostnames/IPs, OS usernames, or local certificates into Git commits. Output collected in `wave4-macbook-results/` is auto-sanitized for home paths and `100.x.y.z` IPs.

---

## 1. Division of Responsibilities

### Completed by AGY
- Implemented `SP-14` cross-device host/PWA client & verified Windows-side multi-client harness (`cross_device_tests.rs`).
- Added cross-platform `#[cfg(unix)]` compatibility to `SP-13` (`libc::flock`) and `SP-14` (`sh` PTY).
- Created Windows launcher (`spikes/m0/SP-14/kit/start-windows-host.ps1`), MacBook collector (`spikes/m0/SP-14/kit/run-macbook-wave4.sh`), and iPhone verification checklist (`spikes/m0/SP-14/kit/IPHONE_CHECKLIST.md`).

### Executed Directly by User (Physical Hardware Required)
- Starting the Windows Host on your Tailnet/LAN IP (or localhost/LAN during supervised testing).
- Running the verification script on your physical MacBook (plus quick interactive checks: Korean Hangul IME input in `xterm.js` and 11 `Cmd+*` hardware shortcuts).
- Executing Safari/PWA tests & temporary TLS trust setup on your physical iPhone.
- Approving any actual Tailscale network mode switch or physical OS reboot test before running it.

---

## 2. Prerequisites & Required Tools (MacBook)

| Tool | Recommended Version | Install Needed If Missing |
|---|---|---|
| Xcode Command Line Tools | Latest macOS SDK | `xcode-select --install` |
| Rust & Cargo | `1.80+` (current repo uses `1.100.1`) | Official `rustup.rs` installer |
| Node.js & `pnpm` | Node `20 LTS+`, `pnpm 9+` | Homebrew or official installer |
| Playwright WebKit (for Safari-engine automated UI checks) | Repo lockfile version | `pnpm dlx playwright install webkit` |
| Tailscale Desktop / CLI (optional read-only Direct vs DERP check) | Current macOS App | Only inspect `tailscale status` read-only |

---

## 3. Step-by-Step Execution

### Step A — Start Windows Host (`Windows PC`)
Find your Windows Tailnet (`100.x.y.z`) or local LAN IP (`192.168.x.x`), then run in PowerShell from the repo root (`Public Funnel` remains disabled):

```powershell
powershell -ExecutionPolicy Bypass -File .\spikes\m0\SP-14\kit\start-windows-host.ps1 -BindIp <WINDOWS_TAILNET_OR_LAN_IP> -Port 8443
```
Save the printed:
- `https://<WINDOWS_TAILNET_OR_LAN_IP>:8443`
- **Disposable Cert SHA-256 Pin**
- **One-Time Pairing Code #1** (for MacBook), **#2** (for MacBook Safari/Chrome UI), **#3** (for iPhone)

### Step B — Run Automated MacBook Suite (`MacBook Terminal`, ~25–35 min)
On your MacBook (checked out at `spike/m0-wave4`):

> **Note (`SP-13` Excluded Until Closed)**: Per Wave 3 R4 governance, `sp13-recovery-posix` is automatically marked `SKIPPED (BLOCKED)` by this script because `SP-13` remains `REWORK_REQUIRED` (`CLD-W3R4-001` & `CLD-W3R4-002` macOS `__errno_location` gap). Wave 1 (`SP-01`/`02`/`05`) and Wave 2 (`SP-04`/`08`/`09`) manifests are resolved automatically via clean temporary detached worktrees outside the main checkout.

```bash
chmod +x ./spikes/m0/SP-14/kit/run-macbook-wave4.sh
SKIFF_HOST_URL="https://<WINDOWS_TAILNET_OR_LAN_IP>:8443" \
SKIFF_PAIRING_CODE="<PAIRING_CODE_1>" \
SKIFF_CERT_SHA256="<DISPOSABLE_CERT_SHA256_PIN>" \
./spikes/m0/SP-14/kit/run-macbook-wave4.sh
```

Results automatically collect outside the repository under `${TMPDIR:-/tmp}/skiff-wave4-macbook-results/` (override with `OUT_DIR=...`), with repo paths, `$HOME`, hostname, username, `.ts.net` domains, Tailnet/LAN IPv4, and private/link-local IPv6 addresses masked cleanly:
- `00-prereqs.txt`, `01-tailscale-mode.json`, `02-matrix.txt`, `sp01..sp12*.log`, `03-sp14-cross-device.json` (`sp13-recovery-posix` is recorded as `SKIPPED (BLOCKED)` in `02-matrix.txt` with no `sp13` run log).

### Step C — Interactive MacBook Checks (~15 min)
1. Open `https://<WINDOWS_TAILNET_OR_LAN_IP>:8443` in MacBook browser, enter **Pairing Code #2**, verify:
   - Real-time conversation stream & shared history with Windows/iPhone
   - **Acquire Control Lease** -> type `echo MAC_LEASE_OK` in Remote Terminal -> verify output arrives while non-controller device gets HTTP `403`
   - Measure **RTT vs ADE** latency button (confirm network RTT vs sub-millisecond host `ade_proc_us` are separated)
   - Kill Chrome/browser tab (`Client UI close`) while background work finishes -> reopen & confirm host-authoritative state survives
2. On MacBook `SP-02` / `SP-04` / `SP-09`, verify 11 `Cmd+*` shortcuts and live Korean Hangul IME (`안/녕`) composition without duplicated commit chars.
3. Optional (only if approved): run physical **reboot recovery** check (`boot_epoch` change + OS process non-survival check) and **Device Revocation** test (`POST /api/devices/<id>/revoke`). Note that restarting `sp14_host` generates a new disposable TLS certificate & SHA-256 pin (`CLD-W4-006`), so re-verify or re-trust the new certificate after restart.

### Step D — Cleanup After Tests (~3 min)
1. Stop `start-windows-host.ps1` (`Ctrl+C`) and delete the disposable temp folder:
   `Remove-Item -Recurse -Force "$env:TEMP\skiff-sp14-live-host"`
2. Keep `wave4-macbook-results/` local until reviewed/sanitized; NEVER commit raw certificates, Tailnet IPs, or personal machine names.
