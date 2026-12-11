# SP-11 — Visual Review & Playwright Capture Spike Report

- **Spike ID**: SP-11
- **Branch / Worktree**: `spike/m0-wave2` (`.orchestration/worktrees/wave2`, isolated from Track A)
- **Environment**: Windows 11 (`x86_64`), Node `v24.13.0`, `@playwright/test 1.66.0`, `pngjs 7.0.0`, Microsoft Edge `158.0.4370.61` (`channel: "msedge"`)
- **Verdict**: **Validated with Constraints** (Responsive multi-DPR capture, zero-overflow verification, DPR=2 `clip` region capture after `scrollIntoViewIfNeeded()`, exact `0px`-error CSS->scrolled full-page pixel annotation coordinate transform, full-rectangle `20,350/20,350` destructive pixel redaction, serialized `VisualFeedbackBundle` export excluding both `SYNTH_SECRET_TOKEN_9911` and original PNG, clean `3/3` Playwright JSON report, and honest `unexpected: 1` failure reporting empirically verified; Node v24.13.0 non-ASCII `%TEMP%` requires pure-ASCII `TEMP`/`TMP` on Windows)

## 1. Objective
Validate headless browser visual capture, responsive viewport integrity, `clip` region capture at DPR=2, scroll/DPR-aware annotation coordinate transform accuracy, full-box destructive sensitive-region pixel redaction inside serialized outbound feedback bundles, and structured Playwright JSON reporting without fabricated passes against a Lavender Dark preview server.

## 2. Commands & Fixtures
- Preview fixture: [`preview-server.mjs`](preview-server.mjs) (Lavender Dark `#17171c` / `#202027` / `#292a33` / `#393b4b` / `#c5c8ed`, synthetic `SYNTH_SECRET_TOKEN_9911`)
- Spec & config: [`playwright.config.mjs`](playwright.config.mjs), [`tests/visual-review.spec.mjs`](tests/visual-review.spec.mjs), [`honest-failure-test/honest-failure.spec.mjs`](honest-failure-test/honest-failure.spec.mjs)
- Executed commands (`TEMP`/`TMP` set to pure-ASCII temp path on Windows):
  ```powershell
  pnpm --dir .\spikes\m0\SP-11 install
  pnpm --dir .\spikes\m0\SP-11 test
  npx --prefix .\spikes\m0\SP-11 playwright test -c honest-failure-test/playwright.honest.mjs
  ```

## 3. Expected vs Observed

| Scenario | Expected | Observed | Evidence |
|---|---|---|---|
| Responsive Viewports (`1440x900`, `1280x720`, `390x844` @ DPR 2) | Zero horizontal overflow (`scrollWidth <= clientWidth`), exact physical pixel dimensions (`1440x900`, `1280x720`, `780x1688`) | Passed (`overflowOk: true` across all 3 viewports) | [`raw/responsive-metrics.json`](raw/responsive-metrics.json), [`raw/playwright-run.log`](raw/playwright-run.log) |
| DPR=2 Region Clip Capture (`220x90` CSS box) | Scroll target into view and capture exact DPR-scaled crop (`440x180` px) | Passed (`440x180`, SHA `b3a4e988...`) | [`raw/region-capture-proof.json`](raw/region-capture-proof.json) |
| Scrolled DPR=2 Annotation Transform (`scrollY=260`, `dpr=2`) | Document-pixel transform aligns within `<= 1px` and locates the rendered `#c5c8ed` border in `fullPage: true` PNG | Passed (`dx: 0, dy: 0`, `annotDomDocPx: {x: 128, y: 1120}`, `borderPixelRgbaVerified: [197, 200, 237, 255]`) | [`raw/coord-redaction-proof.json`](raw/coord-redaction-proof.json) |
| Full-Rectangle Destructive Redaction & `VisualFeedbackBundle` Serialization | All `20,350` pixels inside `{x0:445, y0:176, x1:814, y1:230}` equal `[17, 17, 21, 255]` in re-decoded `redactedPngBase64`; outbound `VisualFeedbackBundle` (`76,224` bytes) excludes plaintext secret and original PNG (`originalSha256 != redactedArtifactSha256`) | Passed (`totalMaskedPixels: 20350`, `nonMaskedPixels: 0`, `bundleSecretLeaked: false`, `bundleOriginalExcluded: true`) | [`raw/coord-redaction-proof.json`](raw/coord-redaction-proof.json), [`raw/visual-feedback-bundle.json`](raw/visual-feedback-bundle.json) |
| Structured Playwright JSON Report | Real Playwright JSON report records `expected: 3, unexpected: 0, skipped: 0` | Passed (`3 passed (9.9s)`, `unexpected: 0`) | [`raw/playwright-report.json`](raw/playwright-report.json) |
| Honest Failure Capture (`honest-failure-test/`) | Deliberately failing assertion exits non-zero (`exit=1`) and reports `"unexpected": 1` in JSON | Passed (`HONEST_FAIL_CODE=1`, `expected: 0, unexpected: 1`) | [`raw/honest-failure-report.json`](raw/honest-failure-report.json) |

## 4. Technical Constraints & Limitations
1. **Playwright `boundingBox()` & `clip` Viewport Clipping**: Empirically confirmed two traps: (a) `locator.boundingBox()` returns viewport-relative CSS coordinates (requiring `window.scrollX/Y` + `deviceScaleFactor` conversion for full-page PNGs), and (b) `page.screenshot({ clip })` without scrolling clips elements at the viewport boundary (capturing `80px` instead of `180px` when below fold). Region capture must scroll elements into view or use full-page coordinates cleanly.
2. **Windows Non-ASCII `%TEMP%` Node v24 Crash**: Under Node v24.13.0 on Windows accounts with non-ASCII `%TEMP%`, `@playwright/test` test-result directory cleanup crashed with `0xC0000409` (`-1073740791`). Skiff runtime must launch Playwright workers with an ASCII temporary directory (`TEMP`/`TMP`).
3. **Edge Channel & macOS/Safari Browsers**: Verified with system Microsoft Edge (`158.0.4370.61`); Safari/WebKit visual capture on macOS remains `Blocked`.
