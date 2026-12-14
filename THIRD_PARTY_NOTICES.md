# Third-Party Notices & License Review

## 1. Project License (Candidate)

Skiff's original source code, architecture documentation, and tooling scripts are licensed under the **Apache License, Version 2.0** ([`LICENSE`](LICENSE) — *Candidate pending final maintainer approval at M0 completion*).

---

## 2. Third-Party Dependency & Asset Matrix

Third-party libraries, runtimes, and tools remain subject to their own respective licenses and notices. When Skiff advances from M0 Technical Validation into distributable builds (`M1+`), exact bundled dependency notices (`cargo about` / license manifest generation) must accompany releases.

| Component | Ecosystem / Origin | Upstream License | Apache-2.0 Distribution Compatibility & Review Notes |
|---|---|---|---|
| `tauri`, `tauri-build`, `tokio`, `serde`, `serde_json`, `sha2`, `uuid`, `sqlx`, `windows-sys`, `portable-pty` | Rust / Cargo (M0 Spikes) | `Apache-2.0` and/or `MIT` | **Compatible** (retain copyright & MIT/Apache-2.0 notices in binary distributions). |
| `react`, `react-dom`, `vite`, `typescript`, `dockview`, `@xterm/xterm`, `@xterm/addon-fit`, `@xterm/addon-webgl`, `pngjs` | npm / pnpm (M0 Spikes) | `MIT` / `Apache-2.0` | **Compatible**. |
| `@playwright/test` | npm / pnpm (Test / Verification) | `Apache-2.0` | **Compatible** (dev/test runner dependency). |
| **`git2` / `libgit2` (`libgit2-sys`)** | Rust / C (M0 `SP-10` PoC) | `MIT`/`Apache-2.0` (`git2`) + **`GPL-2.0-only WITH GCC-exception-3.1` (Linking Exception)** (`libgit2`) | **Under Active Evaluation**: Skiff currently treats `git` CLI as primary (`Hybrid` candidate) and is conducting a minimal `gix` (`MIT` / `Apache-2.0`) comparison probe. If `libgit2` is retained beyond M0, verify static vs dynamic linking exception compliance with Apache-2.0 downstream distribution or switch in-process status/diff to `gix`. |
| `gitleaks` (verification tool only) | Go CLI (External Host Tool) | `MIT` | Executed externally during repository hygiene checks; not bundled in Skiff source or builds. |
| `SKIFF_FINAL_DESIGN/references/*.png` (7 concept mockups) | AI-generated conversation design mockups | Internal concept asset | Pending explicit owner sign-off / cleanup verification prior to initial Public Repository push (see [`public-repo-security-audit.md`](docs/verification/public-repo-security-audit.md)). |
