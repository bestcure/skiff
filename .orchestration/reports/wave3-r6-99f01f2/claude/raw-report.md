# M0 Wave 3 Round 6 — `SP-13` 독립 검증 결과

## 1. 검증 헤더

판정은 `FAIL_BLOCKING_FOUND`입니다. 지정된 3건은 모두 닫혔지만, 복원 경로에서 "성공을 반환하면서 백업과 다른 데이터가 남는" 신규 결함을 실측으로 확인했습니다.

| 항목 | 결과 |
|---|---|
| `HEAD` | `99f01f2ed8fd25229c63debfb5a2f7962540d652` 일치 |
| `git status --short` / `--ignored` | 빌드·테스트 전후 모두 비어 있음 |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 |
| 빌드 환경 | `scripts/env-msvc.ps1` 적용, `CARGO_TARGET_DIR`는 워크트리 밖 |
| 추적 파일 수정 | 없음 |

- **저장소 밖 probe:** 신규 결함 확인용 임시 Rust 프로젝트를 `<TEMP>` 아래에 만들어 실행한 뒤 삭제했습니다. 워크트리는 깨끗한 상태 그대로입니다.
- **위생 실수 1건:** 테스트 출력 필터가 느슨해 도구 출력에 외부 타깃 디렉터리 경로(OS 사용자명 포함)가 한 번 찍혔습니다. 이 보고서에는 옮기지 않았습니다.

## 2. 이전 지적 종결 표

| ID | 내용 | 판정 | 근거 |
|---|---|---|---|
| `CDX-W3R5-001` | 아티팩트 상대경로·재분석 지점(reparse point) 방어 | 종결 | `tests/recovery_tests.rs:825-883`, `src/lib.rs:426-474` |
| `CDX-W3R5-002` | 강제 종료 후 3단계 SHA 증명 | 종결 | `tests/recovery_tests.rs:654-736` |
| `CDX-W3R5-003` | 대상 DB 없음 + 고아 `-wal` 거부 | 종결 (같은 계열 결함은 `CLD-W3R6-001` 참조) | `tests/recovery_tests.rs:890-933`, `src/lib.rs:862-869` |

경로는 모두 `spikes/m0/SP-13/` 기준입니다.

- **`CDX-W3R5-001`**
  - 유효 경로 2종(`ok.bin`, `nested/ok.bin`)은 `Valid`입니다.
  - `\outside.txt`, `/outside.txt`, `C:\outside.txt`, `C:outside.txt`, UNC, `../`, `sub/../../`, `ok.bin:hidden`은 모두 `InvalidArtifactPath`입니다.
  - 실제 `mklink /J` 정션을 만들어 `junc_out/secret.bin`을 거부하는 것까지 검사합니다. 가드가 없으면 SHA가 일치해 `Valid`가 나오므로 변별력이 있습니다.
  - 두 번의 실행 모두 정션이 실제로 생성됐고, 임시 폴더 삭제도 단언으로 확인합니다.
- **`CDX-W3R5-002`**
  - `post_kill_pre_recovery_sha`는 `killer.wait()`(`:674`)와 SQLite 열기(`:694`) 사이인 `:682`에서 측정합니다.
  - `== mid_flight_sha`(`:683`), `!= pre_backup_sha`(`:687`), 복구 후 `post_recovery_sha == pre_backup_sha`(`:729`)를 모두 단언합니다.
  - 복구는 `rusqlite::Connection::open` 직접 호출이라 `DELETE` 모드가 유지되어 바이트 단위 비교가 성립합니다.
  - 증거의 한계: 1단계 SHA는 워커가 표준 출력으로 알려 준 값입니다. 다만 테스트가 독립 측정한 3단계 SHA와 64자리가 일치하므로 신뢰할 수 있습니다.
- **`CDX-W3R5-003`**
  - `OrphanTargetWalDetected` 반환, 대상 미생성, `-wal` 바이트 그대로, `.restore-staging.*` 0개를 직접 단언합니다.
- **`report.md` 대조**
  - 테스트 이름·개수(5개)와 환경 줄의 버전(Rust 1.100.1, rusqlite 0.34.0, sha2 0.10.9, windows-sys 0.59.0)이 실측과 일치합니다.
  - `ADR-013`(`docs/adr/ADR-013-recovery-resilience.md:1,3`)은 `Proposed`, macOS는 `Blocked`(`:22`, `report.md:11,40`)로 유지됩니다.
  - 표의 한 행은 부정확합니다(`CLD-W3R6-002`).

## 3. Round 6 실행 매트릭스

| 단계 | 결과 | 경고 | 남은 `skiff-sp13-*` | 워크트리 |
|---|---|---|---|---|
| `sp13_worker` 릴리스 빌드 (크레이트를 지우고 새로 컴파일) | 종료 코드 0 | 0 | 0 | 깨끗함 |
| `cargo test --release` 1회차 | `5 passed; 0 failed` | 0 | 0 | 깨끗함 |
| `cargo test --release` 2회차 | `5 passed; 0 failed` | 0 | 0 | 깨끗함 |

두 회차 모두 남은 `sp13_worker` 프로세스는 0개였고, 요약 JSON 두 줄(`SP13_SUMMARY_JSON`, `SP13_CDX_W3R3_001_VERIFIED`)의 내용이 같았습니다.

## 4. 잔여 지적

