# M0 Wave 3 독립 검증 보고서

## 1. Verification Header

| 항목 | 결과 |
|---|---|
| 검증 SHA | `ba91b417aa4fd3c725b51043b83acc7bae72294b` (요구값과 일치) |
| 워크트리 | 시작·종료 모두 `git status --short` = `""`, `--ignored`도 `""` |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 (0줄) |
| 하드웨어 | AMD Ryzen 5 5600G (12 논리 코어), 47.3 GB RAM, Windows 11 Pro x86_64 |
| 도구 | rustc/cargo 1.100.1, Node v24.13.0, pnpm 10.33.0, git 2.52.0.windows.1, Playwright 1.66.0 (msedge 채널) |
| 실행 방식 | 전부 순차 실행. `CARGO_TARGET_DIR`은 워크트리 밖 ASCII 경로, 스크래치는 `$env:TEMP` 아래 |
| 환경 제약 | SP-12 실행 중 호스트 CPU 부하 42–57%, 무관한 Edge 프로세스 24개가 떠 있었음 → 성능 수치는 조용한 호스트 기준이 아님 |

## 2. Independent Execution Matrix

| 항목 | 명령 | 관측 | 상태 |
|---|---|---|---|
| **SP-08-security-probe** | `cargo test --manifest-path .\spikes\m0\SP-08-security-probe\Cargo.toml -- --nocapture` | `3 passed; 0 failed` (0.08s), 경고 0. `CDX-W2-030` 재현(외부 파일 생성 확인), `NTSTATUS=0xc0000280` + `escaped_created=false`, `FILE_SHARE_READ` 고정 시 오류 32, ADS·hardlink·dangling symlink 차단. 정식 `SP-08`은 `REWORK_REQUIRED` 유지, `L2`/`L3` = `Not Verified` (보고서·STATUS·FINDING_REGISTER·DEC-003 일치) | **Passed with Constraints** |
| **SP-10-gix-probe** | `cargo build --release …` → `sp10-gix-probe.exe` (`SKIFF_GIX_PROBE_TMP` 지정) | 빌드 72.1s, exe 4,410,880 bytes. dirty `10/10`, 100k 선형 first-500 패리티 `true`, skewed-merge `DateOrder` exact/set `true`, `TopoOrder`/`ByCommitTime` `false`, 한글 경로 일치. **단, worktree 변경 API 부재 주장은 허위** (CLD-W3-001) | **Failed** |
| **SP-06** | `cargo test --release --manifest-path .\spikes\m0\SP-06\Cargo.toml -- --nocapture` | `3 passed; 0 failed` (0.50s). 401/403/409/410/413/400, WSS Close, `side_effect_count=1`, `snapshot_required`, `backpressure_snapshot_required` 모두 assert로 강제됨. `tls_cmd_rtt_ms=2.617` (커밋값 2.559) | **Passed with Constraints** |
| **SP-07 (Emulation / iPhone Blocked)** | `sp06_test_host` 빌드 → 스크래치 복사 → `pnpm install --frozen-lockfile` → `playwright test` | `1 passed` (3.8s), unexpected 0, flaky 0. 실기기 iPhone Safari/PWA는 보고서·ADR-011 모두 `Blocked`로 정직하게 표기 | **Passed with Constraints** / iPhone **Blocked** |
| **SP-12** | `sp12-perf-bench.exe --sp06-bin … --soak-secs 10` → 스크래치에서 `node bench.mjs` | daemon 6.836 MB WS / 1.793 MB Private, 4-PTY Private 델타 +0.391 MB, soak 126,600 이벤트 +0.129 MB. Edge 트리 idle 737.2 MB(14개) → preview 914.2 MB(17개, +177.0) → iframe 제거 후 +0.004 MB. DOM 행 22, scroll p50/p99 2.01/4.28 ms, stream append p50/p95/p99 2.49/14.12/43.73 ms. **스케줄러·Governor·Remote RTT 항목은 측정이 아님** (CLD-W3-002, 003) | **Failed** |
| **SP-13 (Windows / POSIX Blocked)** | `cargo test --release --manifest-path .\spikes\m0\SP-13\Cargo.toml -- --nocapture` | `2 passed; 0 failed` (2.08s). POSIX/macOS는 `Blocked`로 표기됨 | **Passed with Constraints** / POSIX **Blocked** |

직접 추가로 돌린 독립 프로브(스크래치, 저장소 무변경):

