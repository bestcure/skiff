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
- **Git-native Workspace**: Multi-repo overview, worktree isolation, dirty worktree protection, and hybrid native/CLI Git operations (`gix` + `git` CLI primary candidate per [`DEC-004`](docs/decisions/DEC-004-wave3-disposition.md)).
- **Review-first Project Inspector**: Read-only code/tree inspection, pinned commit SHAs, and distinction between verified evidence, declared docs, and inferred claims.
- **Integrated Visual Review**: Side-by-side conversation + preview, DPR/scroll-accurate pixel annotations, destructive screenshot redaction, and real Playwright reporting.
- **Cross-device Control**: Direct host-to-client pairing over Tailscale/LAN (`observe` vs single `control` terminal lease) with device revocation and snapshot resync.
- **Lightweight Runtime**: Idle-first resource governance, explicit hardware/OS enforcement levels (`L0–L3`), and zero mandatory API keys (reusing existing authenticated CLIs).

*Features above are **Planned** (M1–M11 roadmap in [`03-delivery.md`](SKIFF_FINAL_DESIGN/docs/03-delivery.md)); current repository artifacts under `spikes/m0/` are **Experimental** M0 technical validation prototypes only.*

---

## Design & Architecture Baseline

- **Normative Specification (Single Source of Truth)**: [`SKIFF_FINAL_DESIGN/`](SKIFF_FINAL_DESIGN/)
- **Visual System**: Lavender Dark Material-inspired palette & compact developer typography ([`01-product-ux.md`](SKIFF_FINAL_DESIGN/docs/01-product-ux.md))
- **Proposed ADRs (Pending M0 Completion & Approval)**: `ADR-001`..`ADR-014` on respective spike branches — all **`Proposed`**, none locked
- **Live M0 Status Entrypoint (Default Branch)**: [`.orchestration/STATUS.md`](.orchestration/STATUS.md) · [`.orchestration/FINDING_REGISTER.md`](.orchestration/FINDING_REGISTER.md) · [`.orchestration/WORKFLOW.md`](.orchestration/WORKFLOW.md)

## Repository Branch Layout

- `main`: Clean baseline, normative text specification ([`SKIFF_FINAL_DESIGN/`](SKIFF_FINAL_DESIGN/)), license/governance docs, decision records (`DEC-001`..`DEC-004`), and live orchestration status entrypoint ([`.orchestration/STATUS.md`](.orchestration/STATUS.md))
- `develop`: Integration branch aligned with `main`
- `spike/m0-wave1`: Wave 0–1 PoC spikes (`SP-01`, `SP-02`, `SP-03`, `SP-05`) and archived orchestration reports
- `spike/m0-wave2`: Wave 2 PoC spikes (`SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`) and `ADR-005`..`ADR-009` (`Proposed`)
- `spike/m0-wave3`: `SP-08` Security Probe, minimal `gix` comparison Probe, Wave 3 (`SP-06`, `SP-07`, `SP-12`, `SP-13` R6) and `ADR-010`..`ADR-013` (`Proposed`)
- `spike/m0-wave4`: `SP-14` Cross-Device Windows harness (R5 Option A remediation), MacBook/iPhone verification automation kit (`spikes/m0/SP-14/kit/`), and `ADR-014` (`Proposed`)

## Platform & Verification Status

| Area | Status | Notes |
|---|---|---|
| **M0 Wave 1 (`SP-01`, `SP-02`, `SP-03`, `SP-05`)** | **Conditionally Closed (Win) / macOS Remediated (`2d5a5fb`)** | See [`DEC-002`](docs/decisions/DEC-002-wave1-conditional-closure.md); macOS `proc_pidinfo`/`flock`/`O_NOFOLLOW`/`fchmod`/`allowBuilds` implemented (`2d5a5fb`, Tree = verified `c99446f`), **`Awaiting Physical MacBook Re-execution`** |
| **M0 Wave 2 (`SP-04`, `SP-08`, `SP-09`, `SP-10`, `SP-11`)** | **Conditionally Accepted (Win) except `SP-08` / macOS Remediated (`33d7ecc`)** | [`DEC-003`](docs/decisions/DEC-003-wave2-conditional-closure.md): `SP-08` stays **`REWORK_REQUIRED`** (`L2`/`L3` `Not Verified`); `SP-04` session-wide POSIX PTY & `SP-09` `allowBuilds` (`33d7ecc`, Tree = verified `88c2390`), **`Awaiting Physical MacBook Re-execution`** |
| **M0 Wave 3 (`SP-06`, `SP-07` Emul, `SP-12`, Probes, `SP-13`)** | **Wave 3 Conditionally Accepted / `SP-13` `REWORK_REQUIRED` (`9b3aaad`)** | [`DEC-004`](docs/decisions/DEC-004-wave3-disposition.md): `gix` + CLI primary candidate; `CLD-W3R6-001` orphan `-journal` remains **OPEN**; `SP-12` `RUSAGE_INFO_V4` & `SP-13` macOS (`9b3aaad`, Tree = verified `5cc6e61`), **`Awaiting Physical MacBook Re-execution`** |
| **M0 Wave 4 (`SP-14` Kit R3 `49d041e`, MacBook, iPhone, Tailscale)** | **`PASS_WITH_CONSTRAINTS` (Kit/Closure R3) / `CDX-W4R5-001` Open / Hardware `Blocked`** | Codex R3 & Claude R3 both **`PASS_WITH_CONSTRAINTS`** (`0` new Blocking; [`macos-closure-r3-ac93713`](.orchestration/reports/macos-closure-r3-ac93713/SUMMARY.md), Tree = verified `ac93713`); `CDX-W4R5-001` broadcast ordering preserved; selective rerun ready (`--spike sp01,sp02,sp04,sp05,sp09,sp12,sp13`); see [`STATUS.md`](.orchestration/STATUS.md) & [report](docs/verification/macos-physical-verification-report.md) |

---

## Contributing & Security

- Governance & PR workflow: [`CONTRIBUTING.md`](CONTRIBUTING.md) · [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md)
- License & Third-Party Notices: [`LICENSE`](LICENSE) *(Apache-2.0)* · [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)
- Vulnerability reporting & hygiene rules: [`SECURITY.md`](SECURITY.md) · [`Public Security Audit`](docs/verification/public-repo-security-audit.md)
