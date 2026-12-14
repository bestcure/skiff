# M0 Wave 4 Round 2 독립 재검증 — `SP-14`(교차 기기 통합 스파이크) 및 MacBook/iPhone 키트

판정은 **`FAIL_BLOCKING_FOUND`** 입니다. Windows 하네스는 모두 통과하지만, MacBook 수집 스크립트가 1단계에서 종료되어 키트를 실행할 수 없습니다.

## 1. 검증 헤더

| 항목 | 결과 |
|---|---|
| `HEAD` | `e51b22057c3e506fccdcf065fae909be08c95132` 일치 |
| `git status --short` / `--ignored` | 검증 전후 모두 0줄 |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 |
| 추적 파일 수정 | 없음 (실측용 임시 폴더는 저장소 밖에 만들고 삭제함) |

## 2. 이전 지적 종결 표

지적 번호의 원문 정의는 저장소에 없어, 의뢰문과 코드 주석의 대응 관계로 판단했습니다.

| ID | 내용 | 상태 | 근거 |
|---|---|---|---|
| `CDX-W4-001` | 인증서 핀 고정 후 자격 증명 전송 | 코드상 종결, 실행 불가 | `kit/run-macbook-wave4.sh:183` `connect()`에서 SHA-256 비교 후에만 요청 전송. 스크립트가 여기까지 도달하지 못함(`CLD-W4R2-001`) |
| `CDX-W4-002` | WSS 인증·구독·폐기 확인을 한 락 안에서 처리 | 종결 | `src/lib.rs:1075` |
| `CDX-W4-003` | — | 확인 불가 | 저장소와 의뢰문에 정의 없음 |
| `CDX-W4-004` | `lease_op_lock`으로 폐기·lease·PTY 쓰기 직렬화 | 종결 | `src/lib.rs:906`, lease 이전 후 이전 보유자 `403` 테스트 통과 |
| `CDX-W4-005` | WSS `snapshot_required` + `approvals` | 종결 | `src/lib.rs:1136`, `tests/cross_device_tests.rs:637` |
| `CDX-W4-006` | Phone lease 이전, WSS 종료 단언 | 종결 | `tests/cross_device_tests.rs:558`, `:610` |
| `CDX-W4-007` | 라우터 전역 `funnel_guard_middleware` | 종결 | `src/lib.rs:1235`, 실측 `403` (3절) |
| `CDX-W4-008` | — | 확인 불가 | 정의 없음 |
| `CLD-W4-001` | 임시 폴더 잔존 0 | 종결 | 6회 실행 모두 0개 |
| `CLD-W4-002` | 연결별 핀 강제 | 코드상 종결, 실행 불가 | `CDX-W4-001`과 동일 |
| `CLD-W4-003` | Wave 1/2 브랜치를 분리된 임시 워크트리로 해석 | 코드상 종결, 실행 불가 | 두 브랜치와 매니페스트 6개 경로 존재 확인. `worktree add`는 공유 저장소라 실행하지 않음 |
| `CLD-W4-004` | 정적 경로 Funnel 차단, 2MB 초과 `413` | 종결 | 실측 (3절) |
| `CLD-W4-005` | 폐기 시 lease 해제 | 종결 (테스트 단언 없음) | 실측으로 확인. `CLD-W4R2-003` 참조 |
| `CLD-W4-006` | 재시작 시 인증서 재생성 안내 | 종결 | `kit/MACBOOK_RUNBOOK.md`, `kit/IPHONE_CHECKLIST.md` |
| `CLD-W4-007` | — | 확인 불가 | 정의 없음 |
| `CLD-W4-008` | 같은 `command_id`에 다른 payload → `409` | 종결 | `src/lib.rs:767`, 테스트 통과 |
| `CLD-W4-009` | — | 확인 불가 | 정의 없음 |
| `CLD-W4-010` | `OUT_DIR` 저장소 밖 기본값 + 전체 마스킹 | **미종결** | 기본값은 `${TMPDIR:-/tmp}`로 맞지만 마스킹 함수가 실행 즉시 실패 |
| `CLD-W4-011` | HTTP/1.1 Keep-Alive 재사용 | 코드상 종결, 실행 불가 | 단일 `conn` 객체로 4개 요청 |

번호가 붙지 않은 확인 항목:

- **원자적 중복 제거:** `db.transaction()` 안에서 처리하고, `tokio::join!` 4건 중 1건 적용·3건 중복으로 통과했습니다.
- **동적 불리언:** 지표 값은 변수에서 계산됩니다.
- **`report.md`와 raw 일치:** `raw/sp14-windows-metrics.json`·`raw/sp14-windows-tests.log`와 `0.119 ms` / `22 us` 및 불리언 8개가 정확히 같습니다.
- **`sp13-recovery-posix`:** `SKIPPED (BLOCKED)` 고정 출력입니다(`kit/run-macbook-wave4.sh:163`).
- **`ADR-014`:** `Proposed` 상태이고, `50MB`/`200MB`/`1.5s`/`500ms`, `24h`/`72h` soak, `SP-13` 비의존, 실물 MacBook/iPhone `Blocked` 표기가 모두 정확합니다.
- **raw 로그:** 절대 경로와 개인정보가 없습니다.

## 3. Round 2 실행 매트릭스

| 실행 | 결과 |
|---|---|
| `cargo build --release --bin sp14_host` | 성공, 경고 0 |
| `cargo test --release -- --nocapture` | 2/2 통과, 경고 0 |
| 테스트 직후 `skiff-sp14-*` 폴더 수 | 0 (추가 5회 반복도 매회 2/2, 0개) |
| `bash -n run-macbook-wave4.sh` | 문법 통과 |
| `run-macbook-wave4.sh` 실제 실행 (GNU sed 4.9, 임시 출력 폴더) | **종료 코드 1**, 1단계에서 중단, `00-prereqs.txt` 0바이트 |

