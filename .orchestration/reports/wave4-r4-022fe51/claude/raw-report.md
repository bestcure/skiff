## 1. 검증 헤더

**Track B 판정은 `FAIL_BLOCKING_FOUND`입니다.** 지시된 실행 항목은 모두 통과했지만, R4가 새로 넣은 bounded queue가 WS 백로그 재생을 깨뜨리는 회귀를 재현했습니다.

| 항목 | 결과 |
|---|---|
| `HEAD` | `022fe513a4a805619f986d7136d1262be74ef8e5` 일치 (`spike/m0-wave4` 포함) |
| `git status --short` / `--ignored` | 둘 다 비어 있음 (검증 전·후 동일) |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 |
| 추적 파일 수정 | 없음 |

## 2. 선행 지적 종결 표

선행 지적 원문은 워크트리와 커밋 본문에 없습니다. `CLD-W4R3-002/003/005` 세 건은 ID조차 저장소에 등장하지 않아, 과제의 감사 항목에 대응시킨 **추정**입니다.

| ID | 내용 (근거 위치) | 판정 |
|---|---|---|
| `CDX-W4R3-001` / `CLD-W4R3-001` | heredoc/stdin 충돌 없는 독립 UTF-8 sanitizer (`spikes/m0/SP-14/kit/sanitize_log.py`, `kit/test-kit-sanitizer.sh`) | 종결: 실행 exit `0`, 8개 요구 모두 통과 |
| `CDX-W4R3-002` | 큐 상한 64와 막힌 `send_text` 즉시 취소 (`src/lib.rs:1201-1281`, `tests/cross_device_tests.rs:887-1042`) | 종결: `Arc<Notify>` 동기화, sleep 없음, `Revoked`/`HostShutdown`/`QueueOverflow` 각각 250ms 안에 Close 확인 |
| `CDX-W4R3-003` | shutdown과 열린 WSS Close/EOF를 단일 1.5s 기한으로 묶음 (`tests/cross_device_tests.rs:779-800`) | 종결: 프로브에서 이 소켓은 31건 재생·overflow 0으로, shutdown에 의한 종료임을 확인 |
| `CLD-W4R3-004` | 컨트롤러 폐기 후 최신 `lease_changed`가 `controller_device_id: None` (`src/lib.rs:458-476`, `tests/cross_device_tests.rs:692-706`) | 종결 |
| `CLD-W4R3-002` (추정) | 실제 TCP/WSS flood에서 정상 클라이언트 격리 (`tests/cross_device_tests.rs:1044-1218`) | 격리는 종결, 폐기 증거는 `CLD-W4R4-002` 참조 |
| `CLD-W4R3-003` (추정) | Windows 런처의 포트 충돌 가드와 TCP 헬스체크 (`kit/start-windows-host.ps1:14-19, 65-73`) | 종결: 루프백 실구동으로 확인 |
| `CLD-W4R3-005` (추정) | 런북·체크리스트 경로와 보고서 주장 범위 (`kit/MACBOOK_RUNBOOK.md`, `kit/IPHONE_CHECKLIST.md`, `report.md:6, 35`) | 종결: 경로가 `spikes/m0/SP-14/kit/...`와 일치, 물리 기기와 Direct/DERP는 "Blocked — Pending Physical Hardware"로만 기재 |

## 3. Round 4 실행 매트릭스

| 실행 | 결과 |
|---|---|
| `test-kit-sanitizer.sh` (Git Bash) | exit `0`, `SP14_KIT_SANITIZER_ALL_PASS` |
| `cargo build --release --bin sp14_host` | exit `0`, 경고 `0` |
| Release 테스트 1회차 | 4/4 통과, 경고 `0`, 정상 클라이언트 257건 수신, 정체 기기 폐기 7ms, overflow 1 |
| Release 테스트 2회차 | 4/4 통과, 경고 `0`, 257건, 6ms, overflow 1 |
| `$env:TEMP`의 `skiff-sp14-*` | 각 회차 후와 최종 모두 `0` |

- 과제에 적힌 `test_cross_device_protocol_and_failover`라는 테스트는 없습니다. 실제 이름은 `cross_device_integration_end_to_end_windows_harness`이며 통과했습니다.
- `raw/` 로그 3개와 `report.md`에서 사용자명·호스트명·드라이브 경로·이메일은 검출되지 않았습니다.

**보조 실증 (필수 매트릭스와 별개, 저장소 밖 임시 위치에서 실행 후 삭제)**
- **런처 실구동:** `start-windows-host.ps1`을 `127.0.0.1`의 빈 포트로 띄웠습니다.
  - 헬스체크 통과, 페어링 코드 4줄, 인증서 DER 생성.
  - 같은 포트로 재실행하면 빌드 전에 "already in use"로 exit `1`.
  - 호스트 종료 후 데이터 폴더 삭제.
- **백로그 프로브:** SP-14 사본에 프로브 테스트를 추가해 multi-thread 런타임에서 `since=0` 재접속을 3회씩 시도했습니다.

