# SP-07: Remote-First Mobile Client & PWA

- **Spike ID**: `SP-07`
- **Verdict**: **Validated with Constraints (Desktop Chromium Mobile Emulation Verified; Physical iPhone Hardware = `Blocked`)**
- **Environment**: Windows 11 (`x86_64`), Node `v24.13.0`, Playwright `@playwright/test 1.66.0` (`channel: msedge`), Mobile Emulation `390x844 @ DPR=2`, backed live by Release `sp06_test_host` (`HTTPS/WSS`)

---

## 1. Platform Verification Split (Important Boundary)

| Platform Target | Status | Scope Covered |
|---|---|---|
| **Desktop Chromium (`msedge`) Mobile Emulation (`390x844`, `DPR=2`, Touch)** | **Validated on Emulation (`1/1` passed in `4.6s`)** | Secure Context TLS, PWA manifest + Service Worker cache/activation, Lavender Dark responsive bottom-nav shell (no horizontal overflow), Host Selector, pairing rejection/auth, real attachment upload (`POST /api/artifacts`), live WSS streaming, user-right / agent-left layout, non-optimistic approval, disconnect -> `localStorage` offline draft -> reconnect deduplicated single delivery, simulated foreground resume sync, zero local CLI execution |
| **Physical iPhone Safari / iOS Add-to-Home-Screen PWA** | **`Blocked` (Pending Wave 4 Hardware Verification)** | Physical iOS self-signed certificate / Tailscale HTTPS trust UX, iOS Safari background WS suspend/eviction, software keyboard safe-area viewport resizing, touch target ergonomics on real device |

---

## 2. Verified Mobile / PWA Checklist

- **Remote-first Client Architecture**: Zero local agent CLI spawning on mobile (`localCliExecution: "NOT_SUPPORTED_ON_MOBILE"`). Every prompt, attachment, and approval executes on the paired `SP-06` host.
- **Offline Draft & Duplicate Prevention**: Draft saved in `localStorage` while offline (`draft-count = 1`), then flushed upon WebSocket reconnect using client-generated `command_id` UUID with a forced retry — verified `dedupReplayObserved === true` and `.msg-user` rendered exactly once (`2` total messages).
- **Secure Context & Installability**: Served over HTTPS (`window.isSecureContext === true`) with valid `manifest.webmanifest` (`display: standalone`, `theme_color: #8f7cff`) and active Service Worker (`/sw.js`).
- **Evidence**:
  - Playwright JSON report: [`raw/sp07-playwright.json`](raw/sp07-playwright.json) (sanitized relative paths)
  - Execution log: [`raw/sp07-test.log`](raw/sp07-test.log)
  - Related ADR: [`ADR-011`](../../../docs/adr/ADR-011-mobile-pwa-client.md) (`Proposed`)