- **gix 0.91.0 worktree API**: 프로브와 같은 잠금 파일·같은 feature로 `Repository::add_worktree` 성공(체크아웃 파일 존재, `git worktree list` 2줄), dirty 상태 `remove_worktree(Force::Never)` 거부, clean 상태 제거 성공.
- **commit-graph 유무 패리티**: 100k 선형에서 commit-graph 쓰기 전·후 모두 first-500 OID 순서가 git CLI와 일치.
- **SP-13**: 부모 프로세스 종료 후에도 워커 생존(락 PID 일치). 강제 종료 후 `PRAGMA integrity_check = ok`. 워커 8개 연속 기동 6회는 매번 1개만 생존.

## 3. Checklist & Hygiene Audit

| 영역 | 확인 | 결과 |
|---|---|---|
| 보안 | 루프백 기본, `0.0.0.0`/공개 노출 거부, Bearer 없는 tailnet 헤더 401, 지문 불일치 TLS 실패, 1회용 페어링(승인·만료·재사용), `ReadOnly` 403, 폐기 즉시 WSS 종료 | 통과 (제약: CLD-W3-008~010) |
| 보안 | reparse TOCTOU 재현, `NtCreateFile` 상대 오픈, 부모 고정, ADS/hardlink/symlink | 통과 (제약: CLD-W3-013) |
| 복구 | stale·재사용 PID 락, `interrupted`, `UnknownOutcome`, 아티팩트 변조/누락, 백업 SHA 사전 검사 + 루틴 비활성, `SnapshotRequired`, `Missed`, 복구 분류 3종 | 통과 (제약: CLD-W3-012) |
| 성능 | 초기 목표 50 MB / 200 MB / 1.5 s / 500 ms 미변경, `SP-02` warm 500 ms 초과를 "Missed"로 유지, Edge 트리 200 MB 초과를 경고로 유지 | 정직하게 유지됨 |
| 성능 | Herdr/Orca/SourceTree 매트릭스에 승패 주장 없음 | 확인 |
| 성능 | bounded queue / Critical slot / Governor / Remote RTT 분리 | **실측 아님** (BLOCKING) |
| 개인정보 | 추적 파일에서 `C:\Users`, `<WORKSTATION_ROOT>`, 홈 폴더명, OS 사용자명, 컴퓨터명, `AppData`, 실제 `.ts.net`, 토큰류 | 0건. `.ts.net`·CGNAT 주소는 테스트용 합성값(`example`, `100.64.0.12`)뿐 |
| 개인정보 | 커밋 작성자 메타데이터 | GitHub noreply 주소 1종만 존재 |
| 구조 | `apps/`, `crates/`, `packages/`, `target/`, `node_modules/`, `test-results/` | 없음 |
| ADR | `ADR-010`~`ADR-013` | 전부 `Proposed` |
| 종료 상태 | `git status --short` / `--ignored`, 스크래치 폴더 8곳, 잔류 프로세스 | 전부 깨끗함 / 0개 |

## 4. Structured Findings

### BLOCKING

**CLD-W3-001 `[BLOCKING]` — SP-10: "gix 0.91.0에 worktree add/remove API가 없다"는 주장이 허위**
- 위치: `spikes/m0/SP-10-gix-probe/src/main.rs:616` (`gix_has_create_remove_worktree_api: false` 하드코딩), `report.md:24`, `report.md:32`.
- 근거: 프로브가 켜 둔 `worktree-mutation` feature에 `add_worktree`, `prepare_add_worktree`, `remove_worktree`, `prepare_remove_worktree`가 있고, 실제 실행에서 추가·dirty 거부·제거가 모두 동작했습니다.
- 영향: 증거 JSON의 값이 실측이 아닌 리터럴이며, "worktree 변경은 git CLI에 남긴다"는 하이브리드 권고의 근거가 됩니다.
- 범위 주의: 확인한 것은 add/remove뿐입니다. prune/move/repair는 gix 소스에서 찾지 못했습니다.
- 조치: 리터럴을 실제 호출로 바꾸고 보고서 24·32행과 권고를 다시 쓰기.

