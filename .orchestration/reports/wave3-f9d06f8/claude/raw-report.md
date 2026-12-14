# M0 Wave 3 Round 3 독립 재검증 보고서 (Claude Code)

## 1. Verification Header

| 항목 | 결과 |
|---|---|
| `HEAD` | `f9d06f8c1f50bee1f4830b4b714e263e46a0d945`와 일치 |
| `git status --short` / `--ignored` | 시작 시, 각 실행 직후, 종료 시 모두 비어 있음 |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 |
| 추적 파일 수정 | 없음 |
| 임시 폴더 | `<TEMP_DIR>`(순수 ASCII) 아래 `sp07-r3`, `skiff-r3-verify`만 사용했고 모두 삭제함. 잔여 폴더·고아 프로세스 0 |
| 실행 방식 | 모두 순차 실행, 각 스위트 1회. 매 Rust 명령 전에 `scripts\env-msvc.ps1` 적용 |

Round 2 발견 사항의 정의는 이 워크트리에 없어서, 메인 체크아웃의 미추적 Round 2 보고서(`.orchestration/reports/wave3-7efb57c/`)를 읽기 전용으로 참조했습니다. 같은 커밋에 대한 Codex Round 3 보고서는 열지 않았습니다.

## 2. Prior Finding Closure Table

Codex 발견 사항 4건은 모두 닫혔습니다.

| ID | 내용 | 판정 | 근거 |
|---|---|---|---|
| `CDX-W3R2-001` | 재연결 flush가 새로 쌓인 초안을 지움 | **닫힘** | `spikes/m0/SP-07/public/app.js:255-285`가 flush 중복 진입을 막고, 승인된 `command_id`만 최신 큐에서 제거합니다. 테스트(`tests/mobile-pwa.spec.mjs:111-144`)가 Draft A 전송 중 Draft B 중단 후 `skiff_sp07_offline_draft_queue`에 B 1건이 남는지, 복구 후 큐 0건·메시지 3건인지 단언하며 통과했습니다. 이전 코드였다면 큐가 0건이 되어 실패하는 구조입니다. |
| `CDX-W3R2-002` | 복원이 게시 전에 기존 DB를 삭제함 | **닫힘 (잔여 `CLD-W3R3-001`)** | `spikes/m0/SP-13/src/lib.rs:428-519`가 `.restore.lock` 독점 핸들, PID+시각 고유 staging, `MoveFileExW(REPLACE_EXISTING \| WRITE_THROUGH)`를 씁니다. 테스트(`tests/recovery_tests.rs:300-329`)가 잘못된 해시일 때 sentinel 보존과 정상 복원 시 sentinel 소멸을 모두 단언합니다. |
| `CDX-W3R2-003` | 위조 인증서 테스트가 TLS 거부를 증명하지 못함 | **닫힘 (잔여 `CLD-W3R3-003`)** | `spikes/m0/SP-06/tests/remote_protocol_tests.rs:226-243`이 `TlsConnector::connect`를 직접 호출해 서명 계열 오류를 단언하고, 일치 키 대조군은 `Ok`를 요구합니다. 검증기는 실제 `rustls` 서명 검증에 위임합니다(`:57-86`). |
| `CDX-W3R2-004` | 스트리밍 벤치가 화면 밖 추가를 측정함 | **닫힘** | `spikes/m0/SP-12/browser-bench/bench.mjs:54`가 하단으로 스크롤한 뒤 렌더하고, `:138-141`이 마지막 행의 `stream-token-29`를 확인합니다. 보고서는 "frame-based paint proxy"로 정정됐습니다. |

Claude 발견 사항 12건(모두 Round 2에서 NON-BLOCKING)은 7건이 닫혔고, 3건이 부분 해소, 2건이 미해소입니다.

