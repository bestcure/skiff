## 1. 검증 헤더

| 항목 | 결과 |
|---|---|
| `git rev-parse HEAD` | `ef1e1e95c698bcad230c217608b7c1c6e1ce9ec9` — 일치 |
| `git status --short` / `--ignored` | 검증 전·후 모두 출력 없음 |
| `git diff main -- SKIFF_FINAL_DESIGN` | 0줄 |
| M1 디렉터리 | 0개 (`spikes/`에는 `m0/SP-06, 07, 08, 10, 12, 13`만 있음) |
| 저장소 수정 | 없음. 추가 실험은 저장소 밖 임시 폴더에서 했고 끝난 뒤 삭제함 |

## 2. 이전 지적 종결 표

`CLD-W3R4-004`·`005`의 정의는 저장소(`.orchestration/FINDING_REGISTER.md` 포함)에 없어서, `spikes/m0/SP-13/report.md:7`의 Round 5 범위 3번 항목에 대응시켰습니다.

| ID | 내용 | 판정 | 근거 |
|---|---|---|---|
| `CLD-W3R4-001` | hot journal이 실제로 디스크에 쓰이고 target이 변한 뒤 실패·kill을 주입 | **종결** | `src/lib.rs:742-747`: `remaining > 0`, journal 헤더(`len >= 512` + `d9d505f920a163d7`, `lib.rs:481-496`), target SHA-256 변화가 모두 참일 때만 두 훅이 발동. 미충족으로 `Done`에 도달하면 `HookInvariantViolated`(`lib.rs:729-734`) |
| `CDX-W3R4-001` | 3,500행(약 14MB) 백업·target과 kill된 WAL writer로 롤백 실증 | **종결** | `tests/recovery_tests.rs:396-481, 623-677`: kill 전 journal magic·SHA 변화, kill 후 journal 잔존, `integrity_check == "ok"`, main 3500 + WAL 40 + 유출 0 확인. 재시도 성공과 `.restore-staging.*` 0개는 `:680-729` |
| `CLD-W3R4-002` | macOS 빌드를 깨는 `libc::__errno_location()` 제거 | **종결(제약 있음)** | 코드 전체에서 사라졌고 `lib.rs:136`이 `std::io::Error::last_os_error().raw_os_error()`를 씀. Unix에서 살아 있는 PID는 `Indeterminate`로 fail-closed. macOS는 `report.md:8, 38`과 ADR-013 22행에서 `Blocked`이며 테스트했다는 주장 없음. Windows에서는 Unix 경로 컴파일을 확인하지 못함 |
| `CLD-W3R4-004..006` 중 `MissingArtifact` | 직접 테스트 | **종결** | `recovery_tests.rs:552-563` |
| 〃 손상된 비-SQLite 스테이징 바이트 | 직접 테스트 | **종결(약함)** | `recovery_tests.rs:565-572`. 오류 문자열이 비어 있지 않은지만 확인 |
| `CLD-W3R4-006` `InvalidArtifactPath` (`../outside.txt`) | 직접 테스트 | **종결** | `recovery_tests.rs:574-582` |
| 〃 orphan `-wal` (`OrphanTargetWalDetected`) | 직접 테스트 | **미종결** | 가드는 `lib.rs:800-807`에 있으나 `tests/`에 이를 건드리는 테스트가 없음. `report.md:7`은 테스트가 있다고 적음 → `CLD-W3R5-001` |

문서 확인: ADR-013(`docs/adr/ADR-013-recovery-resilience.md`)은 `Proposed` 유지, 하드웨어 전원 손실 경계는 ADR 21행과 `report.md:37`에서 프로세스 크래시 복구와 구분되어 있습니다.

## 3. Round 5 실행 매트릭스

| 실행 | 결과 | 경고 | `skiff-sp13-*` 잔여 |
|---|---|---|---|
| `cargo build --release --bin sp13_worker` | 성공 (exit 0) | 0 | — |
| `cargo test --release … -- --nocapture` 1회차 | 3/3 통과 (4.17s) | 0 | 0 |
| 〃 2회차 | 3/3 통과 (4.56s) | 0 | 0 |

