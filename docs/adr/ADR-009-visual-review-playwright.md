# ADR-009: Visual Review Pipeline — Edge/Chromium Playwright & Destructive Pixel Redaction (Proposed)

- **Status**: Proposed (Pending M0 Wave 2 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (`SP-11`, Branch `spike/m0-wave2`)
- **Candidate Technology**: Host-managed `@playwright/test` (using installed Microsoft Edge / Chromium channel) + `pngjs`/image buffer redaction + canonical full-page image pixel coordinates

## Context
Skiff's Visual Review surface requires responsive viewport capture (`1440x900`, `1280x720`, `390x844`), pixel-accurate annotations across scroll offsets and high-DPI displays (`DPR=2`), irreversible pixel redaction of sensitive elements before sending screenshots to agents, and structured Playwright JSON test evidence without fabricated passes.

## Proposed Decision
1. **Canonical Coordinate Frame**: Store annotation geometry strictly in **unscaled full-page image pixels** (`(cssRect + scrollOffset) * deviceScaleFactor`), empirically verified to `0px` transform error (`[197, 200, 237, 255]` border pixel readback at `DPR=2, scrollY=260`).
2. **Destructive Raster Redaction Before Agent Dispatch**: Burn redacted regions into the exported PNG raster (`[17, 17, 21, 255]`) while keeping the immutable unredacted original local-only and excluding sensitive DOM values from bundle metadata.
3. **Host-Managed Playwright Execution**: Use system Microsoft Edge (`channel: "msedge"`) on Windows when present (avoiding multi-hundred-MB Chromium downloads unless requested), run workers under a pure-ASCII temp dir (`TEMP`/`TMP`) to avoid Node v24 non-ASCII `fs.rmSync` crashes (`0xC0000409`), and surface raw Playwright JSON results verbatim (`passed`/`failed`/`skipped`).

## Consequences & Limitations
- **Pros**: Proven `0px`-error annotation mapping at DPR=2, destructive PNG pixel mask verification, system Edge compatibility, and honest failure reporting (`exit=1` preserved).
- **Constraints**: Requires explicit `TEMP`/`TMP` ASCII sanitization on Node v24 Windows hosts; macOS WebKit/Safari visual capture parity remains `Blocked`.
- **Alternatives**: Overlay CSS redaction at capture time via DOM mutation (rejected alone because unmasked backing screenshots or stale styles risk leaking sensitive bytes).
