# M0 Wave 4 Round 5 — `SP-14` 독립 검증 보고 (Claude Code)

## 1. 검증 헤더

**게이트 판정은 `PASS_WITH_CONSTRAINTS`입니다.** 지정된 검증은 전부 통과했고, 차단 수준의 발견은 없습니다.

| 항목 | 결과 |
|---|---|
| `HEAD` | `52bce208262ab1ec86b83096fade1463ddb2d968` — 일치 |
| `git status --short` / `--ignored` | 시작 시, 각 단계 후, 종료 시 모두 비어 있음 |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 |
| Rust 환경 | 매 호출마다 `scripts\env-msvc.ps1` 로드, `CARGO_TARGET_DIR`는 워크트리 밖 |
| 추적 파일 수정 | 없음 (검증용 임시 폴더·로그는 TEMP에만 만들고 모두 삭제) |

## 2. 이전 발견 종결 표

저장소에 원문이 남아 있는 ID는 `CDX-W4R4-001`, `-002`, `-003`, `-004`, `-005`, `CLD-W4R4-001`뿐입니다. 나머지 설명은 이번 과제의 매핑에서 추정한 것입니다.

| ID | 내용 (한 줄) | 근거 | 판정 |
|---|---|---|---|
| `CDX-W4R4-001` | dequeue와 `send_text` 폴링 사이에 온 취소 신호 처리 | `src/lib.rs:1201`, `:1263-1286` / `tests/cross_device_tests.rs:1043-1098` | **종결** |
| `CDX-W4R4-002` | 64개 초과 과거 이벤트 재전송 | `src/lib.rs:1397-1438` / 테스트 `:1282-1396` | **종결** |
| `CDX-W4R4-003` | 런처가 호출자 `-DataDir`를 지우지 않음 | `kit/start-windows-host.ps1:61-71`, `:126-147` | **종결** (지정 입력 기준, 잔여 `CLD-W4R5-001`) |
| `CDX-W4R4-004` | 공백+한글 경로 인자 따옴표 처리 | `kit/start-windows-host.ps1:15-40`, `:75` | **종결** (잔여 `CLD-W4R5-001`) |
| `CDX-W4R4-005` | 실제 소켓 backpressure에서 overflow 발생 증명 | 테스트 `:1256-1260` | **종결** |
| `CDX-W4R4-006` | (추정) 부모 셸 `MISSING_TOOLS`와 JSON 일치 | `kit/test-kit-sanitizer.sh:69-95` | **종결** |
| `CLD-W4R4-001` | 260개 backlog + 라이브 연속성 | 테스트 `:1380-1386` | **종결** |
| `CLD-W4R4-002` | (추정) 취소·결정성 증명 | 10회 실행 결과 동일 | **종결** |
| `CLD-W4R4-003` | (추정) sanitizer와 `missing_tools` 패리티 | `kit/test-kit-sanitizer.sh:60-67`, `:88-95` | **종결** |
| `CLD-W4R4-004` | (추정) 런처 정상·오류 종료 시 sentinel 보존 | `kit/test-windows-launcher.ps1:28-32`, `:47-49` | **종결** (잔여 `CLD-W4R5-001`, `-003`) |
| `CLD-W4R4-005` | 원문도 과제 매핑도 없음 (`git log --all --grep=W4R4` 결과 없음) | — | **원문 미확인** |

마커는 모두 실제 assertion 뒤에만 출력됩니다. `270`, `1..=270`, `overflow_drops`는 리터럴이 아니라 수신 벡터와 `ws_queue_overflow_drops` 카운터에서 나오고, 테스트는 `lib.rs:1158`의 `WS_OUTBOUND_QUEUE_CAP = 64` 상수를 그대로 가져다 씁니다.

## 3. Round 5 실행 매트릭스

| 단계 | 결과 |
|---|---|
| `test-kit-sanitizer.sh` (Git `bash.exe -lc`) | exit `0`, `SP14_KIT_SANITIZER_ALL_PASS`, `4b` 포함 전 단계 통과 |
| `test-windows-launcher.ps1` (`powershell` 5.1) | exit `0`, `SP14_WINDOWS_LAUNCHER_ALL_PASS`; 정상 실행과 포트 충돌 모두 `user-sentinel.txt` 보존, `skiff-run-*` 누수 `0` |
| `sp14_host` Release 빌드 | exit `0`, 경고 `0` |
| Release 테스트 1회차 | exit `0`, `5 passed; 0 failed`, 경고 `0` |
| Release 테스트 2회차 | exit `0`, `5 passed; 0 failed`, 경고 `0` |
| `SP14_BACKLOG_REPLAY_260` (두 회차 동일) | `delivered_events: 270`, `first_seq: 1`, `last_seq: 270`, `overflow_drops: 0` |
| 실제 소켓 backpressure (두 회차 동일) | `ws_queue_overflow_drops: 1`, 정상 클라이언트 `257`건 수신, revoke `6 ms` |
| `PrePollRevokeSink` | `test_ws_slow_sink_bounded_queue_and_cancellation` 안에서 통과 |
| `$env:TEMP`의 `skiff-sp14-*` | 시작 전 `0`, 1회차 후 `0`, 2회차 후 `0`, 종료 시 `0` |

