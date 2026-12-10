# Delivery roadmap
M0 validate first; M1–M11 incremental vertical slices. Security/persistence/performance from M1, not deferred to hardening. P0 complete M9, stable M11. Existing tools remain until replacement validated.
| Milestone | Scope | Gate |
|---|---|---|
| M0 | 14 spikes | integrated real-device evidence, ADR approval |
| M1 | runtime, DB/event, SDK, shell/tokens, policy, governor, CI | UI close survives, atomic persistence, restart, baseline |
| M2 | local bot, CLI, memory, composer, artifacts, input/approval | actual CLI, restored chat, failure handling |
| M3 | remote pairing, multi-client, mobile, minimum PTY remote | PC/Mac/phone, dedup, revoke, controller lease |
| M4 | workspace/worktree/docking/terminal/services | 4–8 panes, dirty protection, reboot recovery |
| M5 | workers/bus/MCP/workflow/routines | real delegation, bounded retry, no deadlock, pinned review |
| M6 | multi-repo Git/history/diff/watch/basic operations | 100k commits/50 repos, safe Git, restore selection |
| M7 | inspector/tree/search/docs/revision/basic graph | source evidence, incremental index, exact context |
| M8 | preview/capture/annotation/feedback/tests | coordinate accuracy, redaction, real test evidence |
| M9 | overview/inbox/settings/devices/backup | P0 coverage, effective settings, restore, deep links |
| M10 | hardening/security/recovery/performance | 24h/72h soak, critical/high resolved, actual device tests |
| M11 | personal stable installation/use | user acceptance, release evidence, limitations |
M5/M6 can parallel after M4; M7 after Git basics; M8 after M4/M5/M7. M3 Connected Bot Alpha first usable. P1/P2 not prebuilt.
## M0 spike plans
All Not Run. For each record exact version/OS/SHA, commands, fixtures, expected vs observed, raw evidence, constraints, alternative, verdict. No real production credentials in logs. Use disposable fixtures.
| ID | Procedure and acceptance |
|---|---|
| SP-01 | Launch independent runtime, close/reopen UI, restart runtime; verify lifecycle and process identity |
| SP-02 | Tauri shell on Windows/macOS, measure startup, native window/clipboard; verify platform capability |
| SP-03 | Test installed AGY/Codex/Claude CLI auth/headless/stream/PTY/resume/image/file/MCP/approval/live input/cancel/sandbox/usage; record each capability separately |
| SP-04 | Compare Herdr/PTY/ConPTY/xterm adapters, ANSI/TUI/resize/scrollback/reattach, multi-pane and remote lease |
| SP-05 | SQLite WAL atomic state/event, crash transaction, duplicate receipt, backup/restore and Korean search |
| SP-06 | IPC/HTTPS/WSS pairing/auth/cursor/revoke, direct/relay, retry same command, TLS trust |
| SP-07 | Real iOS/Android browser/PWA secure login, chat/upload/approval/reconnect, touch |
| SP-08 | Disposable isolation tests: outside worktree, symlink, secret, subprocess, network, approval replay; restrict unsupported unattended execution |
| SP-09 | Dockview split/resize/restore, native WebView overlay/capture/focus on each OS; fallback |
| SP-10 | Native Git fixture 100k commits/50 repos, worktree/dirty protection, graph/diff/cache/fetch |
| SP-11 | Preview fixture, responsive capture, annotation transform/redaction, actual Playwright report |
| SP-12 | Release build idle/startup/latency/memory accounting, comparable workloads, raw baseline |
| SP-13 | Kill runtime/network, reboot, recover chat/partial stream/leases; no blind replay, CLI resume only supported |
| SP-14 | Company PC bot→worker→UI close→Mac/phone same conversation→image upload→approval→remote terminal→disconnect/reconnect→restart; revoke unauthorized device |
Verdicts Validated/Validated with Constraints/Alternative Required/Blocked/Not Tested. ADRs remain proposed until approved. No M1 before required M0 gates.
## Workflow
main stable, develop integration, spike/*, feat/*, fix/*, docs/*, release/* when needed. Task worktree; reviewer/verifier separate pinned SHA, no implementation changes. Task contract ID/milestone/requirements/dependencies/scope/out-of-scope/constraints/acceptance/evidence/status. Ready: approved requirements, criteria, ADR/interface, dependencies, scope, security/perf/data constraints, verification plan. Done: actual implementation, build/lint/type/unit/integration/contract, Codex review, Claude independent verification, criteria passed, no blocking finding, evidence/revision/limitations. Planned→Ready→Implementing→Reviewing/Verifying→Gate→Accepted→Merged; rework new SHA. Critical/high block; medium fix or explicit exception; low backlog allowed. Finding ID/source/SHA/severity/category/requirement/location/expected/observed/evidence/status, distinguish risk vs reproduced. Three repeated reworks trigger design review. Changed candidate or merge conflict invalidates affected evidence. CI static/build/tests/security/E2E/review; real authenticated CLI and benchmarks on trusted devices, no credentials in generic CI. Development/Alpha/Beta/RC/Stable, 0.x.y initial. Updates idle runtime, compatible UI independently, backup/migration/protocol checks, signature failure blocks.
