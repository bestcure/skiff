# M0 Wave 3 Round 2 독립 재검증 결과

판정은 **`PASS_WITH_CONSTRAINTS`** 입니다. 다섯 스파이크가 모두 재현 실행에서 통과했고 BLOCKING 지적은 없으며, NON-BLOCKING 잔여 지적 12건이 있습니다.

## 1. Verification Header

| 항목 | 결과 |
|---|---|
| HEAD | `7efb57ce69d5d8d1e953319dccf78feb78d2d71f` 일치 (시작·종료 모두) |
| 작업 트리 | `git status --short`, `--ignored` 모두 0행 (시작·각 단계 후·종료) |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 |
| 하드웨어 | AMD Ryzen 5 5600G (6C/12T), RAM 47.3 GB, Windows 11 Pro 10.0.26300 x86_64 |
| 도구 | rustc/cargo 1.100.1, git 2.52.0.windows.1, Node v24.13.0, pnpm 10.33.0, Playwright 1.66.0, Edge 159.0.4402.55 |
| 실행 방식 | `scripts\env-msvc.ps1` 소싱, `CARGO_TARGET_DIR`는 워크트리 밖, 전부 순차 실행 |
| 지시와 다르게 한 점 | 모든 cargo 명령에 `--locked`를 붙였습니다(`Cargo.lock` 변경 없음). 진단 출력은 `<TEMP>` 복사본에만 넣었고 추적 파일은 수정하지 않았습니다. |
| 스크래치 | `<TEMP>` 아래 ASCII 폴더만 사용했고 종료 시 전부 삭제, 잔류 프로세스 0 |

## 2. Prior Finding Closure Table

이전 라운드 지적 원문은 어느 브랜치에도, `.orchestration/FINDING_REGISTER.md`에도 없습니다. 아래 매핑은 이번 과제 지시문과 코드 주석을 근거로 했고, "추정"은 과제문의 나열 순서로 대응시킨 것입니다.