**CLD-W3-002 `[BLOCKING]` — SP-12: 스케줄러·Critical slot·Governor 결과가 측정이 아님**
- 위치: `spikes/m0/SP-12/src/main.rs:207-267`, `report.md` §2 "Bounded Queue, Scheduler & Governor" 행, `docs/adr/ADR-012-performance-governance.md` 결정 3항.
- 근거:
  - 백그라운드 flood는 단일 스레드 `VecDeque` 루프이고, Critical 레인 측정 **전에** 끝납니다. 경합 상태의 지연이 아닙니다.
  - "truncation marker"는 어디에도 방출되지 않는 지역 bool입니다.
  - `agents_silently_killed: 0`, `main_slot_reserved=true`는 리터럴이며 에이전트 자체가 없습니다.
  - Governor는 임계값 → 숫자 매핑 함수 호출뿐입니다.
- 영향: 시스템이 고장 나도 같은 값이 나옵니다. 보고서 Verdict는 이를 "verified in Release"로, "0 OOM, 0 silent drops, 0 agents silently killed"로 서술합니다.
- 조치: 실제 경합 테스트를 만들거나, 해당 항목을 "설계 모델(미검증)"로 낮춰 표기.

**CLD-W3-003 `[BLOCKING]` — SP-12: "Remote RTT vs ADE 분리"가 측정이 아님**
- 위치: `spikes/m0/SP-12/src/main.rs:423-438`, `report.md` §2 해당 행, ADR-012 Pros.
- 근거: 60 ms는 주입되지 않은 상수이고 `60.001`은 `60.0 + p50` 덧셈입니다. "ADE dispatch"는 작은 JSON 직렬화 1회, `loopback_tcp_tls_connect`는 TLS 없는 TCP connect입니다.
- 영향: "Injected 60ms WAN RTT stays cleanly decoupled"와 ADR-012의 "Tailscale RTT 분리"는 실측 근거가 없습니다.
- 조치: 실제 지연 주입 후 종단 측정하거나 주장 삭제.

### NON-BLOCKING

**CLD-W3-004 — SP-12 측정 방법 한계**
- "scroll frame" 지연은 CDP `page.evaluate` 왕복 시간이며 프레임/페인트 시간이 아닙니다 (`bench.mjs:112-121`).
- DOM 행 22는 코드가 `start + 22`로 고정한 값입니다.
- `orphan_tasks`는 같은 루프에서 증감해 구조적으로 0입니다.
- 4-PTY 델타는 벤치 프로세스 자체만 재며 `cmd.exe`/콘솔 호스트 자식은 빠집니다. `pty_children_spawned: 4`는 리터럴입니다.
- Edge 트리는 Working Set 합산이라 공유 페이지가 중복 계산되고, preview 델타에는 Edge 기동 후 안정화가 섞입니다(프로세스 14→17).

**CLD-W3-005 — SP-12 일부 여유 폭이 재현되지 않음**
- stream append p99 43.7 ms로 16.6 ms 초과 (40개 중 1개 표본, 부하 있는 호스트).
- PTY 델타 0.391 MB로 "< 0.3 MB" 초과.
- gix 50-repo warm p50 386 ms로 "~300 ms 이하" 초과.
- 목표 대비 통과/미달 판정이 뒤집힌 항목은 없습니다.

**CLD-W3-006 — SP-12 증거 공백**
- `report.md`가 인용하는 `raw/sp12-bench.log`가 추적되지 않습니다.
- `SP-02` 기동 시간과 `git2` 수치는 이 SHA에 소스가 없어 독립 검증하지 못했습니다.

**CLD-W3-007 — SP-10 기타**
- 프로브는 commit-graph 이후 패리티를 비교하지 않고 `len == 500`만 확인합니다 (직접 확인 결과는 일치).
- 성능 우열이 일부 뒤집혔습니다: no-CG full count gix 383 ms vs CLI 359 ms, skewed-merge gix 69 ms vs CLI 65 ms. 보고서는 둘 다 gix 우위로 적었습니다.
- 라이선스: `gix` 크레이트 자체는 `MIT OR Apache-2.0`가 맞습니다. 다만 Windows 빌드 그래프에 `uluru`(MPL-2.0), `foldhash`·`zlib-rs`(Zlib), `gix-imara-diff`(Apache-2.0 단독)가 있어 "clean" 표현에 단서가 필요합니다.
- `ADR-008` 링크가 깨져 있습니다. ADR 잠금 주장은 없어 provisional 입장은 정직합니다.

**CLD-W3-008 — SP-06 Funnel 거부는 클라이언트가 보내는 헤더에만 의존**
- `spikes/m0/SP-06/src/lib.rs:416`. 헤더를 빼면 통과하며, 검사가 `authenticate()` 안에만 있어 `/api/pairing/complete`와 `/api/host-info`는 거치지 않습니다.
- 헤더 이름 `Tailscale-Funnel-Ingress`가 실제 Tailscale 헤더와 같은지는 이번에 확인하지 않았습니다. ADR-010 승인 전 공식 문서 대조가 필요합니다.