빌드된 호스트를 루프백에 띄워 확인한 결과:

| 확인 | 결과 |
|---|---|
| `Tailscale-Funnel-Request` 헤더 + `/`, `/manifest.webmanifest`, `/sw.js`, `/icon.svg`, `/api/events`, `/ws`, 없는 경로 | 전부 `403` |
| `X-Skiff-Public-Funnel` 헤더 + `/sw.js` | `403` |
| 인증 업로드 1MB / 3MB / 5MB | `200` / `413` / `413` |
| 미인증 업로드 3MB | `401` |
| 페어링 코드 재사용 | `401` |
| lease 보유 기기 폐기 후 | `controller_device_id`가 null, 폐기된 기기 터미널 입력 `401`, 다른 기기 `403` |

## 4. 잔여 지적

| ID | 등급 | 내용 |
|---|---|---|
| `CLD-W4R2-001` | **BLOCKING** | `kit/run-macbook-wave4.sh:42`의 `172.x` 마스킹 식이 `|`를 구분자와 정규식 OR로 동시에 써서 sed가 `unknown option to 's'`로 실패합니다. `set -euo pipefail` 때문에 첫 `sanitize_stream` 호출에서 스크립트가 끝납니다. 이 줄만 떼어 재현했고, 구분자를 `#`으로 바꾸면 정상 동작합니다. Round 2 커밋에서 새로 들어온 줄입니다. macOS BSD sed에서는 실행하지 못했지만 구분자 해석 규칙이 같아 동일하게 실패할 것으로 봅니다. 유출은 없으나 키트 전체가 동작하지 않습니다. |
| `CLD-W4R2-002` | NON-BLOCKING | 구분자를 고친 사본으로 본 마스킹 범위의 빈틈입니다. `*.ts.net` 이름, Tailnet IPv6(`fd7a:115c:a1e0::`), `$TMPDIR` 아래 임시 워크트리 경로가 그대로 통과합니다. `$HOME`·사용자명·호스트명을 이스케이프 없이 정규식으로 써서, 짧은 사용자명이면 일반 단어까지 치환됩니다. 단어 경계가 없어 `110.2.3.4`가 `1<LAN_IP>`가 됩니다. 그리고 `$HOME`을 먼저 치환해 `<REPO_ROOT>` 규칙은 적용되지 않습니다. "전체 마스킹"이라는 `report.md` 표현과 맞지 않습니다. |
| `CLD-W4R2-003` | NON-BLOCKING | `report.md`의 "폐기 시 lease 해제"를 테스트가 단언하지 않습니다(폐기 직후 `controller_device_id`를 읽지 않고 Mac이 다시 획득). 동작은 맞습니다. 다만 해제 시 `lease_changed` 이벤트가 나가지 않아 다른 클라이언트 화면의 lease 표시는 갱신되지 않습니다. |
| `CLD-W4R2-004` | NON-BLOCKING | `kit/MACBOOK_RUNBOOK.md`가 예전 내용입니다. 결과 폴더를 `wave4-macbook-results/`와 `/tmp/...`로 적었지만 macOS에서는 `$TMPDIR` 아래에 생깁니다. 산출물 목록의 `sp13` 로그는 만들어지지 않습니다. |
| `CLD-W4R2-005` | NON-BLOCKING | `sp14_host`를 `--data-dir` 없이 실행하면 `skiff-sp14-host-<pid>` 폴더가 임시 폴더에 남습니다. Ctrl+C 경로가 `shutdown_sync`라 PTY 자식 종료와 WAL 체크포인트도 건너뜁니다(`src/bin/sp14_host.rs`). 제공 런처는 `--data-dir`를 넘기고 정리 안내를 출력합니다. |
| `CLD-W4R2-006` | NON-BLOCKING | PTY 출력 펌프가 조각마다 SQLite 연결을 새로 열고 `busy_timeout`이 없습니다(`src/lib.rs:631`). 쓰기 트랜잭션과 겹치면 터미널 이벤트가 조용히 버려질 수 있습니다. 재현하지는 않았습니다. |
| `CLD-W4R2-007` | NON-BLOCKING | `#[tokio::test]`가 기본 단일 스레드라 `tokio::join!` 4건은 병렬이 아니라 교차 실행입니다. 원자성은 뮤텍스와 트랜잭션 구조로 성립합니다. `Tailscale-Funnel-Request` 헤더도 테스트는 `/`에서만 확인합니다(정적 경로는 이번 실측으로 보완). |
| `CLD-W4R2-008` | NON-BLOCKING | 설계상 제약입니다. 페어링된 기기는 누구나 다른 기기를 폐기할 수 있고, WSS 토큰이 URL 쿼리로 전달됩니다(`public/index.html:150`). Funnel 차단은 헤더 유무에만 의존합니다. |

## 5. 독립 게이트 판정

**`FAIL_BLOCKING_FOUND`**

- Windows 호스트와 루프백 하네스 범위는 `PASS_WITH_CONSTRAINTS` 수준입니다.
- `CLD-W4R2-001` 때문에 `CLD-W4-010`이 미종결이고, `CDX-W4-001`·`CLD-W4-002`·`003`·`011`은 실행으로 확인할 수 없습니다.
- 42번 줄의 구분자만 바꾸면 차단은 풀립니다. 마스킹 범위(`CLD-W4R2-002`)는 별도로 남습니다.
- `CDX-W4-003`·`008`, `CLD-W4-007`·`009`는 원문 정의를 받아야 종결 여부를 판단할 수 있습니다.