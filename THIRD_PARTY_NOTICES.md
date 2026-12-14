# Third-Party Notices & License Review

## 1. Project License

Skiff's original source code, documentation, and orchestration tooling are licensed under the **Apache License, Version 2.0** ([`LICENSE`](LICENSE)).

Adopting Apache-2.0 for Skiff does **not** alter the licenses of any third-party components or dependencies; every third-party library remains governed by its respective upstream license terms. If ownership or license compatibility cannot be confirmed for any third-party asset or dependency, that item is excluded from publication or kept out of release distributions until resolved.

---

## 2. Third-Party Dependency & Asset Matrix

| Component | Ecosystem / Origin | Upstream License | Apache-2.0 Compatibility & Notice / Review Obligations |
|---|---|---|---|
| `tauri`, `tauri-build`, `tokio`, `serde`, `serde_json`, `sha2`, `uuid`, `sqlx`, `windows-sys`, `portable-pty` | Rust / Cargo (M0 Spikes) | `Apache-2.0` and/or `MIT` | **Compatible** (retain upstream copyright & license notices in binary distributions). |
| `react`, `react-dom`, `vite`, `typescript`, `dockview`, `@xterm/xterm`, `@xterm/addon-fit`, `@xterm/addon-webgl`, `pngjs` | npm / pnpm (M0 Spikes) | `MIT` / `Apache-2.0` | **Compatible**. |
| `@playwright/test` | npm / pnpm (Test / Verification) | `Apache-2.0` | **Compatible** (dev/test verification dependency). |
| **`git2` / `libgit2` (`libgit2-sys`)** | Rust / C (M0 `SP-10` PoC) | `MIT`/`Apache-2.0` (`git2`) + **`GPL-2.0-only WITH GCC-exception-3.1` (Linking Exception)** (`libgit2`) | **Separate Distribution Review Pending**: Retained provisionally for M0 `SP-10` while keeping `git` CLI primary and conducting a minimal `gix` (`MIT` / `Apache-2.0`) comparison probe (`Wave 3`). Static vs. dynamic linking-exception obligations under Apache-2.0 distribution must be resolved before final M0 ADR approval; no compiled product binaries are shipped in M0. |
| `gitleaks` (verification tool only) | Go CLI (External Host Tool) | `MIT` | Executed externally during repository hygiene checks; not bundled in repository or distributed builds. |
| Original Concept UI PNG Mockups (7 files) | Offline reference assets | Archived offline only | **Excluded from public repository history** per maintainer policy (not included or distributed). |
