# SP-13 R4 독립 재검증 결과 (`CDX-W3R3-001`)

## 1. Verification Header

| 항목 | 결과 |
|---|---|
| `HEAD` | `ff1e44b385619502b04d866e36b9708bc972da9e` 일치 |
| `git status --short` / `--ignored` | 검증 전후 모두 깨끗함 |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 |
| `f9d06f8..HEAD` 변경 범위 | `spikes/m0/SP-13/` 8개 파일, `docs/adr/ADR-013-recovery-resilience.md`, `THIRD_PARTY_NOTICES.md`만 변경 |
| 다른 스파이크 재실행 | 하지 않음 |
| 추적 파일 수정 | 없음 (보강 실측은 저장소 밖 임시 폴더에서 했고 끝난 뒤 지웠습니다) |

## 2. SP-13 R4 Execution Matrix

| 항목 | 결과 |
|---|---|
| `sp13_worker` Release 빌드 | 성공, 경고 0 |
| `cargo test --release` | 3/3 통과, 경고 0 (총 5회 실행 모두 동일) |
| `multi_process_ui_close_exclusive_lock_contention_and_pid_reuse_defense` | ok |
| `real_crash_mid_tx_wal_rollback_single_read_restore_and_reboot` | ok |
| `uncheckpointed_wal_restore_safety_contention_busy_failure_kill_and_retry` | ok |
| 임시 폴더 `skiff-sp13-*` | 제 실행이 남긴 것은 0개. 다만 실행 전부터 있던 2개(`...-37004`, 12:15:29 생성, 해당 PID는 종료됨)가 그대로 남아 있습니다. 제 것이 아니라 지우지 않았습니다. |

## 3. Contract & `CDX-W3R3-001` Audit Findings

### 계약 항목 확인

| 계약 항목 | 판정 | 위치 |
|---|---|---|
| 복원 전 통합 `runtime.lock` 획득 (`acquire_or_recover_lock`) | 충족 | `spikes/m0/SP-13/src/lib.rs:563-572` |
| 대상 `-wal`/`-shm` 사전 삭제 없음 | 충족 (`remove_file` 대상은 staging 파일뿐) | `lib.rs:518,592,642,750,761,768,777` |
| `wal_checkpoint(TRUNCATE)`의 `(busy, log, ckpt)` 검사와 `CheckpointBusy` 중단 | 충족 | `lib.rs:658-667` |
| 대상에 손대기 전 staging `integrity_check`와 아티팩트 검증 | 충족 | `lib.rs:603-644` |
| 기존 대상은 Online Backup API(`Backup::step`)로 복원 | 충족 | `lib.rs:685-733` |
| staging 정리는 성공 이후에만 | 부분 충족 (CLD-W3R4-003) | `lib.rs:776-778` |
| 비Windows 코드의 `std::process::id()`·`libc::flock` 사용 | 충족. 단 macOS 컴파일 문제 있음 (CLD-W3R4-002) | `lib.rs:152,198` |
| POSIX/macOS는 Wave 4까지 `Blocked`로 명시 | 충족 | `report.md:5,35`, ADR-013 `:25` |
| 테스트: 미체크포인트 WAL 보존, 활성 writer 충돌, checkpoint busy, 아티팩트 변조 사전 중단, 읽기 전용·`FailAfterFirstStep` 보존, 재시도 후 staging 정리 | 충족 | `tests/recovery_tests.rs:404-622` |
| 테스트: `--crash-mid-restore` 강제 종료에서 hot `-journal` 확인 | **미충족** (CLD-W3R4-001) | `recovery_tests.rs:542-573` |
| `report.md`·ADR-013이 `Proposed` 유지, 크래시 복구와 전원 손실 내구성 구분 | 충족 | `report.md:34,38`, ADR-013 `:1,3,24` |
| `THIRD_PARTY_NOTICES.md`의 `gix`·`uluru`·`git2`/`libgit2` 기재 | 충족 | `THIRD_PARTY_NOTICES.md:16-18` |
| M1 디렉터리(`apps/`·`crates/`·`packages/`) 0개, R4 변경 파일의 PII·비밀값 0건 | 충족 | — |

### 발견 사항

**CLD-W3R4-001 — BLOCKING (증거 결함, 코드 결함 아님)**
강제 종료 복구 테스트가 hot 저널 롤백을 실제로는 실행하지 않습니다.