**CLD-W3-009 — SP-06 인증서 고정 검증기가 핸드셰이크 서명을 검증하지 않음**
- `spikes/m0/SP-06/tests/remote_protocol_tests.rs:46-62`. 테스트 클라이언트 한정이지만, 이 구현을 M1 클라이언트로 옮기면 공개 인증서만으로 중간자 공격이 가능합니다.

**CLD-W3-010 — SP-06 프로토콜 설계 메모 (M1 요구사항)**
- dedup이 전역 `command_id` 기준이고 lease 검사보다 앞서며 payload 대조가 없습니다 (`lib.rs:678`).
- 이벤트 정리 후 `cursor=0`은 `snapshot_required` 없이 부분 이력만 받습니다 (`lib.rs:905`).
- broadcast lag 시 스냅샷 프레임이 `try_send` 실패로 조용히 사라질 수 있습니다 (`lib.rs:981`).
- 페어링 코드는 40비트이고 시도 제한이 없습니다. 기기 토큰이 WS 쿼리 문자열로 전달됩니다.

**CLD-W3-011 — SP-07 테스트 범위**
- "오프라인"은 앱 내부 토글이며 네트워크 차단이 아닙니다. dedup은 의도적 이중 전송 플래그로 유도합니다.
- `NOT_SUPPORTED_ON_MOBILE`은 문자열 리터럴입니다.
- Secure Context·Service Worker는 `--ignore-certificate-errors`에 의존합니다 (ADR-011에 명시됨).
- 토큰을 `localStorage`에 저장하고, 호스트가 준 승인 필드를 `innerHTML`로 렌더합니다 (`public/app.js:86-89`).

**CLD-W3-012 — SP-13 검증 범위**
- 락 획득이 exists → read → write로 원자적이지 않습니다 (`src/lib.rs:101-141`). 정적 분석 결과이며, 연속 기동 프로브로는 재현하지 못했습니다(기동 간격이 넓어 상호 배제의 증명은 아님). M1에서 OS 수준 원자적 락이 필요합니다.
- "UI 종료"는 같은 프로세스의 SQLite 연결 해제이고, "WAL crash"는 프로세스 내 트랜잭션 drop입니다. 실제 부모 종료·강제 종료는 제 프로브로 보완 확인했습니다.
- `auto_retry_eligible`은 시드값이 0이라 해당 assert는 실패할 수 없습니다. 상태 전이 `UnknownOutcome`은 실제로 검증됩니다.

**CLD-W3-013 — SP-08 프로브 세부**
- `0xc0000280`은 출력만 되고 assert되지 않습니다. 실제 보증은 "외부 파일 미생성" assert입니다.
- 테스트 1의 Approach A는 `NtCreateFile` 이전 부모 재검사에서 먼저 막히므로, 커널 거부 자체는 테스트 3만 증명합니다.

**CLD-W3-014 — 실행 잔류물**
- SP-08 테스트가 워크트리 안 `spikes/m0/SP-08-security-probe/tmp/`에 잔류 파일을 남깁니다(gitignore 대상, 제가 삭제).
- SP-13은 `$env:TEMP\skiff-sp13`을 남깁니다(삭제).
- SP-07을 보고서 방식대로 저장소 안에서 돌리면 추적 중인 `raw/sp07-playwright.json`이 덮어써집니다.
- SP-10 보고서의 실행 명령은 워크트리 안 `target\` 경로를 가리킵니다.

## 5. Independent Gate Verdict

**`FAIL_BLOCKING_FOUND`**

- 실행 자체는 6개 항목 모두 성공했고(3/3, 3/3, 1/1, 2/2), 보안·복구 계약과 저장소 위생·유출 점검은 통과했습니다.
- 막는 것은 **검증 신뢰성 결함 3건**입니다: SP-10의 허위 API 부재 주장(CLD-W3-001), SP-12의 측정이 아닌 값을 "verified"로 적은 2건(CLD-W3-002, 003).
- 세 건 모두 코드·문서 수정으로 해소되는 범위이며, 데이터 손실이나 보안 침해는 발견되지 않았습니다. 수정 후 SP-10·SP-12와 ADR-012만 재검증하면 됩니다.