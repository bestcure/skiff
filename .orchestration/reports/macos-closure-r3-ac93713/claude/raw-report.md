# Skiff M0 macOS Platform Closure — Round 3 독립 검증 보고

## 1. Verdict

**`PASS_WITH_CONSTRAINTS`**

- Windows 실행, WSL Linux PTY 모델, 정적 검토가 모두 통과했고 Blocking 발견은 0건입니다.
- macOS 하드웨어 실행은 전 항목 **`Blocked / Pending Physical MacBook`** 입니다.
- 유닉스 전용 Rust 코드는 어디서도 컴파일되지 않았습니다. 이 PC에는 `x86_64-pc-windows-msvc` 타깃만 있고 WSL Ubuntu에는 `cargo`/`rustc`/`gcc`가 없습니다.
- 그래서 `#[cfg(unix)]`, `target_os = "macos"` 코드와 새 유닉스 테스트 단언은 읽기만 했습니다(`[Static Inspected]`).

## 2. Executed Command Matrix

환경: Windows 11, Git Bash `bash 5.2.37`, `CARGO_TARGET_DIR=<TEMP>\skiff-mac-target`, Cargo 순차 실행.

| # | 워크트리 | 명령 | 결과 | passed / failed / ignored | 경고 |
|---|---|---|---|---|---|
| 1 | `w2` `SP-04/pty-host` | `cargo test --release` | PASS | 6 / 0 / 0 | 0 |
| 2 | `w1` `SP-01` | `cargo test --release` | PASS | 8 / 0 / 0 | 0 |
| 3 | `w4` `SP-14` | `cargo test --release` | PASS | 5 / 0 / 0 | 0 |
| 4 | `w4` | `bash spikes/m0/SP-14/kit/test-kit-sanitizer.sh` | PASS (exit 0) | Section 1–7, `SP14_KIT_SANITIZER_ALL_PASS` | git의 `f.txt` CRLF 안내 2줄(mock repo) |
| 5 | `w4` | `git cat-file -p HEAD:…/run-macbook-wave4.sh`의 CR 수 | PASS | CR 0개 (`test-kit-sanitizer.sh`도 0개) | 없음 |
| 6 | `w4` | `git check-attr`, `git ls-files --eol` | PASS | `*.sh text eol=lf`, 두 `.sh` 모두 `i/lf w/lf` | 없음 |
| 7 | WSL Ubuntu | `python3` PTY 세션 kill 모델 11케이스 | 아래 표 | — | 없음 |

- 1–3의 통과 수와 경고 0은 Windows cfg 기준입니다. 수정된 유닉스 분기는 이 실행에 포함되지 않습니다.
- 4는 Git Bash 실행이며 bash 3.2 실행이 아닙니다.

### Diff·경계 확인

| 항목 | 결과 |
|---|---|
| 변경 파일 | `w1`: `SP-01/src/lib.rs`, `tests/identity_tests.rs` / `w2`: `SP-04/pty-host/src/lib.rs`, `tests/conpty_tests.rs` / `w4`: `.gitattributes`, kit `.sh` 2개. Round 2 SHA 이후 커밋은 각 1개 |
| `SP-08` | 세 Wave 모두 변경 0건 |
| `CLD-W3R6-001` (`SP-13` absent-target 분기, OPEN 유지 항목) | `w3`은 `5cc6e61` 그대로이고 다른 Wave에도 `SP-13` 변경 0건 |
| 유출 스캔 (패치 전문 + 커밋 메시지) | Tailscale/사설 IP, `.ts.net`, `Users` 경로, 64-hex, 계정명 모두 0건. pairing code·pin 추가 없음 |

### WSL 대화형 세션 kill 표 `[WSL Linux Model]`

`terminate_all()`의 Linux 분기를 Python으로 옮긴 모델입니다(Rust 코드 자체가 아님). `pty.fork()`로 새 세션과 제어 터미널을 만들고, 세션 밖 호스트 프로세스에서 kill했습니다. master fd는 측정이 끝날 때까지 열어 두어 SIGHUP의 도움을 배제했습니다.

