# Skiff — Current Approved Task Scope

## Current Status: Track A (`SP-13` R5 `ef1e1e9`) & Track B (`SP-14` R4 `022fe51`) Single-Pass Closures Completed (`REWORK_REQUIRED`); Physical Hardware Awaits Execution / Micro-Patch Approval

### Completed Scope
1. **Wave 3 Conditional Acceptance & Governance (`DEC-004`)**:
   - Conditionally accepted `SP-06`, `SP-07` (Desktop Emulation only), `SP-12`, `SP-08-security-probe`, `SP-10-gix-probe` on `f9d06f8c1f50bee1f4830b4b714e263e46a0d945`.
   - Designated **`gix` + Git CLI Hybrid Engine** as provisional primary Git candidate (`uluru` `MPL-2.0` attribution in `THIRD_PARTY_NOTICES.md`; `ADR-008` `Proposed` until Wave 5; Wave 2 `git2` benchmarks preserved).
   - Retained formal `SP-08` `REWORK_REQUIRED`, real-agent `L2`/`L3` `Not Verified`, unattended `Autonomous`/`Custom` `Denied`.
2. **Track A — `SP-13` Focused Closure R5 (`spike/m0-wave3` @ `ef1e1e95c698bcad230c217608b7c1c6e1ce9ec9`)**:
   - Added empirical 3,500-row (~14MB) + uncheckpointed WAL hot-journal hook invariants (`remaining > 0`, `SQLITE_HOT_JOURNAL_MAGIC`, target SHA mutation), replaced `libc::__errno_location()` with `std::io::Error::last_os_error().raw_os_error()`, enforced `..` path guard & absent-target orphan `-wal` fail-closed check (`3/3` Release pass, `0` warnings, `0` temp leaks).
   - Claude R5: `PASS_WITH_CONSTRAINTS` (`0` Blocking; independent `sp13_worker` Experiments A/B/C verified orphan `-wal` rejection & hot-journal byte-exact rollback); Codex R5: `REWORK_REQUIRED` (`CDX-W3R5-001` `has_root()` Windows path bypass, `CDX-W3R5-002` post-kill target SHA check in test). Stopped at single-pass cap ([`wave3-r5-ef1e1e9/SUMMARY.md`](.orchestration/reports/wave3-r5-ef1e1e9/SUMMARY.md)).
3. **Track B — `SP-14` Focused Closure R4 (`spike/m0-wave4` @ `022fe513a4a805619f986d7136d1262be74ef8e5`)**:
   - Fixed `run-macbook-wave4.sh` heredoc stdin bug via standalone UTF-8 `sanitize_log.py` + `test-kit-sanitizer.sh` (`SP14_KIT_SANITIZER_ALL_PASS`), upgraded `start-windows-host.ps1` w/ TCP port guard & healthcheck, added bounded `WS_OUTBOUND_QUEUE_CAP = 64` + `BlockingTestSink` (`Arc<Notify>`, zero sleeps) + real TCP/WSS flood test (`257` healthy msgs, `ws_queue_overflow_drops: 1`), `lease_changed` `None` assertion, and single `1500ms` shutdown deadline (`4/4` Release pass, `0` warnings, `0` temp leaks).
   - Both verifiers closed `CDX-W4R3-001`/`003`/`CLD-W4R3-001`/`004`, but returned Blocking findings on R4 additions: `CDX-W4R4-002`/`CLD-W4R4-001` (`> 64` backlog replay `try_send` overflow), `CDX-W4R4-001` (`!borrow()` watch guard race), and `CDX-W4R4-003`/`004` (`start-windows-host.ps1` caller `-DataDir` deletion & spaces in args). Stopped at single-pass cap ([`wave4-r4-022fe51/SUMMARY.md`](.orchestration/reports/wave4-r4-022fe51/SUMMARY.md)).

### Hard Boundaries Still In Effect
- Do NOT auto-patch `SP-13` or `SP-14` again without explicit user approval (single-pass cap reached).
- When running `start-windows-host.ps1` on `022fe51`, do NOT pass an existing directory or path with spaces to `-DataDir` until `CDX-W4R4-003`/`004` is fixed.
- Do NOT claim MacBook, physical iPhone, or Tailscale Direct/DERP cleared while hardware tests remain `Blocked`.
- Do NOT activate Tailscale Public Funnel, merge `spikes/*` into `main`/`develop`, use `--force` push, start Wave 5, lock ADRs (`ADR-001`..`ADR-014`), or start M1 (`apps/`, `crates/`, `packages/`).