| ID | 내용 | 판정 | 근거 |
|---|---|---|---|
| `CLD-W3R2-001` | rogue 인증서 단언이 `is_err()`뿐 | **닫힘** | 위 `CDX-W3R2-003`과 같습니다. |
| `CLD-W3R2-002` | UUIDv4 형식 단언 없음 | **미해소** | Round 3 diff는 SP-06 테스트의 TLS 블록만 바꿨습니다. |
| `CLD-W3R2-003` | `uluru`/MPL-2.0 고지가 이미 있는 것처럼 읽힘 | **부분 해소** | `spikes/m0/SP-10-gix-probe/report.md:7`은 "`gix` 선택 시 추가"로 조건부가 됐습니다. `:30`은 여전히 고지 파일을 현재형으로 언급하는데, `THIRD_PARTY_NOTICES.md`에는 `uluru` 항목이 없습니다. |
| `CLD-W3R2-004` | dedup 증거가 클라이언트의 고의 이중 전송에서 나옴 | **미해소** | `app.js:352`가 여전히 모든 초안에 `verifyDedupRetry: true`를 붙입니다. `SP-07/report.md`와 `ADR-011`은 Round 3에서 바뀌지 않았습니다. |
| `CLD-W3R2-005` | `localStorage` 직접 단언 없음, 무효한 `setOffline(false)` 호출 | **부분 해소** | `localStorage` 직접 단언이 추가되고 무효 호출이 제거됐습니다. 새로고침 후 생존 검증은 여전히 없습니다. |
| `CLD-W3R2-006` | 60ms 릴레이는 연결당 1회 지연 | **닫힘** | `SP-12/report.md:28`과 `ADR-012`가 "per-connection `60ms`"와 실제 WAN 다중 RTT 한계를 적었습니다. 코드(`src/main.rs:615-622`)와 일치합니다. |
| `CLD-W3R2-007` | Critical lane 비경합, "0 killed" 항등, soak "events" 의미 | **부분 해소** | `ADR-012`는 "alongside"로 완화됐습니다. `SP-12/report.md:27`의 "competing Critical lane"·"`0` killed"와 `:29`의 "events"는 그대로입니다. |
| `CLD-W3R2-008` | 보고서는 `BEGIN IMMEDIATE`, 코드는 Deferred | **닫힘** | `spikes/m0/SP-13/src/bin/sp13_worker.rs:28-30`이 `TransactionBehavior::Immediate`를 씁니다. 보고서도 "discarded/rolled back"으로 정정됐습니다. |
| `CLD-W3R2-009` | 삭제 후 rename, sidecar 경로 오류 | **닫힘 (잔여 `CLD-W3R3-001`)** | 원자 교체로 바뀌었고 sidecar 경로가 `<staging>-wal`/`-shm`으로 정확해졌습니다(`lib.rs:486-487`). |
| `CLD-W3R2-010` | `ERROR_ACCESS_DENIED`가 실측처럼 표기됨 | **닫힘** | `SP-13/report.md:15`가 "code-verified", `:30`이 "verified by inspection", `ADR-013`이 "inspected rather than triggered"로 표기합니다. |
| `CLD-W3R2-011` | 두 테스트가 공유 임시 부모 폴더를 서로 삭제 | **닫힘** | 테스트별 `skiff-sp13-<name>-<pid>` 격리 폴더를 쓰고(`recovery_tests.rs:14`) 공유 부모 삭제가 없어졌습니다. 실행 후 잔여 0입니다. |
| `CLD-W3R2-012` | gix 증거·수치 품질, SP-12 `dead_code` 경고 | **부분 해소** | SP-12 경고는 0이 됐고 "~602 ms under host contention" 주석이 추가됐으며 "sub-350ms"는 삭제됐습니다. gix 보고서의 수치 행과 `raw/gix-probe.log`는 Round 3에서 바뀌지 않았습니다. |

## 3. Round 3 Execution Matrix

| 대상 | 실행 | 결과 |
|---|---|---|
| **`SP-06`** | `cargo test --release … -- --nocapture` | **3/3 통과, 경고 0** |
| **`SP-07` (Emulation / iPhone Blocked)** | `sp06_test_host` 빌드 → `<TEMP_DIR>\sp07-r3` 복사 → `pnpm install --frozen-lockfile` → `pnpm exec playwright test` | **1 passed (6.3s)**, 설치·테스트 모두 exit 0. 폴더 삭제 완료. 실제 iPhone Safari/PWA는 Blocked 유지 |
| **`SP-12`** | `cargo test --release`, `cargo build --release` → `sp12-perf-bench.exe --soak-secs 10` → 임시 복사본의 `browser-bench/bench.mjs` | **컴파일 경고 0, 두 벤치 모두 exit 0**. `stream-token-29` 단언 통과. 목표값 `50 MB / 200 MB / 1500 ms / 500 ms` 불변 |
| **`SP-13` (Windows / POSIX Blocked)** | `sp13_worker` 빌드 → `cargo test --release … -- --nocapture` | **2/2 통과, 경고 0**. `atomic_movefileexw_existing_db_replace_ok: true`, 잠금 경합 승자 1. POSIX `flock`/재부팅은 Blocked 유지 |
| **`SP-10-gix-probe`** | 문서 확인만 (재실행 대상 아님) | `report.md:7` 조건부 `uluru` 고지 확인. `:30`은 `CLD-W3R3-005` 참조 |
| **`SP-08-security-probe`** | 변경 이력 확인 | 최초 커밋 `af49cd7` 이후 diff 0줄. `report.md:4` `REWORK_REQUIRED` Retained, `:4`·`:32` `L2`/`L3` `Not Verified` 보존 |
| **위생** | 종료 점검 | `apps/`·`crates/`·`packages/` 없음(추적 0), `ADR-010`~`013` 모두 `Proposed`, 추적 파일 내 사용자명·사용자 경로 0건 |

SP-12 재측정값은 커밋된 수치와 같은 범위입니다.