| # | 케이스 | 전략 | `$-` | 세션 내 PGID 수 | SIGTERM 150ms 뒤 생존 | 2초 뒤 생존 |
|---|---|---|---|---|---|---|
| 1 | `dash -i`, `sleep &` | R3 | `smi` | 2 | dash | **0** |
| 2 | `bash --posix -i`, `sleep &` | R3 | `himBHs` | 2 | bash | **0** |
| 3 | 대조: 1과 동일, R2 방식(셸 PGID만) | R2 | `smi` | 2 | — | **1** (`sleep`) |
| 4 | 대조: 2와 동일, R2 방식 | R2 | `himBHs` | 2 | — | **1** (`sleep`) |
| 5 | bash, 백그라운드 작업 3개(파이프라인 포함) | R3 | `himBHs` | 4 | bash | **0** |
| 6 | dash, `TERM`을 무시하는 백그라운드 작업 | R3 | `smi` | 2 | dash, sh, sleep | **0** |
| 7 | bash, `^Z`로 멈춘 작업 | R3 | `himBHs` | 2 | bash, sleep(T) | **0** |
| 8 | 비대화형 `sh -c` (R1 형태) | R3 | 없음 | 1 | 없음(좀비만) | **0** |
| 9 | bash, 셸이 먼저 종료·회수된 뒤 kill | R3 | `himBHs` | 1 | 없음(SIGKILL 불필요) | **0** |
| 10 | dash, `set +m` 후 `sleep &` | R3 | `si` | 1 | dash | **0** |
| 11 | 경계: bash, `setsid sleep &` (새 세션) | R3 | `himBHs` | 1 | bash, sleep | **1** (`sleep`) |

- 3·4에서 손자가 남고 1·2에서 0이므로 이 모델은 R2 결함과 R3 수정을 구분합니다.
- 9를 뺀 모든 케이스가 150ms를 다 쓰고 SIGKILL까지 갔습니다. 대화형 셸은 SIGTERM을 무시하고, Linux에서는 회수 전 좀비도 세션 열거에 잡히기 때문입니다.
- 10의 `$-`는 `set +m` 전에 `smi`로 읽혔습니다. 손자가 셸 그룹에 속한 것으로 `+m` 적용을 확인했고, 표에는 적용 후 값을 적었습니다.

### 정리 상태

| 항목 | 상태 |
|---|---|
| 제가 만든 임시 파일 | 로그 1개와 기준선 목록 2개, 모두 삭제. WSL에는 파일을 만들지 않음 |
| `<TEMP>` 전후 비교 | 0바이트 GUID `.tmp` 5개만 바뀜(다른 프로세스 것, Round 2와 같은 현상). 테스트 디렉터리 잔존 0개 |
| `<TEMP>\skiff-wave4-macbook-results\latest.txt` | 실행 전후 SHA-256 `fe36c6da…`, 수정 시각 15:57:36, 90바이트로 동일. 폴더에 새 항목 없음 |
| 워크트리 4개 | HEAD 그대로, `git status --porcelain --ignored` 0줄 |
| `sp14_host.exe` | PID 24876, 포트 8443, 전후 동일하게 실행 중. `skiff-w4r4-cargo-target`에서 실행되므로 이번 빌드와 충돌 없음 |
| WSL 잔존 프로세스 | `sleep` 0, `dash` 0, `bash --posix --norc` 0 |

## 3. Round 2 Finding Closure Table

| ID | 한 줄 설명 | 위치 | 상태 | 검증 수준 |
|---|---|---|---|---|
| `CLD-MAC-001` | 대화형 셸의 백그라운드 작업이 프로세스 그룹 kill에서 빠짐 | `w2/spikes/m0/SP-04/pty-host/src/lib.rs:243-418` | **Closed (Linux 모델 기준)** | `[Static Inspected]` + `[WSL Linux Model]` 0 생존. Windows 회귀 `[Windows Executed]` 6/0/0. macOS `[Blocked / Pending Physical MacBook]` |
| `CLD-MAC-002` / `CDX-MAC2-001` | `SP-01`의 `.exclusivelock`에 `O_NOFOLLOW`·fd 기준 `fchmod` 누락 | `w1/spikes/m0/SP-01/src/lib.rs:188, 242-248` | **Closed** | `[Static Inspected]`. Windows 회귀 `[Windows Executed]` 8/0/0. 새 단언은 `#[cfg(unix)]`라 미실행. macOS `[Blocked / Pending Physical MacBook]` |
| `CLD-MAC-003` | `CDX-MAC-007`(SHA 바인딩) 자동 테스트 없음 | `w4/…/kit/test-kit-sanitizer.sh` Section 7e | **Closed** | `[Windows Executed]` (Git Bash). bash 3.2는 `[Blocked / Pending Physical MacBook]` |
| `CLD-MAC-004` | `latest.txt`를 dry-run 등에서도 덮어씀 | `w4/…/kit/run-macbook-wave4.sh:134-136` | **Closed** | `[Windows Executed]`: 실제 `latest.txt` 해시 불변, 테스트가 `latest.txt` 미생성을 단언 |
| `CLD-MAC-005` | `.gitattributes` 없음, 빈 배열이 bash 3.2 `set -u`에서 오류 | `w4/.gitattributes`, `run-macbook-wave4.sh:33-39, 353, 408` | **Closed** | LF 강제 `[Windows Executed]`. `--spike ""`·`","` exit 2 `[Windows Executed]` (bash 5.2). bash 3.2 동작은 `[Blocked / Pending Physical MacBook]` |
| `CDX-MAC-008` | 내용이 있는 명시적 `OUT_DIR` 덮어쓰기 | `run-macbook-wave4.sh:96-101` | **Closed** | `[Windows Executed]`: 임의 파일이 있어도 `run-*`로 중첩, 기존 파일 해시 불변 |

