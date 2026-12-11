# ADR-009: Visual Review Pipeline — Edge/Chromium Playwright & Destructive Pixel Redaction (Proposed)

- **Status**: Proposed (Pending M0 Wave 2 Codex Review, Claude Code Independent Verification, and User Approval)
- **Milestone**: M0 (`SP-11`, Branch `spike/m0-wave2`)
- **Candidate Technology**: Host-managed `@playwright/test` (using installed Microsoft Edge / Chromium channel) + `pngjs`/image buffer redaction + canonical full-page image pixel coordinates + structured `VisualFeedbackBundle` export

## Context
Skiff's Visual Review surface requires responsive viewport capture (`1440x900`, `1280x720`, `390x844`), DPR=2 region clip capture, pixel-accurate annotations across scroll offsets and high-DPI displays (`DPR=2`), complete destructive pixel redaction across every pixel of sensitive regions before dispatching bundles to agents, and structured Playwright JSON test evidence without fabricated passes.

## Proposed Decision
1. **Canonical Coordinate Frame & Scrolled Region Capture**: Store annotation geometry strictly in **unscaled full-page image pixels** (`(cssRect + scrollOffset) * deviceScaleFactor`), empirically verified to `0px` transform error (`[197, 200, 237, 255]` border pixel readback at `DPR=2, scrollY=260`), and ensure region clip captures scroll targets into the viewport before `page.screenshot({ clip })`.
2. **Verified Destructive Raster Redaction Before Bundle Serialization**: Overwrite every pixel in the target bounding rectangle (`20,350 / 20,350` pixels verified `nonMaskedPixels: 0`) with `[17, 17, 21, 255]`, keep the unredacted original artifact local-only, and serialize outbound `VisualFeedbackBundle` payloads containing `redactedArtifactSha256`, `redactedPngBase64`, and separated `annotations[]` / `feedbackItem` records with zero plaintext secrets or original PNG bytes.
3. **Host-Managed Playwright Execution**: Use system Microsoft Edge (`channel: "msedge"`) on Windows when present, run workers under a pure-ASCII temp dir (`TEMP`/`TMP`) to avoid Node v24 non-ASCII `fs.rmSync` crashes (`0xC0000409`), and surface raw Playwright JSON results verbatim (`passed`/`failed`/`skipped`).

## Consequences & Limitations
- **Pros**: Proven `0px`-error annotation mapping at DPR=2, DPR=2 region clip capture (`440x180`), `100%` per-pixel redacted PNG verification inside the outbound JSON bundle, system Edge compatibility, clean `3/3` Playwright report, and honest failure reporting (`unexpected: 1`).
- **Constraints**: Requires explicit `TEMP`/`TMP` ASCII sanitization on Node v24 Windows hosts; macOS WebKit/Safari visual capture parity remains `Blocked`.
- **Alternatives**: Overlay CSS redaction at capture time via DOM mutation (rejected alone because unmasked backing screenshots or stale styles risk leaking sensitive bytes).
