# Skiff M0 macOS Platform Closure — Round 2 독립 검증 보고

## 1. Verdict

**`FAIL_BLOCKING_FOUND`**

- Windows 실행은 전부 통과했습니다(실패 0, 컴파일러 경고 0).
- 그러나 `CDX-MAC-002`의 POSIX 쪽 수정이 불완전합니다. 대화형 셸의 백그라운드 작업이 프로세스 그룹 종료에서 빠집니다(`CLD-MAC-001`, Blocking).
- 근거는 코드 검토와 WSL Linux 모델 재현입니다. macOS에서 실제로 실패하는지는 **`Blocked / Pending Physical MacBook`** 입니다.
- macOS 런타임 실행은 어떤 항목도 통과로 주장하지 않습니다.

## 2. Executed Command Matrix

환경: Windows 11, `cargo 1.100.1`, `pnpm 10.33.0`, `node v24.13.0`, `CARGO_TARGET_DIR=<TEMP>\skiff-mac-target`, Cargo는 순차 실행.

| # | 워크트리 | 명령 | 결과 | passed / failed / ignored | 경고 |
|---|---|---|---|---|---|
| 1 | `w1` `SP-02` | `pnpm install --frozen-lockfile && pnpm build` | PASS | 해당 없음 | `pnpm ignored-builds`: None |
| 2 | `w2` `SP-09` | `pnpm install --frozen-lockfile && pnpm build` | PASS | 해당 없음 | `pnpm ignored-builds`: None |
| 3 | `w1` `SP-01` | `cargo test --release` | PASS | 8 / 0 / 0 | 0 |
| 4 | `w1` `SP-05` | `cargo test --release` | PASS | 12 / 0 / 0 | 0 |
| 5 | `w3` `SP-13` | `cargo test --release` | PASS | 5 / 0 / 0 | 0 |
| 6 | `w2` `SP-04/pty-host` | `cargo test --release` (3회) | PASS ×3 | 6 / 0 / 0 | 0 |
| 7 | `w3` `SP-12` | `cargo run --release --manifest-path spikes/m0/SP-12/Cargo.toml -- --soak-secs 3` | PASS (exit 0) | 해당 없음 | 0 |
| 8 | `w4` `SP-14` | `cargo test --release` | PASS | 5 / 0 / 0 | 0 |
| 9 | `w4` | `bash spikes/m0/SP-14/kit/test-kit-sanitizer.sh` | PASS | Section 1–7, `SP14_KIT_SANITIZER_ALL_PASS` | 없음 |
| 10 | `w4` | `git cat-file blob b76bea1…:spikes/m0/SP-14/kit/run-macbook-wave4.sh` | PASS | CR 0개, LF 631개 | 없음 |
| 11 | WSL Ubuntu (보조) | 프로세스 그룹 종료 순서 모델(`python3`, pty) | 결함 재현 | 아래 `CLD-MAC-001` | 없음 |

세부 확인:
- **pnpm**: 두 `pnpm-workspace.yaml` 모두 `allowBuilds`에 `esbuild: true`만 있고, `pnpm-lock.yaml` diff는 없습니다.
- **SP-04**: `manager_drop_terminates_live_shell_and_grandchild` 포함 6개가 3회 모두 통과했습니다.
- **SP-12 JSON**:
  - `platform_metric_basis: "windows_working_set_and_private_bytes"`
  - `initial_targets_unchanged`: 50 / 200 / 1500 / 500
  - `pty_children_sampled: 4`, `pty_children_verified_alive: 4`, `pty_child_sampling_errors: []`
  - `resident_size_mb`, `phys_footprint_mb` 필드는 출력에 없습니다.
- **kit 실행 환경**: Git Bash에서 돌렸고, 워크트리 체크아웃은 `core.autocrlf=true` 때문에 CRLF였습니다. bash 3.2 실행이 아닙니다.

