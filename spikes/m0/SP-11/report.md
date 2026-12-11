# SP-11 — Visual Review & Playwright Capture Spike Report

- **Spike ID**: SP-11
- **Branch / Worktree**: `spike/m0-wave2` (`.orchestration/worktrees/wave2`, isolated from Track A)
- **Environment**: Windows 11 (`x86_64`), Node `v24.13.0`, `@playwright/test 1.66.0`, `pngjs 7.0.0`, Microsoft Edge `158.0.4370.61` (`channel: "msedge"`)
- **Verdict**: **Validated with Constraints** (Responsive multi-DPR capture, zero-overflow verification, exact `0px`-error CSS->scrolled full-page pixel annotation coordinate transform verified against actual PNG border RGBA, destructive RGB pixel redaction, Playwright JSON test report, and honest failure reporting empirically verified; Node v24.13.0 non-ASCII `%TEMP%` requires pure-ASCII `TEMP`/`TMP` on Windows)

## 1. Objective
Validate headless browser visual capture, responsive viewport integrity, scroll/DPR-aware annotation coordinate transform accuracy, destructive sensitive-region pixel redaction, and structured Playwright JSON reporting without fabricated passes against a Lavender Dark preview server.

## 2. Commands & Fixtures
- Preview fixture: [`preview-server.mjs`](preview-server.mjs) (Lavender Dark `#17171c` / `#202027` / `#292a33` / `#393b4b` / `#c5c8ed`, synthetic `SYNTH_SECRET_TOKEN_9911`)
- Spec & config: [`playwright.config.mjs`](playwright.config.mjs), [`tests/visual-review.spec.mjs`](tests/visual-review.spec.mjs), [`honest-failure-test/honest-failure.spec.mjs`](honest-failure-test/honest-failure.spec.mjs)
- Executed commands:
  ```powershell
  pnpm --dir .\spikes\m0\SP-11 install
  pnpm --dir .\spikes\m0\SP-11 test
  ```

## 3. Expected vs Observed

| Scenario | Expected | Observed | Evidence |
|---|---|---|---|
| Responsive Viewports (`1440x900`, `1280x720`, `390x844` @ DPR 2) | Zero horizontal overflow (`scrollWidth <= clientWidth`), exact physical pixel image dimensions (`1440x900`, `1280x720`, `780x1688`) | Passed (`2.6s`; `overflowOk: true` across all 3 viewports) | [`raw/responsive-metrics.json`](raw/responsive-metrics.json), [`raw/playwright-run.log`](raw/playwright-run.log) |
| Scrolled DPR=2 Annotation Transform (`scrollY=260`, `dpr=2`) | Document-pixel transform aligns within `<= 1px` and locates the rendered `#c5c8ed` border in `fullPage: true` PNG | Passed (`dx: 0, dy: 0`, `annotDomDocPx: {x: 128, y: 1120}`, `borderPixelRgbaVerified: [197, 200, 237, 255]`) | [`raw/coord-redaction-proof.json`](raw/coord-redaction-proof.json) |
| Destructive Pixel Redaction (`data-redact="true"`) | Sensitive field PNG region `{x0:445, y0:176, x1:814, y1:230}` overwritten with `[17, 17, 21, 255]` (`#111115`); plaintext token excluded from bundle metadata | Passed (`centerPixelRgbaAfterMask: [17, 17, 21, 255]`, `secretValueExcludedFromBundle: true`) | [`raw/coord-redaction-proof.json`](raw/coord-redaction-proof.json) |
| Structured Playwright JSON Report | Real Playwright JSON report records suite timings and exact per-test status | Passed (`2 passed (5.0s)`, zero skipped) | [`raw/playwright-report.json`](raw/playwright-report.json) |
| Honest Failure Capture (`honest-failure-test/`) | Deliberately failing assertion exits non-zero (`exit=1`) and reports `"status": "failed"` in JSON | Passed (`HONEST_FAIL_EXIT=1`, recorded in `raw/honest-failure-report.json`) | [`raw/honest-failure-report.json`](raw/honest-failure-report.json) |

## 4. Technical Constraints & Limitations
1. **Playwright `boundingBox()` Is Viewport-Relative**: Initial empirical test proved `locator.boundingBox()` returns viewport-relative CSS coordinates (differed by `260 * 2 = 520px` when scrolled `y=260` at DPR 2). Skiff's annotation transform must explicitly add `(window.scrollX, window.scrollY)` before multiplying by `deviceScaleFactor` to match full-page PNG coordinates.
2. **Windows Non-ASCII `%TEMP%` Node v24 Crash**: Under Node v24.13.0 on Windows accounts with non-ASCII `%TEMP%`, `@playwright/test` test-result directory cleanup crashed with `0xC0000409` (`-1073740791`). Skiff runtime must launch Playwright workers with an ASCII temporary directory (`TEMP`/`TMP`).
3. **Edge Channel & Linux/macOS Browsers**: Verified with system Microsoft Edge (`158.0.4370.61`) without separate Chromium download; Safari/WebKit visual capture on macOS remains `Blocked`.