- **빌드 경고 근거:** 런처 테스트가 먼저 빌드를 해서 지정된 빌드 명령은 0.45초짜리 캐시 적중이었습니다. 그래서 SP-14 크레이트만 외부 target에서 정리한 뒤 다시 빌드했고, 그 결과가 경고 `0`입니다.
- **추가 반복:** 지정된 2회 외에 8회를 더 돌렸고, 전부 `5/5`에 같은 수치가 나왔습니다(revoke만 5~6 ms 변동).
- **backlog 테스트의 한계:** 순서 `1..=270`, 중복·누락·drop `0`은 증명합니다. 라이브 10건이 재전송 구간과 실제로 겹쳤는지는 테스트가 강제하지 않습니다.
- **문서 대조:**
  - `report.md`의 수치(`5/5`, `270`, `overflow 1`, `6 ms`, 경고 `0`)와 `raw/` 로그 4종은 제 실행 결과와 일치합니다.
  - 물리 MacBook / iPhone / Direct-DERP는 `report.md:6`과 `ADR-014:3,19`에 `Blocked`로, ADR-014는 `Proposed`로 유지됩니다.
  - `MACBOOK_RUNBOOK.md`에는 물리 검증 통과 주장이 없지만 `Blocked` 문구도 없고, 71행이 실제 동작과 다릅니다(`CLD-W4R5-002`).
- **개인정보:** SP-14 추적 파일과 ADR-014에 실제 사용자명·개인 경로·이메일·실제 Tailnet 주소는 없습니다(테스트 픽스처와 문서용 대역만 있음).

## 4. 잔여 발견

| ID | 분류 | 등급 | 내용 |
|---|---|---|---|
| `CLD-W4R5-001` | Product Hardening | NON-BLOCKING | `-DataDir`가 `\`로 끝나면 런처가 `skiff-run-*`를 지우지 않고 exit `0`으로 끝납니다. |
| `CLD-W4R5-002` | Invalid Technical Evidence (문서 정확성) | NON-BLOCKING | 런북 71행의 "`%TEMP%\skiff-sp14-live-host` 자동 삭제"가 실제 동작과 다릅니다. |
| `CLD-W4R5-003` | Invalid Technical Evidence (약한 assertion) | NON-BLOCKING | 런처 테스트의 포트 충돌 케이스가 실패 사유를 확인하지 않습니다. |
| `CLD-W4R5-004` | Maintainability / Optimization | NON-BLOCKING | WS 재전송이 상한 검사 전에 전체 이벤트를 메모리로 읽습니다. |

- **`CLD-W4R5-001`** (`kit/start-windows-host.ps1:65`, `:135`)
  - 원인: `Resolve-Path`가 끝 `\`를 유지해서 `Split-Path -Parent` 비교가 어긋나고, "ownership guard mismatch" 경고만 남깁니다.
  - 재현: 끝에 `\`를 붙인 공백+한글 경로로 실행하니 `skiff-run-*`가 남았습니다. PowerShell 탭 자동완성이 `\`를 붙이므로 흔한 입력입니다.
  - 영향: 호출자 파일은 보존됩니다(안전한 쪽으로 실패). 남는 것은 SQLite(토큰은 해시), 일회용 인증서, 페어링 코드가 찍힌 `host-stdout.log`입니다.
  - `report.md:37`의 "정상/오류 종료 시 정리" 서술과도 어긋납니다. 회귀 테스트에는 이 입력이 없습니다.
- **`CLD-W4R5-002`** (`kit/MACBOOK_RUNBOOK.md:71`)
  - 기본 `-DataDir`로 실행하면 `skiff-run-*`만 지워지고 `skiff-sp14-live-host` 폴더는 빈 채로 남습니다(직접 확인 후 제가 삭제).
  - 런북 Step A 흐름대로 하면 TEMP에 `skiff-sp14-*` 폴더가 하나 남습니다. 위 "잔여 0"은 cargo 테스트 기준입니다.
  - Ctrl+C 경로의 정리는 비대화형 환경이라 검증하지 못했습니다.
- **`CLD-W4R5-003`** (`kit/test-windows-launcher.ps1:41-42`)
  - exit 코드가 0이 아닌지만 보고 `$failOut`은 보지 않아, 빌드 실패 같은 다른 이유로 실패해도 통과합니다.
  - 독립 확인 결과 현재 동작은 올바릅니다: "already in use" 메시지, 빌드 전 실패, 없는 `-DataDir`는 만들지 않음.
- **`CLD-W4R5-004`** (`src/lib.rs:1355-1380`)
  - `LIMIT` 없이 `since` 이후 전부를 읽은 뒤 `MAX_WS_REPLAY_EVENTS = 2000` 초과를 검사합니다. 이력이 길면 DB 락을 쥔 채 메모리를 크게 씁니다.

## 5. 독립 게이트 판정 — Track B (`SP-14` Windows & Package)

**`PASS_WITH_CONSTRAINTS`**

제약:
1. 물리 MacBook / 실제 iPhone Safari-PWA / Tailscale Direct-DERP / 재부팅은 계속 `Blocked`이고, `ADR-014`는 `Proposed`입니다. Windows 결과는 이 범위를 증명하지 않습니다.
2. `CLD-W4R4-005`는 원문을 찾지 못해 종결로 확인하지 못했습니다.
3. 물리 장비 실행 전에 `CLD-W4R5-001`과 `-002`를 고치기를 권장합니다. 런북대로 실행하는 사용자가 바로 겪는 경로입니다.