Scope & Privacy 감사 (4개 HEAD + `669259a`, `5b43a41`, `9ed5f6d`, `acc8440`의 패치 전문과 커밋 메시지):
- **SP-08**: 네 Wave 범위 모두 `SP-08` 경로 변경 0건입니다.
- **`CLD-W3R6-001`**: `SP-13` diff는 lock 코드와 경합 테스트만 건드렸습니다. absent-target 분기는 그대로이고 `absent_target_orphan_wal_rejected_without_touching_wal`도 통과합니다. 수정됐다는 주장도 없으므로 OPEN 유지입니다.
- **유출**: Tailscale CGNAT IP 0, `.ts.net` 0, `Users` 경로 0, 로컬 사용자명 0입니다.
  - IP 매치 2건은 `127.0.0.1` 루프백입니다.
  - 64-hex 매치 2건은 `Cargo.lock` 체크섬과 테스트용 all-zero pin입니다.
  - pairing code는 `<PAIRING_CODE>` 플레이스홀더와 `dummy-code`뿐입니다.
- **커밋 author**: 계정명이 들어 있지만 기존 git 메타데이터이고 패치 내용은 아닙니다.

임시 상태:
- **제가 만든 것**: `<TEMP>\skiff-r2-claude-logs`, 기준선 파일, `node_modules`/`dist` 4개는 모두 삭제했습니다. 네 워크트리는 HEAD 그대로이고 `git status --ignored`가 비어 있습니다.
- **제가 바꾼 것(복구 불가)**: kit 자체 테스트가 기존 `<TEMP>\skiff-wave4-macbook-results\latest.txt`를 덮어썼습니다. 지금은 삭제된 mktemp 경로를 가리킵니다(`CLD-MAC-004`).
- **출처 미확인**: 0바이트 GUID `.tmp` 파일이 18개 늘었습니다. 같은 이름 형식의 기존 파일도 실행 중에 사라지고 있어 다른 프로세스 것으로 보고 건드리지 않았습니다.
- **기존 상태(삭제 안 함)**: `skiff-mac-target`, `skiff_sp04_drop_win_27012`, `skiff_sp01_unit`. 마지막 것은 `SP-01` 테스트가 고정 이름으로 다시 씁니다.
- **`sp14_host.exe`**: PID 24876, 포트 8443, `skiff-w4r4-cargo-target`에서 실행 중이며 검증 전후 그대로 살아 있습니다.
- **WSL**: 남은 `sleep` 프로세스 0개입니다.

## 3. Round 1 Remediation & Boundary Table

이 PC에는 `x86_64-pc-windows-msvc` 타깃만 있습니다. `#[cfg(unix)]`와 `#[cfg(target_os = "macos")]` 코드는 컴파일도 타입 체크도 되지 않았고, 유닉스 전용 테스트는 하나도 실행되지 않았습니다. 아래의 `[Static/Code Inspected]`는 "읽었다"는 뜻입니다.

