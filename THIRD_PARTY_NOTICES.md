# Third-Party Notices & License Review

## 1. Project License

Skiff's original source code, documentation, and orchestration tooling are licensed under the **Apache License, Version 2.0** ([`LICENSE`](LICENSE)).

Adopting Apache-2.0 for Skiff does **not** alter the licenses of any third-party components or dependencies; every third-party library remains governed by its respective upstream license terms. If ownership or license compatibility cannot be confirmed for any third-party asset or dependency, that item is excluded from publication or kept out of release distributions until resolved.

---

## 2. Third-Party Dependency & Asset Matrix

| Component | Ecosystem / Origin | Upstream License | Apache-2.0 Compatibility & Notice / Review Obligations |
|---|---|---|---|
| `tauri`, `tauri-build`, `tokio`, `tokio-rustls`, `rustls`, `rcgen`, `axum`, `rusqlite`, `serde`, `serde_json`, `sha2`, `uuid`, `sqlx`, `windows-sys`, `portable-pty`, `libc` | Rust / Cargo (M0 Spikes) | `Apache-2.0` and/or `MIT` (and `Zlib`/`Unicode-3.0` permissives via `rusqlite` bundled SQLite public-domain core) | **Compatible** (retain upstream copyright & license notices in binary distributions). |
| **`gix` (`0.91.0`) & transitive permissive crates (`zlib-rs`, `jiff`, `gix-*`, etc.)** | Rust / Cargo (M0 `SP-10-gix-probe`, **Primary Hybrid Candidate** w/ Git CLI) | `MIT OR Apache-2.0` (`gix`); `MIT` / `Apache-2.0` / `Unlicense` / `CC0-1.0` / `Zlib` / `Unicode-3.0` | **Compatible**. Primary native read/status/history candidate alongside `git` CLI; final stack vote deferred to Wave 5 ADR approval. |
| **`uluru` (`3.1.0`)** *(transitive dependency via `gix` LRU cache)* | Rust / Cargo (M0 `SP-10-gix-probe`) | **`MPL-2.0`** *(weak file-level copyleft)* | **Compatible with Notice**: Must retain `MPL-2.0` license & file-level attribution notice in distributed binaries if `gix` is confirmed at Wave 5 ADR approval ([`DEC-004`](docs/decisions/DEC-004-wave3-disposition.md)). |
| **`git2` / `libgit2` (`libgit2-sys`)** | Rust / C (M0 `SP-10` Wave 2 PoC) | `MIT`/`Apache-2.0` (`git2`) + **`GPL-2.0-only WITH GCC-exception-3.1` (Linking Exception)** (`libgit2`) | **Retained in M0 Reference / Secondary**: Static vs. dynamic linking-exception obligations under Apache-2.0 distribution require explicit legal/packaging review if ever re-selected instead of `gix` + Git CLI; no compiled product binaries are shipped in M0. |
| `react`, `react-dom`, `vite`, `typescript`, `dockview`, `@xterm/xterm`, `@xterm/addon-fit`, `@xterm/addon-webgl`, `pngjs` | npm / pnpm (M0 Spikes) | `MIT` / `Apache-2.0` | **Compatible**. |
| `@playwright/test` | npm / pnpm (Test / Verification) | `Apache-2.0` | **Compatible** (dev/test verification dependency). |
| `gitleaks` (verification tool only) | Go CLI (External Host Tool) | `MIT` | Executed externally during repository hygiene checks; not bundled in repository or distributed builds. |
| Original Concept UI PNG Mockups (7 files) | Offline reference assets | Archived offline only | **Excluded from public repository history** per maintainer policy (not included or distributed). |
