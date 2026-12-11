# Skiff

**Agentic Development Environment**

A lightweight, local-first, conversation-driven development environment for humans and AI agents.

> **Current Stage**: **M0 Technical Validation**
> **Product Implementation**: **Not Started** (`apps/`, `crates/`, `packages/` do not exist yet)
> **Release Status**: **Pre-alpha / Research & Development**
> **License**: [`Apache-2.0`](LICENSE) *(Candidate — pending maintainer final approval)*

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
- **Live M0 Status & Finding Register**: [`.orchestration/STATUS.md`](.orchestration/STATUS.md) · [`.orchestration/FINDING_REGISTER.md`](.orchestration/FINDING_REGISTER.md)

## Platform & Verification Status

| Area | Status | Notes |
|---|---|---|
| **M0 Wave 1 (`SP-01`, `SP-02`, `SP-03`, `SP-05`)** | **Conditionally Closed (Windows Scope)** | See [`DEC-002`](docs/decisions/DEC-002-wave1-conditional-closure.md); `CDX-006` tracked into `SP-04`/`SP-08`/M1; `POSIX` stubs unverified |
| **M0 Wave 2 (`SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`)** | **Round 3 Complete (Decision Gate)** | Candidate `faa53f10`: Claude `PASS_WITH_CONSTRAINTS` (`0` blocking); Codex `Acceptable` on `SP-04/09/10/11`, `CDX-W2-030` open on `SP-08` |
| **M0 Wave 3–5 & M1 Implementation** | **Not Started** | Requires prior M0 gate closure & explicit approval |
| **macOS & Cross-Device (`SP-02`, `SP-09`, `SP-12`, `SP-14`)** | **`Blocked`** | Pending physical Apple Silicon / mobile validation ([runbook](docs/verification/macos-platform-repro.md)) |

---

## Contributing & Security

- Governance & PR workflow: [`CONTRIBUTING.md`](CONTRIBUTING.md) · [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md)
- Vulnerability reporting & hygiene rules: [`SECURITY.md`](SECURITY.md)
