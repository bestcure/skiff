# DEC-001: Skiff M0 Baseline & Approved Decisions

- **Status**: Approved (2026-12-10)
- **Single Source of Truth**: `SKIFF_FINAL_DESIGN/` (preserved unmodified)
- **Repository Root**: `<REPO_ROOT>`

## 1. Baseline Principles
- Start Skiff as a fresh baseline at `<REPO_ROOT>` with Git initialized (`main` / `develop` / `spike/*`).
- `SKIFF_FINAL_DESIGN/` is the Single Source of Truth and must not be overwritten or arbitrarily scope-reduced.
- Do not create empty M1 monorepo scaffolding (`apps/`, `crates/`, `packages/`) during M0. All spike code lives under `spikes/m0/SP-XX/`.
- All technology candidates remain hypotheses pending M0 evidence and ADR approval (`Proposed` until approved).

## 2. Resolved Open Decisions (`docs/05-open-decisions.md`)

### 2.1 Retention Policy
- **Conversation, Bot Memory, Task, Review, Audit**: Retained until explicit user deletion.
- **Referenced Artifacts**: Protected from automatic deletion.
- **Unreferenced Generic Artifacts**: 30 days.
- **Unreferenced Temporary Screenshots**: 90 days.
- **Terminal Scrollback & Agent Raw Logs**: 30 days.
- **Service Logs**: 7 days.
- **Domain Event Log**: 90 days (snapshot-based client resync must remain possible after event pruning).
- **Cache**: LRU eviction.
- **Automatic Backups**: Keep last 7.
- **Storage Soft Limit**: 20 GB (user-configurable). Never auto-delete core data on overflow.

### 2.2 Permission Profiles & Enforcement Separation
- Profiles: `Read-only`, `Balanced` (Default), `Autonomous`, `Custom`.
- Permission profiles are decoupled from actual `L0–L3` OS/CLI enforcement levels.
- Unattended autonomous execution is restricted by default wherever real isolation is unverified.

### 2.3 Specification Baseline
- Use the delivered `SKIFF_FINAL_DESIGN/` package as the active specification baseline.
- Original Work ZIP reconciliation is not a prerequisite blocker; any discovered omissions or conflicts must be recorded and escalated for user decision.

## 3. UI/UX Mockup Conflict Resolutions
Where `SKIFF_FINAL_DESIGN/references/` mockups diverge from `SKIFF_FINAL_DESIGN/docs/01-product-ux.md`, the normative specification wins:
1. Global Navigation Rail has **exactly 6 destinations** (`Overview`, `Bots`, `Workspaces`, `Git`, `Inbox`, `Settings`).
2. Conversation alignment: **User right-aligned lavender bubble/avatar**, **Agent left-aligned open body/avatar**.
3. **Single Main Room per Bot** (`Conversation / Tasks / Memory / Settings`), not multi-session chat lists.
4. **No fabricated progress percentages or fake tool events**.
5. Overview is **Needs Attention first**.
6. Visual Review defaults to **Conversation left / Browser right**.
7. **Skiff** branding and strict P0/P1/P2 scope boundaries using a shared Conversation Renderer and Design System.

## 4. Verification Governance
- AGY implements and executes spikes/PoCs.
- Codex independently reviews code, architecture, security, and performance on the pinned candidate SHA.
- Claude Code independently executes verification (CLI, devices, failure/recovery, security, benchmarks) on the pinned candidate SHA.
- M1 begins only after M0 independent verification and explicit user ADR approval.