| ID | 분류 | 등급 | 요약 |
|---|---|---|---|
| `CLD-W3R6-001` | `Security / Data Loss` | BLOCKING | 대상 DB가 없고 고아 `-journal`만 있으면 복원 직후 그 저널이 새 DB에 재생됨 |
| `CLD-W3R6-002` | `Invalid Technical Evidence` | NON-BLOCKING | `report.md:25` 행의 결과·근거 테스트 표기가 실제와 다름 |
| `CLD-W3R6-003` | `Maintainability / Optimization` | NON-BLOCKING | `ADR-013` 본문에 이전 라운드 수치가 남아 있음 |
| `CLD-W3R6-004` | `Product Hardening` | NON-BLOCKING | 코드 읽기로만 확인한 항목 2건 |

### `CLD-W3R6-001` — 고아 `-journal` 재생 (실측 확인)

- **원인**
  - 대상이 없을 때의 분기(`src/lib.rs:862-869`)는 `<target>-wal`만 검사합니다.
  - 그 뒤 staging을 대상 경로로 옮기고(`:870-887`) `open_wal_db`(`:888`)로 엽니다.
  - 이때 옆에 남은 `<target>-journal`을 SQLite가 hot journal로 보고 새 DB에 재생합니다.
- **시나리오 B (조용한 오염)**
  - 결과: `restore_from_backup`이 `Ok(())`를 반환했고 `integrity_check`도 `ok`, `db_origin=from_backup`이었습니다.
  - 그런데 이벤트 300건 중 298건이 백업이 아닌 옛 대상의 내용이었습니다.
  - 구성: 백업을 복사해 만든 옛 대상에 외부 프로세스가 쓰기 트랜잭션을 연 채 강제 종료되게 한, 제가 꾸민 조건입니다.
- **시나리오 A (시끄러운 실패)**
  - 구성: 저널은 제품 자체의 `sp13_worker --crash-mid-restore`가 남긴 것입니다.
  - 결과: 복원은 `Err`(무결성 검사 실패)를 반환했지만, 원래 없던 경로에 손상된 DB가 이미 게시된 상태였습니다.
  - "실패한 복원은 대상을 게시하지 않는다"(`tests/recovery_tests.rs:335`)는 불변식과 어긋납니다.
  - 재시도는 성공했고 내용도 백업과 일치했습니다.
- **전제 조건**
  - 두 시나리오 모두 대상 본 파일만 손으로 지운 상태입니다.
  - `CDX-W3R5-003`과 같은 종류의 전제이고, 복원 경로 자체가 `-journal`을 만들어 내므로 범위 안으로 봤습니다.
- **5/5가 놓친 이유**
  - 대상이 없는 경로에서 형제 파일이 있는 경우는 `-wal` 거부 테스트 하나뿐입니다.
  - `-journal`이 남은 경우를 다루는 테스트가 없습니다.
- **재현 절차** (probe 소스는 삭제했습니다)
  1. 큰 행으로 채운 대상 DB와 백업을 만듭니다.
  2. `sp13_worker --crash-mid-restore <backup> <sha> <target> <lock> 600`을 실행해 `RESTORE_MID_FLIGHT` 신호 뒤 강제 종료합니다.
  3. `<target>`만 지우고 `<target>-journal`은 남깁니다.
  4. `restore_from_backup`을 호출한 뒤 대상의 내용과 `integrity_check`를 확인합니다.
- **수정 방향**
  - 대상이 없을 때의 가드에 `<target>-journal`을 추가하고, 같은 형태의 회귀 테스트를 둡니다.

### `CLD-W3R6-002` — `report.md:25` 표기 오류

- 누락·손상 아티팩트와 비-SQLite 백업까지 "모두 `InvalidArtifactPath`를 반환"했다고 적혀 있습니다.
- 실제로는 `ArtifactIntegrityFailure`/`MissingArtifact`/staging 검사 실패입니다.
- 근거 테스트도 `artifact_path_escape_and_reparse_point_guards`가 아니라 WAL 테스트의 3a·3b 단계(`tests/recovery_tests.rs:545-578`)입니다.

### `CLD-W3R6-003` — `ADR-013` 본문 낡은 수치

- `:3`은 "Round 5 검증 대기", `:20`은 `3/3` 스위트로 남아 있습니다. 현재는 Round 6, 5/5입니다.
- 상태값 `Proposed`와 macOS `Blocked` 자체는 맞습니다.

### `CLD-W3R6-004` — 코드 읽기로만 확인 (실측 안 함)

- `verify_artifacts`의 재분석 지점 검사(`src/lib.rs:502`)와 파일 읽기(`:510`) 사이에 시간차가 있습니다.
- 체크포인트 이후 실패한 복원은 내용은 보존하지만 대상을 `DELETE` 저널 모드로 남깁니다(`src/lib.rs:761-771` 이후 실패 경로).

## 5. Track A (`SP-13`) 독립 게이트 판정

**`FAIL_BLOCKING_FOUND`**

- `CDX-W3R5-001`·`002`·`003`은 명시된 기준대로 닫혔고, 빌드와 2회 실행 모두 `5/5`, 경고 0, 임시 폴더 0입니다.
- 그러나 `CLD-W3R6-001`은 복원이 성공을 반환하면서 백업과 다른 데이터를 남기는 것을 실측으로 보였으므로 게이트를 통과시킬 수 없습니다.
- 이 건이 고쳐지더라도 macOS `Blocked`와 `ADR-013` `Proposed`는 제약으로 남습니다.