| ID | 내용 (위치) | 매핑 근거 | 결과 |
|---|---|---|---|
| `CLD-W3-001` | gix worktree add/remove 실증 (`spikes/m0/SP-10-gix-probe/src/main.rs:596`) | 과제문 | **Closed** — add 성공, dirty 제거 거부, clean 제거 성공 |
| `CLD-W3-002` | 동시 flood와 Critical lane, TruncationMarker (`spikes/m0/SP-12/src/main.rs:263`) | 추정 | **Closed(잔여)** — 마커 수신, 누락 수 18304 = 집계 18304. R2-007 참조 |
| `CLD-W3-003` | Semaphore 조절 4→1→중지 (`SP-12/src/main.rs:358`) | 추정 | **Closed(잔여)** — peak 4/1, 12/12 join. R2-007 참조 |
| `CLD-W3-004` | 4-PTY 자식 프로세스 메모리 분리 (`SP-12/src/main.rs:434`) | 추정 | **Closed** — 자식 4개 생존, 런타임 +0.227 MB, 자식 합계 29.59 MB Private |
| `CLD-W3-005` | ADE / loopback / 60ms 릴레이 분리 (`SP-12/src/main.rs:503`) | 추정 | **Closed(잔여)** — p50 0.017 / 2.805 / 77.644 ms, 상수 덧셈 없음. R2-006 참조 |
| `CLD-W3-006` | JoinSet soak 추적 (`SP-12/src/main.rs:646`) | 추정 | **Closed** — 3836/3836 join, orphan 0, Private −0.043 MB |
| `CLD-W3-012` | SP-13 스크래치 정리 (`spikes/m0/SP-13/tests/recovery_tests.rs:145`) | 추정 | **Closed(잔여)** — 9회 실행 후 `<TEMP>\skiff-sp13` 없음. R2-011 참조 |
| `CDX-W3-001` | 동시 페어링 device_id 충돌 (`spikes/m0/SP-06/src/lib.rs:582`) | 코드 주석 | **Closed** — 8개 모두 고유, 진단 출력으로 UUIDv4 형태 확인 |
| `CDX-W3-002` | 복사한 인증서 + 다른 개인키 TLS 실패 (`SP-06/tests/remote_protocol_tests.rs:201`) | 추정 | **Closed(잔여)** — 실제 오류는 `invalid peer certificate: BadSignature`. R2-001 참조 |
| `CDX-W3-003` | 공인 IP bind 거부, Funnel 거부 (`SP-06/src/lib.rs:90`, `:483`) | 추정 | **Closed** — `8.8.8.8` 정책 거부, `/api/host-info`·`/api/pairing/complete` 403 (실제 bind가 아닌 정책 검증) |
| `CDX-W3-004` | 4000ms 정지 writer의 폐기 시 취소 (`SP-06/tests/remote_protocol_tests.rs:532`) | 코드 주석 | **Closed** — 1초 안에 Close 수신 (정지는 서버 쪽 `sleep` 모사) |
| `CDX-W3-005` | 전송 전 localStorage 초안 보존 (`spikes/m0/SP-07/public/app.js:336`) | 코드 주석 | **Closed(잔여)** — abort 후 큐 1건 보존, 복구 후 `[]`, 사용자 메시지 2건. R2-004 참조 |
| `CDX-W3-006` | 6-프로세스 배타 잠금 경합 (`SP-13/tests/recovery_tests.rs:31`) | 코드 주석 | **Closed** — 승자 1, 패자 5(exit 3) |
| `CDX-W3-007` | 단일 읽기 staging 복원 (`spikes/m0/SP-13/src/lib.rs:418`) | 코드 주석 | **Closed(잔여)** — 해시 불일치 시 대상 미생성. R2-009 참조 |
| `CDX-W3-008` | 별도 UI 프로세스 종료, mid-tx 강제 종료 (`SP-13/tests/recovery_tests.rs:67`, `:222`) | 코드 주석 (SP-06 테스트 `:437`에도 같은 ID가 쓰임) | **Closed(잔여)** — 런타임 생존, tick 증가, `interrupted` 전환. R2-008 참조 |
| `CDX-W3-009` | double-rAF 페인트 라벨 (`spikes/m0/SP-12/browser-bench/bench.mjs:43`) | 추정 | **Closed** |
| `CDX-W3-010` | 추적된 `raw/sp12-bench.log`, 초기 목표 불변 | 추정 | **Closed** — 로그 추적됨, 목표 50MB/200MB/1.5s/500ms 그대로 |
| `CDX-W3-011` | 500-OID parity를 commit-graph 전후로 assert (`SP-10-gix-probe/src/main.rs:414`, `:445`) | 과제문 | **Closed** — 전후 모두 `true` |
| `CDX-W3-012` | skewed-merge `DateOrder` 정확 일치와 대체 정렬 불일치 (`main.rs:485`) | 과제문 | **Closed** — DateOrder 정확·집합 일치, TopoOrder·ByCommitTime 불일치 |
| `CDX-W3-013` | 색상 `#17171c`/`#c5c8ed`, Demo Fixture 알림, iPhone `Blocked` 고지 (`SP-07/public/styles.css:2`, `SP-07/report.md:14`) | 추정 | **Closed** — 배경 `rgb(23, 23, 28)`, `--accent` `#c5c8ed`, 승인 목록은 `textContent`만 사용 |

## 3. Round 2 Execution Matrix