| ID | 수정 상태 | 검증 수준 |
|---|---|---|
| `CDX-MAC-001` DB leaf symlink | 수정됨. `DbWriteLock::acquire`가 `symlink_metadata`로 leaf symlink(dangling 포함)를 lock 경로 계산과 SQLite open 전에 거부 | `[Static/Code Inspected]`, 테스트는 `#[cfg(unix)]`. macOS는 `[Blocked / Pending Physical MacBook]` |
| `CDX-MAC-002` manager drop 정리 | Windows는 수정됨. POSIX는 **불완전** (`CLD-MAC-001`) | Windows `[Windows Executed]` 3회. POSIX `[Static/Code Inspected]` + Linux WSL 모델. macOS `[Blocked / Pending Physical MacBook]` |
| `CDX-MAC-003` `ESRCH` fail-open | 수정됨. `getpgid < 0`이면 무조건 `Err`, `spawn_pane`은 child를 kill하고 실패 | `[Static/Code Inspected]`, dead-PID 테스트는 `posix_pty_tests` 안. macOS `[Blocked / Pending Physical MacBook]` |
| `CDX-MAC-004` child 샘플링 오류 | 수정됨. sampler가 `Result` 반환, 불완전하면 합계가 `None`이고 `exit(1)` | 정상 경로 `[Windows Executed]`. 오류 경로와 macOS sampler는 `[Static/Code Inspected]`. macOS `[Blocked / Pending Physical MacBook]` |
| `CDX-MAC-005` `--dry-run` live probe | 수정됨. 테스트는 guard를 빼면 JSON 파일이 생겨 실패하는 구조 | `[Windows Executed]` (Git Bash). macOS bash 3.2는 `[Blocked / Pending Physical MacBook]` |
| `CDX-MAC-006` `ENV_FAIL` 재실행 | 수정됨 | `[Windows Executed]` (Git Bash). macOS는 위와 같음 |
| `CDX-MAC-007` SHA 바인딩 | 수정됨. 캡처한 SHA로 worktree 생성 후 HEAD 대조, `SP-12`의 `REPO_ROOT` 폴백 제거 | `[Static/Code Inspected]`만. kit 테스트가 없고 dry-run은 worktree를 만들지 않음 |
| `CDX-MAC-008` `OUT_DIR` 덮어쓰기 | 수정됨. 마커 파일 3종 중 하나가 있으면 `run-*`로 중첩 | `[Windows Executed]` (Git Bash). macOS는 위와 같음 |
| `CDX-MAC-009` lock `0o600`/symlink | `SP-05`, `SP-13`은 수정됨(`O_NOFOLLOW` + fd 기준 `fchmod`, 결과 검사). `SP-01`은 미적용 (`CLD-MAC-002`) | `[Static/Code Inspected]`, 테스트는 `#[cfg(unix)]`. macOS `[Blocked / Pending Physical MacBook]` |

그 밖의 정적 확인 (모두 `[Static/Code Inspected]`):
- **`proc_pidinfo(PROC_PIDTBSDINFO)`** (`SP-01`, `SP-13`): 반환값을 `size_of::<proc_bsdinfo>()`와 비교하고 `SZOMB`는 죽은 것으로 처리합니다. `SP-13`은 알 수 없는 errno에서 `Indeterminate`로 fail-closed합니다.
- **`flock`**: `LOCK_EX | LOCK_NB`를 쓰고 fd를 guard가 보유하며, 프로세스 내 레지스트리와 canonical parent를 함께 씁니다.
- **`SP-13` 경합 테스트**: 고정 sleep 대신 8초 deadline 폴링이며 Windows에서 통과했습니다.
- **`SP-12` macOS sampler**: `proc_pid_rusage(RUSAGE_INFO_V4)` + `mach_timebase_info`, `Result` 반환입니다.
- **`SP-04`**: `Drop for PtyHostManager`는 reader 스레드를 기다리지 않습니다. `#[cfg(unix)] mod posix_pty_tests`에 테스트 5개가 있습니다.

잔여 경계는 그대로입니다: `SP-08`은 `REWORK_REQUIRED`, `CLD-W3R6-001`은 OPEN, ADR은 `Proposed`입니다.

## 4. Findings

**Blocking 1건, Non-Blocking 4건.**

### `CLD-MAC-001` — Blocking (Core Capability Failure)

**위치**: `w2/spikes/m0/SP-04/pty-host/src/lib.rs:243-320` (`PosixProcessGroup`), `tests/conpty_tests.rs:492` (`posix_manager_drop_terminates_live_shell_and_grandchild`)

**문제**: `terminate_all`은 셸의 프로세스 그룹에만 `kill(-pgid)`를 보냅니다. PTY에 붙은 대화형 셸은 job control이 켜져 있어 백그라운드 작업마다 별도 프로세스 그룹을 만듭니다. 그래서 `kill_pane`과 `Drop` 모두 그 작업을 놓칩니다.