독립 실험 (빌드된 `sp13_worker.exe`와 Python `sqlite3`로 직접 구동):

| 실험 | 결과 |
|---|---|
| A. target 없음 + orphan `-wal` | exit 4, `OrphanTargetWalDetected`, target 미생성, `-wal` 바이트 그대로, 스테이징 0개 |
| A-대조. orphan `-wal` 없이 같은 호출 | exit 0, events 3500, `integrity_check` ok |
| B. 체크포인트 **이후** SHA를 기준으로 mid-restore kill | kill 전: journal 2,463,536바이트 + magic 일치, target SHA ≠ 기준 (`remaining=2932`). kill 후: journal 잔존 |
| B. 재오픈 | `integrity_check` ok, main 3500, WAL 40, 유출 0, target SHA가 기준과 **바이트 단위로 동일**, journal 삭제됨 |
| C. spill이 안 되는 작은 DB에 훅 적용 | exit 4, `HookInvariantViolated`. 단 target은 이미 백업 내용으로 교체됨 |

## 4. 잔여 지적

| ID | 등급 | 내용 | 위치 |
|---|---|---|---|
| `CLD-W3R5-001` | NON-BLOCKING (ADR 승인 전 수정 필요) | orphan `-wal` 거부의 저장소 내 테스트가 없는데 보고서는 직접 테스트가 있다고 적음. 가드 동작 자체는 실험 A로 확인됨 | `spikes/m0/SP-13/report.md:7`, `src/lib.rs:800-807` |
| `CLD-W3R5-002` | NON-BLOCKING | 테스트 쪽 "독립" 변화 확인의 기준 SHA가 복원 시작 전에 잡혀 있어, 복원이 먼저 하는 WAL 체크포인트·journal 모드 전환만으로도 통과함. 실제 증명은 lib 훅(체크포인트 이후 기준)에 의존. 실험 B로 보완 확인함 | `tests/recovery_tests.rs:625, 654-658` |
| `CLD-W3R5-003` | NON-BLOCKING | `HookInvariantViolated`는 백업이 커밋된 뒤 반환되어, 오류인데도 target은 교체되고 `journal_mode=DELETE`로 남음 (실험 C). 테스트 훅 전용 경로 | `src/lib.rs:729-734` |
| `CLD-W3R5-004` | NON-BLOCKING | 플랫폼 분리가 완전하지 않음: `raw_os_error() == Some(32)`가 `cfg(windows)` 없이 쓰이고(Unix에서 32는 `EPIPE`), 테스트가 `cmd.exe`를 조건 없이 실행 | `src/lib.rs:188`, `tests/recovery_tests.rs:142` |
| `CLD-W3R5-005` | NON-BLOCKING | 문서 표기 불일치: 범위 요약은 `../escape`, 테스트와 매트릭스는 `../outside.txt` | `report.md:7` vs `:23` |
| `CLD-W3R5-006` | NON-BLOCKING | 손상 스테이징 테스트가 오류 종류를 검증하지 않음 (`!err.is_empty()`만) | `tests/recovery_tests.rs:570-572` |

BLOCKING 지적은 없습니다.

## 5. Track A (`SP-13`) 독립 게이트 판정

**`PASS_WITH_CONSTRAINTS`**

제약:
- `CLD-W3R5-001`: orphan `-wal` 테스트를 추가하거나 `report.md:7`의 주장을 고쳐야 `CLD-W3R4-004..006` 묶음이 완전히 종결됩니다.
- macOS/POSIX(`flock`, 프로세스 시작 시각 검증, 실제 재부팅)는 `Blocked` 그대로이며 이번 검증 범위는 Windows Release뿐입니다.
- 실증된 것은 프로세스 크래시 수준의 원자성이고, 하드웨어 전원 손실 내구성은 범위 밖입니다.
- ADR-013은 `Proposed`로 유지해야 합니다.