| 대상 | 실행 | 결과 | 주요 실측 |
|---|---|---|---|
| `SP-10-gix-probe` (gix와 git CLI 비교) | Release 빌드(경고 0) 후 exe 실행, 스크래치 `<TEMP>\sp10-gix-r2` | **PASS** (exit 0, 73초) | 50-repo dirty 10/10. 100k 첫 500개 gix/CLI: commit-graph 전 1461.9/441.7 ms, 후 9.5/65.0 ms. 스크래치 자체 삭제, 기본 폴더 미생성. 고유 크레이트 125개, 라이선스 집합이 보고서와 일치(MPL-2.0은 `uluru` 1개) |
| `SP-06` (HTTPS/WSS 원격 프로토콜) | `cargo test --release` | **PASS 3/3**, 경고 0 | TLS 명령 RTT 3.133 ms |
| `SP-07 (Emulation / iPhone Blocked)` | `sp06_test_host` 빌드 → `<TEMP>\sp07-r2` 복사 → `pnpm install --frozen-lockfile` → Playwright | **PASS 1/1** (에뮬레이션 한정) | 실기기 iPhone은 보고서에 `Blocked`로 명시됨 |
| `SP-12` (성능·자원 조절) | `sp12-perf-bench.exe --soak-secs 15`, 이어서 `node bench.mjs` 2회 | **PASS** (모두 exit 0) | 런타임 idle 6.914 MB WS. 브라우저 1차: 971 MB, 스크롤 p99 398.2 ms, 프리뷰 +228 MB. 2차: 826.7 MB, p99 31.6 ms, +90.5 MB. DOM 22행 유지 |
| `SP-13 (Windows / POSIX Blocked)` (복구·잠금) | `sp13_worker` 빌드 후 `cargo test --release` | **PASS 2/2**, 경고 0, 추가 반복 8/8 | POSIX/macOS는 보고서에 `Blocked`로 명시됨 |
| `SP-08-security-probe` (유지 확인) | 실행하지 않음, diff만 확인 | **불변** | `ba91b41` 이후 diff 0. `REWORK_REQUIRED` 유지, `L2`/`L3` `Not Verified` 문구 존재 |
| 위생·가드레일 | 전체 추적 파일 스캔 (양성 대조로 패턴 검증) | **PASS** | 사용자 경로·OS 사용자명·비밀값 0건, `apps/`·`crates/`·`packages/` 없음, `ADR-010`~`013` 모두 `Proposed` |

SP-08 보고서의 자체 판정 문구는 `Feasible (3/3 …)`이고, `Passed with Constraints`라는 문자열은 저장소 어디에도 없습니다. 그 라벨은 게이트 쪽 판정으로 보이며 파일로는 확인하지 못했습니다.

## 4. Residual / New Findings

모두 **NON-BLOCKING**입니다.

