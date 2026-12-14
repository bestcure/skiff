# ADR-011: Remote-First Mobile Client as Responsive Web / PWA (`Proposed`)

- **Status**: Proposed (Pending M0 Wave 3 Codex Review, Claude Code Independent Verification, and Final M0 ADR Approval)
- **Milestone**: M0 (`SP-07`, Branch `spike/m0-wave3`)
- **Candidate Technology**: Responsive Lavender Dark PWA (`Web App Manifest`, `Service Worker` shell caching, `localStorage`/`IndexedDB` offline draft queue, `HTTPS/WSS` client bound to paired `SP-06` desktop host)

## Context
Skiff mobile targets quick status review, approvals, conversation follow-ups, attachment uploads, and host selection from a phone over Tailscale/LAN without duplicating agent execution or databases on the phone. PWA installation and WebSocket reliability depend on Secure Context (`HTTPS`), offline draft persistence without duplicate commands, and explicit visibility-change cursor reconciliation.

## Proposed Decision
1. **Remote-First Client Only**: Mobile never executes local CLIs or stores authoritative Git/task state; all mutations target a paired host via `SP-06` `CommandEnvelope`s with client-generated `command_id`s.
2. **Same Conversation & Layout Grammar**: Share Lavender Dark tokens (`#12101a`), user-right bubble / agent-left open body grammar, 4-tab mobile bottom navigation (`Overview`, `Bots`, `Inbox`, `Settings`), and non-optimistic approval status updates confirmed by host events.
3. **Offline Draft Queue + Visibility Resync**: When disconnected, composer submissions queue locally with stable `command_id`s and flush deterministically on reconnect via `SP-06` server-side deduplication; returning to foreground (`visibilitychange`) queries `/api/snapshot` and resumes `/ws?cursor=lastSeq`.
4. **Honest Platform Gate**: Desktop Chromium emulation validates responsive UI, SW installability hooks, offline drafts, and E2E `SP-06` protocol compatibility; physical iPhone Safari/iOS PWA verification remains an explicit Wave 4 gate.

## Consequences & Limitations
- **Pros**: Single frontend grammar across desktop/mobile (`packages/design-system`, `packages/frontend` later in M3), offline drafts survive disconnects without duplicate execution, works inside HTTPS Secure Context with active Service Worker.
- **Constraints**: Self-signed cert trust without CA/Tailscale HTTPS cert requires `--ignore-certificate-errors` in automated Chromium emulation; real iOS Safari background freeze recovery, viewport height with virtual keyboard, and self-signed TLS UX remain untested (`Blocked` until physical iPhone check in Wave 4).