| 지표 | 이번 실행 | 커밋된 보고서 |
|---|---|---|
| Runtime idle | 6.953 MB WS / 1.863 MB Private | 6.957 / 1.910 |
| 4-PTY runtime Private 증가 | +0.281 MB | +0.156 |
| 60ms 릴레이 E2E p50 | 77.441 ms | 77.342 |
| Loopback HTTPS p50 | 2.122 ms | 2.158 |
| 10초 soak | 2,544/2,544 join, 고아 0, −0.046 MB | 2,552/2,552, −0.043 |
| Edge 트리 idle | 828.988 MB (15 프로세스) | 827.57 |
| 스트림 double-rAF p50 / p99 | 31.4 / 31.7 ms | 30.7 / 31.5 |
| 프리뷰 마운트 증가 → iframe 제거 후 | +85.008 MB → +0.18 MB | +86.914 → +0.274 |

## 4. Residual / New Findings

모두 **NON-BLOCKING**이며, 실행으로 재현한 것이 아니라 코드·문서 정적 분석 결과입니다.

| ID | 등급 | 내용 | 위치 |
|---|---|---|---|
| `CLD-W3R3-001` | NON-BLOCKING | 복원이 `MoveFileExW` 전에 대상 DB의 `-wal`/`-shm`을 오류를 무시하고 삭제합니다. 이후 이동이 실패하거나 그 사이 크래시가 나면 체크포인트되지 않은 기존 커밋이 사라질 수 있습니다. "실패 시 기존 DB 보존" 테스트는 디스크 변경 전에 반환하는 해시 불일치 경로뿐입니다. 따라서 "without ever deleting the live DB first"는 본 파일에만 성립합니다. M1 Persistence 의무로 등록을 권장합니다. | `spikes/m0/SP-13/src/lib.rs:490-491`, `docs/adr/ADR-013-recovery-resilience.md` 결정 2항 |
| `CLD-W3R3-002` | NON-BLOCKING | `.restore.lock` 독점은 경합 테스트가 없는 코드 확인 수준입니다. 또 `GetCurrentProcessId()`가 `cfg(windows)` 게이트 없이 쓰여 `cfg(not(windows))` 분기는 컴파일되지 않습니다. "POSIX Blocked" 표기와는 일치합니다. | `spikes/m0/SP-13/src/lib.rs:438-445`, `:456`, `:510` |
| `CLD-W3R3-003` | NON-BLOCKING | 단언이 `contains("BadSignature") \|\| contains("Signature")`라 `BadSignature`보다 느슨합니다. 통과한 실행에서는 실제 오류 변형이 출력되지 않으므로, 제가 확인한 것은 "서명 계열 오류로 실패"까지입니다. | `spikes/m0/SP-06/tests/remote_protocol_tests.rs:233` |
| `CLD-W3R3-004` | NON-BLOCKING | 중첩 flush 테스트가 고정 대기(100 ms, 800 ms)와 300 ms 지연 2회에 의존합니다. 부하가 걸리면 거짓 통과가 아니라 거짓 실패 쪽으로 흔들릴 수 있습니다. 또 `stream-token-29` 단언은 가시성 검사가 아니라 DOM 텍스트 검사입니다(기하상 뷰포트 안이긴 합니다). | `spikes/m0/SP-07/tests/mobile-pwa.spec.mjs:128`, `:133`; `spikes/m0/SP-12/browser-bench/bench.mjs:138` |
| `CLD-W3R3-005` | NON-BLOCKING | Round 2 잔여 문구·증거입니다(`CLD-W3R2-002`, `-003`, `-004`, `-005`, `-007`, `-012`의 미해소분). gix 보고서 30행의 `uluru` 현재형 서술, SP-07 dedup 증거의 한계 미기재, SP-12 "competing"·"0 killed"·"events" 표현, UUIDv4 형식 단언 부재, 새로고침 후 초안 생존 미검증이 남아 있습니다. | `spikes/m0/SP-10-gix-probe/report.md:30`, `spikes/m0/SP-07/report.md:13`, `spikes/m0/SP-12/report.md:27`, `:29` |

BLOCKING 발견 사항은 없습니다.

## 5. Independent Gate Verdict

**`PASS_WITH_CONSTRAINTS`**

- Round 2의 BLOCKING 3건(`CDX-W3R2-001`~`003`)과 `CDX-W3R2-004`는 실행과 코드 양쪽에서 해소를 확인했습니다.
- 제약은 다음과 같습니다.
  - `SP-07`은 데스크톱 Edge 에뮬레이션만 검증됐고 실제 iPhone은 Blocked입니다.
  - `SP-13`은 Windows만 검증됐고 POSIX는 Blocked입니다.
  - `ERROR_ACCESS_DENIED` 분기는 코드 확인만 됐습니다.
  - `SP-08`은 `REWORK_REQUIRED`와 `L2`/`L3` `Not Verified`를 유지합니다.
  - `ADR-010`~`013`은 `Proposed`입니다.
  - 성능 목표값은 불변이며 warm startup과 Edge 트리 메모리는 목표 미달입니다.
- `CLD-W3R3-001`은 최종 M0 ADR 승인 전에 `ADR-013` 문구를 좁히거나 M1 의무로 등록하시기를 권장합니다.