- 테스트는 `pages_per_step: 1`로 한 페이지만 복사한 뒤 멈추고, `journal_exists=true`(파일 존재)만 확인합니다 (`src/bin/sp13_worker.rs:31`, `recovery_tests.rs:559`).
- 같은 조건을 실측하니 그 시점의 `-journal`은 4,616바이트이고 헤더 12바이트가 모두 `00`이었습니다. 저널이 아직 sync되지 않아 hot 상태가 아니고, 대상 DB 파일도 종료 전후 해시가 같았습니다.
- 즉 "디스크에 아무것도 쓰기 전에 죽으면 안전하다"만 증명됩니다. `FailAfterFirstStep` 경로(`recovery_tests.rs:525-540`)도 같은 이유로 메모리 내 롤백만 거칩니다.
- 그런데 `report.md:21-22`, ADR-013 `:18,23`, `raw/sp13-report.json`의 `crash_mid_restore_hard_kill_hot_journal_intact`는 hot 저널로 롤백됐다고 적고 있습니다.
- 메커니즘 자체는 정상입니다. 약 6,000페이지 DB에 `pages_per_step=1500`으로 실측하니 저널 헤더에 매직 `d9 d5 05 f9 20 a1 63 d7`이 기록되고 대상 파일이 일부 덮어써진 상태에서 강제 종료됐습니다. 재오픈 후 `integrity_check=ok`, 기존 6,000행과 WAL 전용 40행·마커가 모두 복구됐고 백업 행은 0건이었습니다.
- 해소 방법: 테스트를 페이지 캐시를 넘는 크기와 스텝으로 바꾸고 저널 매직과 대상 파일 변경을 단언하거나, 문서와 JSON의 표현을 실제 증명 범위로 낮춰야 합니다.

**CLD-W3R4-002 — NON-BLOCKING (Wave 4 이월 제약)**
`lib.rs:136`의 `libc::__errno_location()`은 `#[cfg(unix)]` 아래 있지만 `libc 0.2.191`의 Apple 타깃에는 없습니다(Apple은 `__error`). macOS에서 컴파일되지 않으므로 `report.md:6`의 "compiled target-ready"는 Wave 4 대상에 대해 틀린 표현입니다. `flock`과 `std::process::id()` 부분은 문제없습니다. 이 항목은 소스 대조로만 확인했고 교차 컴파일은 하지 않았습니다.

**CLD-W3R4-003 — NON-BLOCKING**
staging 정리 문구와 코드가 다릅니다. 고아 staging 일괄 정리는 성공 후에만 하지만(`lib.rs:777-778`), 현재 staging 파일은 실패 경로에서도 지웁니다(`lib.rs:642,750,761,768`). 또 백업이 끝난 뒤 WAL 전환이나 `integrity_check`가 실패하면(`lib.rs:736-745`) 대상은 이미 교체됐는데 `Err`를 반환합니다.

**CLD-W3R4-004 — NON-BLOCKING**
대상 DB가 없는 분기(`lib.rs:753-774`)는 남아 있는 `<target>-wal`을 검사하지 않습니다. 고아 WAL이 있으면 새로 게시한 DB에 적용될 수 있으므로 이 경우 중단하는 쪽이 안전합니다. 코드만 읽고 판단했고 재현은 하지 않았습니다.

**CLD-W3R4-005 — NON-BLOCKING**
테스트의 임시 폴더 삭제가 성공 경로 끝에만 있고 오류를 무시합니다(`recovery_tests.rs:146,356,637`). 패닉이나 중단 시 폴더가 남으며, 기존에 남아 있던 `-37004` 폴더 2개가 이 경우로 보입니다. 350ms 고정 대기(`recovery_tests.rs:45`)는 부하가 걸리면 흔들릴 수 있으나 5회 실행에서는 재현되지 않았습니다.

**CLD-W3R4-006 — NON-BLOCKING**
`verify_artifacts`(`lib.rs:436`)가 백업 DB의 `rel_path`를 검증 없이 `join`합니다. 절대 경로나 `..`가 들어오면 루트 밖 파일을 읽어 해시합니다. 읽기 전용이라 영향은 작습니다.

## 4. Independent Gate Verdict

**`FAIL_BLOCKING_FOUND`**

복원 구현은 계약을 충족하고 실측으로도 hot 저널 복구가 동작했습니다. 그러나 필수 검증 항목인 "강제 종료 시 hot `-journal` 확인"을 커밋된 테스트가 증명하지 못하고, 문서와 원시 JSON이 이를 증명된 것으로 적고 있어 통과로 판정하지 않았습니다. CLD-W3R4-001만 해소되면 나머지는 `PASS_WITH_CONSTRAINTS` 수준입니다.