| 백로그 이벤트 수 | 수신 | 서버 종료 | overflow 누적 |
|---|---|---|---|
| 60 | 60 (3/3) | 없음 | 0 |
| 260 | 0 (3/3) | 매번 종료 | 1 → 2 → 3 |

## 4. 잔여 지적

| ID | 등급 | 내용 |
|---|---|---|
| `CLD-W4R4-001` | **BLOCKING** | WS 백로그 재생 overflow 회귀 (`src/lib.rs:1361-1380`) |
| `CLD-W4R4-002` | NON-BLOCKING | flood 테스트가 실제 소켓의 폐기 teardown을 증명하지 않음 (`tests/cross_device_tests.rs:1172-1214`) |
| `CLD-W4R4-003` | NON-BLOCKING | `00-summary.json`의 `missing_tools`가 항상 빈 배열 (`kit/run-macbook-wave4.sh:102-127`) |
| `CLD-W4R4-004` | NON-BLOCKING | 런처의 `-DataDir` 통째 삭제와 공백 경로 인자 (`kit/start-windows-host.ps1:85, 33, 44, 70`) |
| `CLD-W4R4-005` | NON-BLOCKING (미검증) | iPhone 인증서 신뢰 경로의 실효성 (`kit/IPHONE_CHECKLIST.md:15`) |

**`CLD-W4R4-001` 상세**
- 백로그를 await 없이 `try_send`로 64칸 큐에 밀어 넣습니다. 큐보다 큰 백로그는 `QueueOverflow`로 끊기고, `snapshot_required`도 보내지 않습니다.
- 직전 라운드(`3ee7740`)는 백로그를 소켓에 직접 썼으므로, 이번 라운드의 수정이 만든 회귀입니다.
- 60건에서는 재현되지 않고 260건에서 재현됩니다. writer가 동시에 비우기 때문에 정확한 임계는 고정되지 않습니다.
- 커밋된 e2e는 31건만 재생해서 이 경로를 잡지 못합니다.
- PWA(`public/index.html:170`)는 `onclose`에서 커서를 갱신하지 않고 1.2초마다 재접속합니다. 화면이 보이는 채로 연결이 끊겨 수십 건 이상 밀리면 "Reconnecting..."에서 빠져나오지 못합니다.
- 페이지 로드, 페어링, `visibilitychange`는 HTTP 동기화를 먼저 하므로 영향이 없습니다.

**`CLD-W4R4-002` 상세**
- 정체 세션은 flood 중 overflow 경로로 종료된 것으로 보입니다(overflow 1). 폐기 시점의 `<1s`는 HTTP 호출과 401만 잽니다.
- `ws_stalled`는 shutdown 전에 drop되고(1210행), overflow 값은 출력만 하고 단언하지 않습니다.
- 막힌 전송 중 `Revoked` 취소는 `BlockingTestSink`로만 증명됩니다. `report.md:26` 문구 자체는 사실과 일치합니다.

**`CLD-W4R4-003` 상세**
- `MISSING_TOOLS+=`가 파이프라인 서브셸 안에서 실행되어 값이 사라집니다.
- 실증: `00-prereqs.txt`에는 `MISSING_TOOL=xcode-select`가 있는데 JSON은 0건이었습니다.
- `kit/test-kit-sanitizer.sh:60`은 `prereqs_collected`와 `arch`만 단언해서 이를 놓칩니다.

**`CLD-W4R4-004` 상세**
- `finally`가 사용자가 준 `-DataDir`을 통째로 재귀 삭제합니다. 기존 폴더를 지정하면 내용이 사라집니다.
- `Start-Process` 인자를 따옴표 없이 넘겨, 경로에 공백이 있으면 깨집니다.
- 헬스체크 문구는 "TCP/TLS"지만 실제로는 TCP 연결만 확인합니다.

**`CLD-W4R4-005` 상세**
- `rcgen 0.13`의 `generate_simple_self_signed` 기본 인증서가 iOS의 유효기간·EKU·CA 요건을 충족하는지 확인하지 못했습니다.
- 물리 기기 실행 전에 확인이 필요합니다.

범위 밖 메모: `kit/MACBOOK_RUNBOOK.md:51`의 clone URL에 계정 핸들이 들어 있습니다.

## 5. 독립 게이트 판정 — Track B (`SP-14` Windows & Package)

**`FAIL_BLOCKING_FOUND`**

- sanitizer, 빌드, 2회 결정적 테스트, 임시 폴더 0, 런처, 문서 경로, 보고서 주장 범위는 모두 통과했습니다.
- 다만 `CLD-W4R4-001`은 이번 라운드가 넣은 bounded queue가 기존 WS 커서 재개를 깨뜨린 재현된 회귀라서 BLOCKING으로 분류했습니다.
- 이 분류는 제 판단입니다. 이를 NON-BLOCKING으로 수용한다면 판정은 `PASS_WITH_CONSTRAINTS`가 되고, 제약은 물리 기기 실행 전 `CLD-W4R4-001` 수정입니다.
- 권장 수정: 백로그가 큐 상한을 넘으면 `snapshot_required`로 대체하거나 await 기반 `send`로 재생하고, 상한 초과 백로그 재접속 회귀 테스트를 추가합니다.