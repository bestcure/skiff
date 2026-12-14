# SP-07: Remote-First Mobile Client & PWA

- **Spike ID**: `SP-07`
- **Verdict**: **Validated with Constraints (Desktop Chromium Mobile Emulation Verified; Physical iPhone Hardware = `Blocked`)**
- **Environment**: Windows 11 (`x86_64`), Node `v24.13.0`, Playwright `@playwright/test 1.66.0` (`channel: msedge`), Mobile Emulation `390x844 @ DPR=2`, backed live by Release `sp06_test_host` (`HTTPS/WSS`)

---

## 1. Platform Verification Split (Important Boundary)

| Platform Target | Status | Scope Covered |
|---|---|---|
| **Desktop Chromium (`msedge`) Mobile Emulation (`390x844`, `DPR=2`, Touch)** | **Validated on Emulation (`1/1` passed)** | Secure Context TLS (with Chromium `--ignore-certificate-errors` for local self-signed host), PWA manifest + Service Worker cache/activation, normative Lavender Dark tokens (`#17171c` / `#c5c8ed`), responsive bottom-nav shell (zero horizontal overflow), Demo Fixture Host Selector handler, pairing rejection/auth, real attachment upload (`POST /api/artifacts`), live WSS streaming, user-right / agent-left layout, non-optimistic approval (`textContent` DOM), pre-send `localStorage` draft persistence surviving real `page.route` transport abort and flushing once with dedup on restore, `snapshot_required` & `backpressure_snapshot_required` frame handlers, zero local CLI execution |
| **Physical iPhone Safari / iOS Add-to-Home-Screen PWA** | **`Blocked` (Pending Wave 4 Hardware Verification)** | Physical iOS self-signed certificate / Tailscale HTTPS trust UX (without `--ignore-certificate-errors`), iOS Safari background WS suspend/eviction, software keyboard safe-area viewport resizing, touch ergonomics & real app lifecycle |

---

## 2. Verified Mobile / PWA Architecture & Constraints

- **Pre-Send Draft Persistence (`CDX-W3-005`)**: Outbound submissions persist `{ command_id, payload }` to `localStorage` **before** `fetch('/api/commands')` and delete only on `2xx` acknowledgment. Transport loss during active submission keeps the draft and replays the identical `command_id` cleanly upon `online`/WS reconnect.
- **M1 Hardening Notes (`CLD-W3-011`)**: Move mobile Bearer credentials from `localStorage` / WebSocket URL query parameters to short-lived memory or `HttpOnly` secure cookies (`ADR-010`/`M3`), replace simulated foreground button/route aborts with multi-host switch routing, and obtain owner visual approval on actual devices.
- **Verification**:
  - Playwright JSON report: [`raw/sp07-playwright.json`](raw/sp07-playwright.json) (sanitized relative paths)
  - Execution log: [`raw/sp07-test.log`](raw/sp07-test.log)
  - Related ADR: [`ADR-011`](../../../docs/adr/ADR-011-mobile-pwa-client.md) (`Proposed`)
