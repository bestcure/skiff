# ADR-011: Remote-First Mobile Client as Responsive Web / PWA (`Proposed`)

- **Status**: Proposed (Pending M0 Wave 3 Codex Review, Claude Code Independent Verification, and Final M0 ADR Approval)
- **Milestone**: M0 (`SP-07`, Branch `spike/m0-wave3`)
- **Candidate Technology**: Responsive Lavender Dark PWA (`#17171c` / `#c5c8ed`, `Web App Manifest`, `Service Worker` shell caching, pre-send `localStorage`/`IndexedDB` outbound queue, `HTTPS/WSS` client bound to paired `SP-06` desktop host)

## Context
Skiff mobile targets quick status review, approvals, conversation follow-ups, attachment uploads, and host selection from a phone over Tailscale/LAN without duplicating agent execution or databases on the phone. Reliable submission requires persisting outbound drafts before network dispatch so sudden disconnects never drop user input.

## Proposed Decision
1. **Remote-First Client Only**: Mobile never executes local CLIs or stores authoritative Git/task state; all mutations target a paired host via `SP-06` `CommandEnvelope`s with client-generated `command_id`s.
2. **Unified Lavender Dark Design Tokens**: Use `#17171c` canvas and `#c5c8ed` lavender accent aligned with `SKIFF_FINAL_DESIGN`, user-right bubble / agent-left open body grammar, 4-tab mobile bottom navigation (`Overview`, `Bots`, `Inbox`, `Settings`), safe DOM `textContent` rendering, and non-optimistic host-confirmed approval updates.
3. **Pre-Send Persistent Queue + Both Snapshot Frame Handlers**: Persist outbound messages with stable `command_id`s **before** HTTP POST and delete only after `2xx` confirmation; reconcile both `snapshot_required` and `backpressure_snapshot_required` frames and refresh snapshots on reconnect/`online`/`visibilitychange`.
4. **Honest Platform Gate**: Desktop Chromium emulation (`--ignore-certificate-errors` on self-signed local TLS) validates responsive UI, SW installability hooks, transport-loss draft preservation, and `SP-06` protocol compatibility; physical iPhone Safari/iOS PWA verification (real TLS trust, background eviction, virtual keyboard) remains an explicit Wave 4 gate.

## Consequences & Limitations
- **Pros**: Proven pre-send draft survival across aborted HTTP POSTs, zero XSS `innerHTML` usage on host approval payloads, single frontend grammar across desktop/mobile.
- **Constraints**: Self-signed TLS trust in Chromium emulation relied on `--ignore-certificate-errors`; `localStorage` Bearer persistence must tighten before `M3` production auth; physical iPhone hardware stays `Blocked` until Wave 4.