정적 검토 세부 (`[Static Inspected]`):

- **`from_child_pid`**: `getpgid`나 `getsid`가 음수면 무조건 `Err`이고 `ESRCH` 폴백이 없습니다. PGID와 SID가 모두 호출자와 달라야 통과합니다. 세션 분리는 `portable-pty 0.8.1`의 `unix.rs:220-234`(`setsid` + `TIOCSCTTY`)가 합니다.
- **`enumerate_session_pids` (macOS)**: 버퍼 크기를 바이트로 넘기고 반환값을 PID 개수로 씁니다. 버퍼가 가득 차면 65536개까지 두 배로 늘려 다시 읽습니다. `libc 0.2.191`의 선언 `proc_listallpids(*mut c_void, c_int) -> c_int`과 맞습니다.
- **`signal_session` / `terminate_all`**: 세션 PID와 그 PGID 전체에 SIGTERM을 보내고, 150ms 폴링 뒤 SIGKILL을 보내며 한 번 더 스캔합니다. 자기 PID, 자기 PGID, 자기 SID는 제외합니다.
- **`SP-01`**: `O_NOFOLLOW` open이 실패하면 프로세스 내 레지스트리에 넣기 전에 반환합니다. `fchmod`가 실패하면 레지스트리에서 빼고 `Io` 오류를 돌려줍니다.
- **Section 7e**: 로컬과 `origin`이 다른 mock repo에서 원격 SHA 선택, worktree HEAD 일치, 잘못된 SHA의 빈 결과를 실제로 단언합니다.

MacBook에서만 확인되는 것: `proc_listallpids`의 실제 반환 의미, 다른 세션 PID에 대한 `getsid`, 좀비의 열거 여부, `/bin/sh`(bash 3.2 posix 모드)에서의 job control 동작, 유닉스 코드 컴파일과 경고 수.

## 4. Findings

**0 Blocking findings. Non-Blocking 5건(신규, 이번 판정에 영향 없음).**

| ID | 분류 | 위치 | 내용 |
|---|---|---|---|
| `CLD-MAC3-001` | Product Hardening | `SP-04/pty-host/src/lib.rs:384-418` | `setsid`로 새 세션을 만든 자손은 세션 kill에서 빠집니다(표 11번, 생존 1). Windows Job Object보다 격리가 약합니다. `CLD-MAC-001`의 재발은 아닙니다. |
| `CLD-MAC3-002` | Product Hardening | 같은 파일 `:355-382`, `:701-733` | 세션 열거가 실패하거나 비면 오류 없이 셸 PGID만 kill합니다. 마지막 SIGKILL 뒤 생존 여부를 확인하지 않아 `kill_pane`이 그대로 `Ok`를 돌려줍니다. |
| `CLD-MAC3-003` | Product Hardening | 같은 파일 `:704`, `:745`, `:421-425` | 셸이 종료·회수된 뒤 한참 지나 `kill_pane`/`remove_pane`/drop이 `terminate_all`을 부르면, 재사용된 PID가 같은 번호의 세션·그룹 리더일 때 무관한 프로세스에 신호가 갑니다. Round 2의 PGID 방식에도 있던 부류이고 SID까지 넓어졌습니다. |
| `CLD-MAC3-004` | Invalid Technical Evidence | `kit/test-kit-sanitizer.sh:110, 135, 259` | `source <(sed …)`는 bash 3.2에서 동작하지 않는 것으로 기억합니다(미검증). 맞다면 macOS 기본 bash에서 이 자체 테스트가 실패합니다. 259행은 이번 커밋이 추가했습니다. Runbook은 이 테스트를 참조하지 않습니다. |
| `CLD-MAC3-005` | Product Hardening | `SP-01/src/lib.rs:517, 678` | `.exclusivelock` 밖의 lock 파일 쓰기는 여전히 경로 기준 `apply_user_only_acl`을 씁니다. `create_new` + `0o600`로 만들기 때문에 노출은 작고, Round 2 지적 범위 밖의 기존 코드입니다. |

테스트 공백 1건: 일반 실행에서 `latest.txt`가 실제로 쓰이는 경로는 kit 테스트가 확인하지 않습니다(쓰지 않는 경우만 단언).

잔여 경계는 그대로입니다: `SP-08`은 `REWORK_REQUIRED`, `CLD-W3R6-001`은 OPEN.