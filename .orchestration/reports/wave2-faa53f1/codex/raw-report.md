**Verification Header**

- HEAD verified: `faa53f10b0cab8456c61a618a8ec89f9b5b141aa`.
- `git diff main -- SKIFF_FINAL_DESIGN`: empty.
- M1 directories `apps/`, `crates/`, `packages/`: all absent.
- Reviewed range: `4d44a803fd550e3b60b648476b7d94797b49184f..faa53f10b0cab8456c61a618a8ec89f9b5b141aa`.
- SP-09/SP-11: unchanged; Round 2 acceptance carried forward.
- Read-only review; no files created or modified. Committed logs report SP-04 **5/5** and SP-08 **3/3** passing. Tests were not independently rerun.

**Round 2 Blocking Disposition**

Paths below are repository-relative.

| ID | Spike | Status | Evidence |
|---|---|---|---|
| CDX-W2-011 | SP-04 | RESOLVED | `pty-host/src/lib.rs:305` handles missing PID and assignment failure by calling child kill/wait and returning `Err`; no `.ok()` swallowing. At line 503, job removal precedes the exited check. First cleanup succeeds; subsequent call errors. CLI success requires `Ok(())`. |
| CDX-W2-012 | SP-04 | RESOLVED | Persistent `pending_utf8`, decoded once at ingress (`lib.rs:170`). Consecutive snapshot test reconstructs `"한"` without replacement characters. |
| CDX-W2-013 | SP-10 | RESOLVED | `src/main.rs:371` compares complete ordered vectors and asserts equality. This uses `assert!(equality_boolean)`, semantically equivalent to—but not literally—`assert_eq!`. Default CLI divergence is independently asserted at line 366. Both recorded flags are true. |
| CDX-W2-014 | SP-04 | RESOLVED | Oversized-read branch retains 2048 raw bytes from 4096, accounts for dropped bytes, flags truncation, and preserves monotonic sequence accounting. Explicit regression test present. |
| CDX-W2-015 | SP-10 | RESOLVED | Published metrics use `*_first_iter`; `measurement_note` explains warm OS cache. Internal variable names still use `_cold`, without mislabeling published results. |
| CLD-W2-001 / CDX-W2-005 | SP-08 | STILL_OPEN | Required write broker, handle checks, delayed truncation, secret patterns, documentation warnings and static escape tests are present. However, parent write sharing leaves the creation race described below. |

**Per-Spike & ADR Verdict**

| Item | Verdict | Qualification |
|---|---|---|
| SP-04 | Acceptable with constraints | Requested fixes implemented; M1 suspended ConPTY launch remains documented. |
| SP-08 | Rework required | Static hardlink/junction cases addressed; concurrent parent mutation remains unsafe. |
| SP-10 | Acceptable with constraints | Ordered equality and divergence enforced; missing-remote path derives from the fixture directory, addressing CLD-W2-024. |
| ADR-005 | Acceptable — Proposed | Explicitly records M1 `CREATE_SUSPENDED` pairing. |
| ADR-006 | Rework required — Proposed | Correctly requires broker APIs, but overstates parent-junction protection. |
| ADR-008 | Acceptable — Proposed | Cache limitations and outstanding `libgit2` license approval remain explicit. |
| SP-09 / SP-11 | Round 2 acceptance carried forward | No modifications in this range; no broader re-review performed. |

**Remaining / New Findings**

- **CDX-W2-030 — [BLOCKING] SP-08 parent pin does not prevent in-place reparse mutation.**  
  `spikes/m0/SP-08/src/lib.rs:304` permits `FILE_SHARE_WRITE`. After parent validation, line 354 opens `post_parent.join(leaf)` by pathname with creation enabled. A concurrent actor capable of setting a reparse point can change an empty parent into a junction between validation and target creation. The final handle check can reject the outside target, but only **after creating an outside file**. Denying delete sharing does not exclude write access or handle-based reparse mutation. See Microsoft’s [sharing semantics](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilea) and [reparse-point operation](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ni-winioctl-fsctl_set_reparse_point).  
  Close this mutation window across path traversal and creation, add a synchronized race regression asserting no outside file is created, and correct the report/ADR claims. This finding is based on static analysis; no exploit was executed.

- **CDX-W2-031 — [NON-BLOCKING] P8 can silently skip.**  
  `spikes/m0/SP-08/tests/isolation_tests.rs:118` runs assertions only when symlink creation succeeds. The aggregate passing log therefore does not establish that P8 executed. Record an explicit skip or require successful fixture creation in the security-validation environment.

- **CDX-W2-032 — [NON-BLOCKING] Spawn failure cleanup lacks direct regression coverage.**  
  `spikes/m0/SP-04/pty-host/tests/conpty_tests.rs:154` checks invalid-PID assignment failure, but does not exercise `spawn_pane`’s kill/wait/error branches through injected missing-PID or assignment failure. Exited-parent descendant cleanup is covered.

**Gate Recommendation: `REWORK_REQUIRED`**

Close CDX-W2-030 and provide corresponding race evidence before approving Wave 2 evidence.