**영향**:
- PTY 호스트의 주 용도가 대화형 셸이므로 실제 사용에서 손자 프로세스가 남습니다. Windows Job Object와 격리 수준이 다릅니다.
- Round 2에서 추가한 POSIX 테스트가 정확히 이 형태입니다(`spawn_pane("/bin/sh", &[])` 후 `sleep 30 &` 입력). MacBook에서 실패할 것으로 예측합니다.
- Round 1 테스트는 비대화형 `sh -c`라서 이 문제를 피합니다.

**재현** (WSL Ubuntu, 같은 종료 순서를 pty로 모델링):

| 케이스 | `$-` | 손자가 셸 그룹 소속 | 3초 뒤 손자 생존 |
|---|---|---|---|
| 대화형 dash (R2 테스트와 같은 형태) | `smi` | 아니오 | **생존** |
| 대화형 `bash --posix` | `himBHs` | 아니오 | **생존** |
| 대조: 대화형 dash + `set +m` | `si` | 예 | 종료 |
| 대조: 대화형 `bash --posix` + `set +m` | `hiBHs` | 예 | 종료 |
| 대조: 비대화형 `sh -c` (R1 테스트 형태) | (없음) | 예 | 종료 |

**한계**: Linux 모델이고 bash 5 계열입니다. macOS `/bin/sh`(bash 3.2 posix 모드)에서의 확인은 `Blocked / Pending Physical MacBook`입니다.

**수정 방향**: 세션 단위로 종료 대상을 잡아야 합니다. 예를 들어 같은 sid의 프로세스를 열거해 종료하거나, 손자 프로세스 그룹까지 추적합니다. 테스트는 대화형과 `sh -c` 두 형태를 모두 유지합니다.

### `CLD-MAC-002` — Non-Blocking (Product Hardening)

**위치**: `w1/spikes/m0/SP-01/src/lib.rs`, `ExclusiveRuntimeLock::try_acquire`

`SP-01`의 `.exclusivelock`에는 `CDX-MAC-009` 수정이 적용되지 않았습니다. `O_NOFOLLOW` 없이 열고, 권한은 경로 기준 `set_permissions`로 설정하며(심볼릭 링크를 따라감) 결과를 `let _ =`로 버립니다. 체크리스트의 `O_NOFOLLOW`·`fchmod 0o600` 항목은 `SP-05`, `SP-13`에서만 확인됩니다.

### `CLD-MAC-003` — Non-Blocking (Invalid Technical Evidence)

**위치**: `w4/spikes/m0/SP-14/kit/test-kit-sanitizer.sh` Section 7

`CDX-MAC-007`(SHA 바인딩)을 검증하는 테스트가 없습니다. `resolve_sha_tree`의 HEAD 대조와 로컬/원격 선택 로직은 어떤 자동 검사로도 실행되지 않습니다.

### `CLD-MAC-004` — Non-Blocking (Invalid Technical Evidence)

**위치**: `w4/spikes/m0/SP-14/kit/run-macbook-wave4.sh:128`

`latest.txt`를 기본 `OUT_BASE`에 무조건 씁니다. `--dry-run`, `--prereqs-only`, 명시적 `OUT_DIR`일 때도 마찬가지입니다. 그래서 kit 자체 테스트를 돌리면 실제 실행의 포인터가 삭제된 임시 경로로 바뀝니다(이번 검증에서 실제 발생). `--failed-only`는 `latest.txt`를 읽지 않고 `run-*`를 mtime으로 찾으므로 재실행 선택에는 영향이 없습니다.

### `CLD-MAC-005` — Non-Blocking (Product Hardening)

**위치**: `w4` 저장소 루트, `run-macbook-wave4.sh:33,345`

- `.gitattributes`가 없어 `*.sh`의 LF가 클라이언트 설정에 달려 있습니다. blob은 LF지만 `core.autocrlf=true` 체크아웃은 CRLF가 됩니다. macOS 기본값에서는 문제없으나 고정해 두는 편이 안전합니다.
- `set -u` 아래 `"${_parts[@]}"`, `"${SPIKE_FILTERS[@]}"`는 배열이 비면 bash 3.2에서 unbound 오류가 납니다(`--spike ""`, `--spike ","` 같은 입력에서만).