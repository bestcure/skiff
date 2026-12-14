# Skiff

**Agentic Development Environment**

A lightweight, local-first, conversation-driven development environment for humans and AI agents.

> **Current Stage**: **M0 Technical Validation**
> **Product Implementation**: **Not Started** (`apps/`, `crates/`, `packages/` do not exist yet)
> **Release Status**: **Pre-alpha / Research & Development**
> **License**: [`Apache-2.0`](LICENSE) *(Skiff original code & docs; third-party dependencies governed by [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md))*

---

## Product Direction

Skiff is designed around nine core architectural principles ([`SKIFF_FINAL_DESIGN/`](SKIFF_FINAL_DESIGN/)):

- **Conversation-first**: Unified conversation surface (`Conversation`, `Workspace`, `Hybrid`, and mobile) — user messages right-aligned in lavender bubbles, agent responses left-aligned open prose.
- **Local-first**: Independent host runtime daemon + SQLite WAL/outbox event persistence so background agent work survives UI window closures.
- **Multi-Agent Orchestration**: Structured task envelopes, worker buses, bounded concurrency, and independent verification workflows.
- **Persistent Agent Sessions**: Stable bot identities, session continuity/resume where supported by the CLI, and explicit context reconstruction without faking incompatible session transfers.
- **Git-native Workspace**: Multi-repo overview, worktree isolation, dirty worktree protection, and hybrid native/CLI Git operations.
- **Review-first Project Inspector**: Read-only code/tree inspection, pinned commit SHAs, and distinction between verified evidence, declared docs, and inferred claims.
- **Integrated Visual Review**: Side-by-side conversation + preview, DPR/scroll-accurate pixel annotations, destructive screenshot redaction, and real Playwright reporting.
- **Cross-device Control**: Direct host-to-client pairing over Tailscale/LAN (`observe` vs single `control` terminal lease) with device revocation and snapshot resync.
- **Lightweight Runtime**: Idle-first resource governance, explicit hardware/OS enforcement levels (`L0–L3`), and zero mandatory API keys (reusing existing authenticated CLIs).

*Features above are **Planned** (M1–M11 roadmap in [`03-delivery.md`](SKIFF_FINAL_DESIGN/docs/03-delivery.md)); current repository artifacts under `spikes/m0/` are **Experimental** M0 technical validation prototypes only.*

---

## Design & Architecture Baseline

- **Normative Specification (Single Source of Truth)**: [`SKIFF_FINAL_DESIGN/`](SKIFF_FINAL_DESIGN/)
- **Visual System**: Lavender Dark Material-inspired palette & compact developer typography ([`01-product-ux.md`](SKIFF_FINAL_DESIGN/docs/01-product-ux.md))
- **Proposed ADRs (Pending M0 Completion & Approval)**: [`docs/adr/`](docs/adr/) (`ADR-001`..`ADR-009` — all `Proposed`, not locked)
- **Live M0 Status Entrypoint (Default Branch)**: [`.orchestration/STATUS.md`](.orchestration/STATUS.md) · [`.orchestration/FINDING_REGISTER.md`](.orchestration/FINDING_REGISTER.md) · [`.orchestration/WORKFLOW.md`](.orchestration/WORKFLOW.md)

## Repository Branch Layout

- `main`: Clean baseline, normative text specification ([`SKIFF_FINAL_DESIGN/`](SKIFF_FINAL_DESIGN/)), license/governance docs, and live orchestration status entrypoint ([`.orchestration/STATUS.md`](.orchestration/STATUS.md))
- `develop`: Integration branch aligned with `main`
- `spike/m0-wave1`: Wave 0–1 PoC spikes (`SP-01`, `SP-02`, `SP-03`, `SP-05`), Wave 1–2 orchestration reports, and decision records
- `spike/m0-wave2`: Wave 2 PoC spikes (`SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`) and `ADR-005`..`ADR-009` (`Proposed`)
- `spike/m0-wave3` *(Active Track A)*: `SP-08` Security Probe, minimal `gix` comparison Probe, and Wave 3 (`SP-06`, `SP-07`, `SP-12`, `SP-13`)

## Platform & Verification Status

| Area | Status | Notes |
|---|---|---|
| **M0 Wave 1 (`SP-01`, `SP-02`, `SP-03`, `SP-05`)** | **Conditionally Closed (Windows Scope)** | See [`DEC-002`](docs/decisions/DEC-002-wave1-conditional-closure.md); `CDX-006` tracked into `SP-04`/`SP-08`/M1; `POSIX` stubs unverified |
| **M0 Wave 2 (`SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`)** | **Wave 2 Disposition Recorded (`DEC-003`)** | [`DEC-003`](docs/decisions/DEC-003-wave2-conditional-closure.md): `SP-04`/`SP-09(Win)`/`SP-10`/`SP-11` Conditionally Accepted; **`SP-08` `REWORK_REQUIRED`**; `gix` probe queued |
| **M0 Wave 3–5 & M1 Implementation** | **Wave 3 Authorized / M1 Not Started** | Wave 3 (`SP-06`, `SP-07`, `SP-12`, `SP-13`) on separate branch; M1 (`apps/`, `crates/`, `packages/`) requires M0 completion & approval |
| **macOS & Cross-Device (`SP-01/02/04/05/08/09/12/14`)** | **`Blocked`** | Pending physical Apple Silicon / iPhone validation in Wave 4 ([runbook](docs/verification/macos-platform-repro.md)) |

---

## Contributing & Security

- Governance & PR workflow: [`CONTRIBUTING.md`](CONTRIBUTING.md) · [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md)
- License & Third-Party Notices: [`LICENSE`](LICENSE) *(Apache-2.0)* · [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)
- Vulnerability reporting & hygiene rules: [`SECURITY.md`](SECURITY.md) · [`Public Security Audit`](docs/verification/public-repo-security-audit.md)