| ID | 구분 | 내용 (위치) |
|---|---|---|
| `CLD-W3R2-001` | NON-BLOCKING | rogue 인증서 단언이 `is_err()`뿐이라, 서명 검증이 깨져도 WS 업그레이드 실패로 통과합니다. 지금은 실제로 `BadSignature`로 실패합니다. 오류 종류를 단언해야 합니다. (`SP-06/tests/remote_protocol_tests.rs:224`) |
| `CLD-W3R2-002` | NON-BLOCKING | UUIDv4 형식은 단언이 없고 고유성만 봅니다. (`SP-06/tests/remote_protocol_tests.rs:527`) |
| `CLD-W3R2-003` | NON-BLOCKING | `THIRD_PARTY_NOTICES.md`에 `uluru`/MPL-2.0 항목이 없는데 보고서는 그 파일에 고지가 있는 것처럼 읽힙니다. (`SP-10-gix-probe/report.md:7`) |
| `CLD-W3R2-004` | NON-BLOCKING | dedup 증거가 클라이언트의 고의 이중 전송(`verifyDedupRetry: true`가 모든 초안에 붙음)에서 나옵니다. 실측은 POST 2회, `command_id` 1종이었습니다. 요청은 호스트에 닿았으나 응답이 유실되는 경우는 검증되지 않았습니다. (`SP-07/public/app.js:262`, `:338`) |
| `CLD-W3R2-005` | NON-BLOCKING | 테스트는 `#draft-count` DOM만 단언하고 localStorage를 직접 보지 않으며, 새로고침 후 생존도 보지 않습니다. `context.setOffline(false)`는 효과 없는 호출입니다. (`SP-07/tests/mobile-pwa.spec.mjs:109`, `:113`) |
| `CLD-W3R2-006` | NON-BLOCKING | 60ms 릴레이는 연결당 1회 지연이지 왕복마다의 RTT가 아닙니다. 실제 60ms RTT 링크는 TCP·TLS·HTTP 왕복이 겹쳐 더 큽니다. 보고서의 "WAN relay transport delay" 표현을 "연결당 60ms 설정 지연"으로 고쳐야 합니다. (`SP-12/src/main.rs:621`, `SP-12/report.md:28`) |
| `CLD-W3R2-007` | NON-BLOCKING | Critical lane은 별도 채널·별도 소비자라 flood와 경합하지 않고, 두 작업이 시간상 겹쳤다는 계측도 없습니다. "0 killed"는 전부 join한 뒤의 `spawned − joined`라 항상 0입니다. soak의 "events"는 빈 합산 루프 횟수입니다. (`SP-12/src/main.rs:336`, `:413`, `:659`) |
| `CLD-W3R2-008` | NON-BLOCKING | 보고서는 `BEGIN IMMEDIATE`라고 하지만 워커는 `conn.transaction()`이고 rusqlite 0.34 기본값은 `Deferred`입니다(소스로 확인). 코드 분석상 미커밋 프레임은 WAL에 쓰이지 않았을 가능성이 높아, "WAL 롤백"보다 "미커밋 트랜잭션 소실"이 정확합니다. (`SP-13/src/bin/sp13_worker.rs:28`, `SP-13/report.md:16`) |
| `CLD-W3R2-009` | NON-BLOCKING | 복원 게시가 삭제 후 rename이라 원자적이지 않습니다. wal/shm 정리 경로는 `with_extension` 때문에 `restored.sqlite.sqlite.staging-wal`이 되어 실제 파일명과 다릅니다(체크포인트가 지워 주어 지금은 무해). (`SP-13/src/lib.rs:457`~`462`) |
| `CLD-W3R2-010` | NON-BLOCKING | `ERROR_ACCESS_DENIED` fail-closed가 "Empirically Verified" 표에 있지만 이를 실행하는 테스트가 없습니다. (`SP-13/report.md:15`, `SP-13/src/lib.rs:86`) |
| `CLD-W3R2-011` | NON-BLOCKING | 두 테스트가 병렬로 돌면서 공유 부모 `<TEMP>\skiff-sp13`를 각자 삭제합니다. 9회 모두 통과해 잠재 위험만 있습니다. (`SP-13/tests/recovery_tests.rs:146`, `:333`) |
| `CLD-W3R2-012` | NON-BLOCKING | 증거·수치 품질 문제입니다. `raw/gix-probe.log`의 `transitive_licenses=` 행에 트리 글리프와 중복이 섞여 있고 실행 명령은 기록되지 않았습니다. 50-repo gix warm p50은 601.9 ms로, 보고서의 346.76 ms와 SP-12 보고서의 "sub-350ms"가 재현되지 않았습니다. no-commit-graph 전체 카운트는 gix 332.9 ms, CLI 485.0 ms로 보고서와 우열이 반대였습니다. SP-12 빌드에는 `dead_code` 경고 1건이 있습니다(추적 로그에 그대로 있음). (`SP-10-gix-probe/raw/gix-probe.log:5`, `SP-10-gix-probe/report.md:17`, `:19`, `SP-12/report.md:30`, `SP-12/src/main.rs:259`) |

## 5. Independent Gate Verdict

**`PASS_WITH_CONSTRAINTS`**

- 초기 목표는 바뀌지 않았고, Warm 500ms 미달과 브라우저 트리 200MB 초과는 보고서에 그대로 공개돼 있습니다.
- 유지되는 제약: 실기기 iPhone `Blocked`, POSIX/macOS `Blocked`, 실제 Tailscale·Funnel 경로 미검증, 정식 `SP-08` `REWORK_REQUIRED`와 `L2`/`L3` `Not Verified`, `ADR-010`~`013` `Proposed`.
- 권장: `CLD-W3R2-001`(단언 강화)과 `-003`·`-006`·`-008`(보고서 문구 정정)은 최종 M0 ADR 승인 전에 고치는 것이 좋습니다.