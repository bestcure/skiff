# M0 Wave 2 독립 검증 보고 (Claude Code)

**판정: `FAIL_BLOCKING_FOUND`** — 지정된 명령은 SP-09 `cargo check` 한 건을 빼고 모두 통과했지만, 커밋된 증거가 보고서·ADR의 주장을 뒷받침하지 못하는 항목이 6건 있습니다.

## 1. Verification Header

| 항목 | 값 |
|---|---|
| 검증 SHA | `639237b18142b8eef36203b04d74f3b8019341bf` (일치) |
| 워크트리 | 시작·종료 모두 `git status --short --ignored` 0줄 |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 |
| 하드웨어 / OS | AMD Ryzen 5 5600G, RAM 47.3 GB, Windows 11 Pro 10.0.26300 |
| 도구 | rustc/cargo 1.100.1, Node v24.13.0, pnpm 10.33.0, git 2.52.0, Docker 29.1.3 (`alpine:3.22` 로컬 보유), Edge 158.0.4370.61 |
| 실행 조건 | 관리자 권한 아님, Windows 개발자 모드 켜짐(권한 없이 심볼릭 링크 생성 가능) |
| 스크래치 | `<TEMP_DIR>` 사용 후 삭제 확인 |

- SP-08의 테스트와 프로브는 자체적으로 `spikes/m0/SP-08/tmp/`에 쓰며(gitignore 대상), 실행 후 남은 빈 디렉터리는 제가 지웠습니다.
- 추가 실험은 모두 스크래치 크레이트·스펙에서 했고, 추적 파일은 건드리지 않았습니다.
- 스크래치를 삭제했으므로 아래 관측값이 유일한 기록입니다.

## 2. Independent Execution Matrix

| 스파이크 | 명령 | 관측 | 상태 |
|---|---|---|---|
| SP-04 (ConPTY/xterm 터미널) | `cargo test --manifest-path .\spikes\m0\SP-04\pty-host\Cargo.toml` | 3/3 통과, 1.56s (빌드 포함 16.9s). `--probe-clis`와 xterm 하네스는 재실행하지 않고 코드·증거만 검토 | Passed with Constraints |
| SP-08 (OS 격리) | `cargo test --manifest-path .\spikes\m0\SP-08\Cargo.toml` / `cargo run --release … -- --probe-os-isolation <스크래치>\sp08-probe.json` | 3/3 통과, 1.18s. 프로브 JSON은 커밋본과 동일. 독립 엣지 실험에서 탈출 재현(4절) | **Failed** |
| SP-09 Windows (Dockview/WebView) | `cargo check --manifest-path .\spikes\m0\SP-09\src-tauri\Cargo.toml --features custom-protocol` | 추적 트리에서는 **exit 101** (`frontendDist "../dist"` 없음, 98.7s). 스크래치 복사본에서 `pnpm install --frozen-lockfile` → `pnpm build` 후에는 exit 0. 릴리스 exe `--sp09-probe`는 exit 0, 5.1s, JSON이 커밋본과 동일 | Passed with Constraints |
| SP-09 macOS | — | 미실행 | Blocked |
| SP-10 (Git 엔진) | `cargo run --release … -- --run-sp10 <스크래치>\sp10-raw <스크래치>\sp10-tmp` | exit 0, 140s. 100k 커밋·50개 저장소·dirty 10개·동시 fetch 최대 2 모두 assert 통과. 수치는 아래 표 | Passed with Constraints (비교 방법은 4절 BLOCKING) |
| SP-11 (Visual Review) | 스크래치 복사본에서 `pnpm install --frozen-lockfile` → `pnpm test` → `playwright test --config=honest-failure-test/playwright.honest.mjs` | 2 passed (5.6s). 정직 실패는 exit 1, `"status":"failed"`. `responsive-metrics.json`과 `coord-redaction-proof.json`은 커밋본과 동일 | Passed with Constraints |

SP-10 재실행 수치(p50, ms):

| 측정 | 커밋 증거 | 이번 재실행 |
|---|---|---|
| 첫 500 revwalk: git2 / CLI | 658.4 / 51.9 | 959.6 / 78.7 |
| 전체 100k: git2 / CLI | 661.8 / 353.8 | 949.2 / 543.0 |
| 50개 저장소 상태 스캔: git2 / CLI | 175.3 / 2515.8 | 451.8 / 3846.3 |
| fetch 50개 (최대 2) 합계 | 4492 | 6592 |
| 100k 픽스처 생성 | 1688 | 2974 |

ADR-008(`docs/adr/ADR-008-native-git-engine.md`)의 "sub-200ms 50-repo refresh"는 이 호스트에서 재현되지 않았습니다(451.8ms). 비율 경향은 같습니다.

## 3. Checklist & Hygiene Audit

**SP-04** (`spikes/m0/SP-04/`)

| 점검 | 결과 |
|---|---|
| ANSI 시작 출력 vs 완전한 대화형 호환 | 과장. `main.rs:53-59`는 2.8초 대기 → resize → Ctrl-C → kill만 수행하고, 프롬프트 입력·응답 왕복은 없음 |
| 한글 출력 vs IME 입력 | 출력만 검증(`term.write`). report §5-3이 IME 미검증을 명시해 정직하나, 픽스처 문자열에 "IME"가 들어가 오해 소지 |
| UI 종료 후 CLI 유지 | 미검증. "detach"는 같은 프로세스 안에서 `snapshot_from_seq`를 다시 부르는 것뿐 |
| detach/reattach | 커서 이후 출력 복구는 동작. 유실 구간은 명시 신호 없음(아래 R1) |
| lease 경합/회수 | 경합 거부는 동작. `revoke_control_lease`는 호출자 신원을 받지 않아 누구나 회수 가능 |
| `.kill()` 프로세스 트리 | 손자 프로세스 생존(아래 K1) |
| 장시간 증가 | 테스트 없음. 링버퍼 상한은 유지되나 pane이 맵에서 제거되지 않음(K3) |

**SP-08** (`spikes/m0/SP-08/`)

| 점검 | 결과 |
|---|---|
| TOCTOU, junction/symlink/alias | junction·`..`·후행 점·ADS는 차단. 하드링크·dangling 심볼릭 링크·검사 후 교체는 탈출(4절) |
| ACL vs 진짜 샌드박스 | 같은 사용자가 deny ACE를 제거 가능. `L2OsSandbox / enforced` 라벨은 부당 |
| 실제 CLI 격리 수준 | Docker는 `alpine sh`만 실행. `claude`/`codex`/`agy`는 어떤 L2/L3에서도 실행되지 않았고, `--network none`은 모델 API가 필요한 CLI와 양립 불가 |
| 승인 재사용/만료/변조 | 같은 레지스트리 안에서는 통과. 발급된 적 없는 토큰과 레지스트리 재생성 후 재사용은 수락됨 |
| Job Object 손자 종료 | 스파이크 시나리오는 통과. 할당 전 생성된 손자와 WMI로 만든 프로세스는 생존 |
| 위임 권한 상승 방지 | 코드·주장 모두 없음(`spikes`, `docs`에서 `delegat` 0건). 설계는 `SKIFF_FINAL_DESIGN/docs/02-architecture.md:11`에서 요구 |
| 무인 `Autonomous` 기본 제한 | L0/L1에서 거부 확인. `Custom`은 L0에서 허용됨 |

**SP-09** (`spikes/m0/SP-09/`)

| 점검 | 결과 |
|---|---|
| Z-order, 모달 오버레이 | `hide()`/`show()` IPC가 예외 없이 반환한 것만 확인. 화면 픽셀 검증 없음, 모달은 80ms만 열림 |
| Command Palette / Annotation 오버레이 | 미구현·미검증 |
| 포커스·키보드 라우팅 | 미검증 |
| resize | 고정 오프셋 `move` 1회뿐. `ResizeObserver` 결과가 네이티브 이동에 연결되지 않음 |
| 브라우저 캡처 | 미검증(SP-11로 위임한다고만 기재) |
| 비활성 pane 자원 소비 | 측정 없음 |
| fallback 창 | 보이지 않게 만들고 즉시 닫음 |
| `tauri/unstable` 위험 | report §4-3과 ADR-007에 명시되어 정직 |
| macOS `Blocked` | 정직하게 표기. 단 인용한 `docs/verification/macos-platform-repro.md`가 저장소에 없음 |

**SP-10** (`spikes/m0/SP-10/`)

| 점검 | 결과 |
|---|---|
| 쿼리 조건·정렬 | 불일치: git2는 `TOPOLOGICAL\|TIME`, CLI는 기본 순서 |
| 결과 집합 동등성 | 미검증. 개수만 비교하고 CLI의 500개는 세지도 않음 |
| 오류·인증 실패 | `assert!(success)`뿐. 타임아웃과 `GIT_TERMINAL_PROMPT=0` 없음. 없는 로컬 원격은 exit 128(111ms)로 확인했고, 인증 실패는 저도 실행하지 못함 |
| 증분·캐시 | 스파이크에 없음. 제 commit-graph 실험이 유일한 자료 |
| dirty 보호 | 추적 파일 수정과 미추적 파일은 거부. 무시 파일(`.env`)만 있으면 삭제됨 |
| 최대 2 fetch | 통과. 다만 피크 값은 세마포어 안쪽 카운터라 구조상 2를 넘을 수 없음 |
| 한글 경로 | 트리 diff 통과. 한글 디렉터리 안 저장소도 git2로 정상(제 실험). CLI는 저장소별 `core.quotepath=false`가 없으면 8진 이스케이프 출력 |

**SP-11** (`spikes/m0/SP-11/`)

| 점검 | 결과 |
|---|---|
| 영역 캡처 | 스파이크에 없음. 제 실험에서 `clip`과 요소 스크린샷 모두 440×180, 테두리 색 일치 |
| 스크롤+DPR 좌표 변환 | 주장은 사실(제 전체 픽셀 스캔에서 dx/dy/dw/dh 모두 0). 스파이크 자체 검사는 x에 둔감 |
| 파괴적 픽셀 마스킹 | 사실. 사각형 안 비마스크 픽셀 0, PNG 바이트에 토큰 없음 |
| 전송 시 원본 제외 | 미검증. 번들·전송 코드가 없고, 마스킹된 PNG는 디스크에 쓰이지도 않음 |
| 원본 이미지와 주석 데이터 분리 | 미구현 |
| Visual Feedback ↔ Artifact 연결 | 미구현 |

**위생**

| 점검 | 결과 |
|---|---|
| OS 사용자명, 사용자 프로필 경로 | 0건(`<REDACTED_USER>` 치환 확인) |
| 이메일 | `bench@skiff.local`(합성)뿐, 회사 도메인 0건 |
| 시크릿 패턴, `mcp_servers` 목록 | 0건. `raw/`에 `SYNTH_SECRET_TOKEN` 0건 |
| `apps/`, `crates/`, `packages/` | 없음 |
| ADR-005~009 (`docs/adr/`) | 모두 `Proposed` |
| 추적된 `node_modules`/`target`/`dist` | 0건 |
| 종료 시 `git status --short` | 깨끗함 |

## 4. Structured Findings

### BLOCKING

**CLD-W2-001 [BLOCKING] SP-08 경로 가둠 함수가 실제로 뚫림** — `spikes/m0/SP-08/src/lib.rs:45-104` (`resolve_confined_worktree_path`)

ADR-006(`docs/adr/ADR-006-os-isolation-security.md`)은 "Eliminates NTFS junction escapes"와 "Mandatory L1 Containment"를 주장합니다. 스크래치 크레이트에서 스파이크 라이브러리를 그대로 호출한 관측은 다음과 같습니다.
```
[P6] hardlink worktree\innocent.txt -> secrets\vault.key: Ok(...) ; content = Some("KEY")
[P7] hardlink to outside file: Ok(...) ; outside file now = "OVERWRITTEN_VIA_HARDLINK"
[P8] dangling file symlink leaf: Ok(...) ; write = Some(Ok(())) ; outside target exists = true
[P10] TOCTOU dir->junction swap after resolve: resolve=Ok(...) swapped=true write=Some(Ok(())) outside\new.txt exists=true
[P5] secret-like '.env' / 'id_rsa' / 'credentials.json' / 'token.pfx': Ok(...)
```
- 하드링크로 `secrets` 안 키를 읽고 워크트리 밖 파일을 덮어쓸 수 있습니다.
- 대상이 아직 없는 심볼릭 링크는 `exists()`가 false라서 부모만 검사되고, 쓰면 밖에 파일이 생깁니다(개발자 모드 또는 관리자 권한에서 재현).
- 반환값이 핸들이 아니라 경로 문자열이라, 검사 뒤 디렉터리를 junction으로 바꾸면 그대로 탈출합니다.
- 시크릿 거부 목록은 `secrets`, `.key`, `.pem`뿐입니다.

**CLD-W2-002 [BLOCKING] 같은 사용자의 ACL deny를 `L2OsSandbox / enforced`로 표기, 실제 CLI는 L2/L3에서 한 번도 실행되지 않음** — `spikes/m0/SP-08/src/main.rs:52-58`, `raw/os-isolation-probe.json`

- 관측: `[L2] deny set=true -> Err(PermissionDenied); same user removes deny ACE=true -> Ok("read ok")`. 프로브 자신도 `/remove:d`로 같은 일을 합니다(`main.rs:48-50`).
- `evaluate_unattended_execution`은 L2 이상이면 무인 `Autonomous`를 허용하므로(`lib.rs:33`), 이 라벨이 그대로 무인 실행을 풉니다.
- Docker 프로브는 `alpine sh`만 돌렸습니다. report의 "L3 … empirically verified"는 컨테이너 기본 기능에 한정되며, 이 호스트에서 실제 CLI의 검증된 격리 수준은 L1 이하입니다.
- 관련: `[G1] unattended Custom at L0None -> true`. `Custom`이 `Autonomous`보다 넓게 설정되면 게이트를 우회합니다.

**CLD-W2-003 [BLOCKING] SP-10의 핵심 비교가 서로 다른 쿼리를 비교함** — `spikes/m0/SP-10/src/lib.rs:65`, `src/main.rs:172-182`

report Verdict의 "git CLI is 12.7x faster on first-500 revwalk"와 ADR-008 결정 2("pure git2 rejected: slow eager topological revwalk")의 근거입니다. 같은 100k 픽스처를 다시 만들어 5회씩 잰 p50은 다음과 같습니다.

| 첫 500개 쿼리 | git2 | CLI |
|---|---|---|
| CLI 기본 순서 = git2 `Sort::NONE` | 8.4 ms | 63.7 ms |
| git2 `TOPOLOGICAL\|TIME` = CLI `--date-order`, commit-graph 없음 | 약 940 ms | 약 465 ms |
| 위와 같음, commit-graph 있음 | 약 850 ms | 약 62 ms |

- 조건을 맞추면 첫 페이지는 git2가 약 7배 빠릅니다. 스파이크의 12.7배는 정렬 옵션 차이입니다.
- 머지 300개와 뒤섞인 타임스탬프를 넣은 4,200커밋 픽스처에서 스파이크의 두 쿼리는 첫 500개 집합 자체가 달랐습니다: `git2 TOPOLOGICAL|TIME vs cli default: DIFFER(first_diff_idx=8, same_set=false)`.
- 같은 픽스처에서 동등한 쌍은 `git2 NONE = cli default`, `git2 TOPOLOGICAL|TIME = cli --date-order`, `git2 TOPOLOGICAL = cli --topo-order`였습니다. 이 동등성은 제 두 픽스처에 한정됩니다.
- report §4-2가 정렬 비용을 언급하긴 하지만, Verdict와 ADR 결정은 혼동된 수치 위에 서 있습니다.

**CLD-W2-004 [BLOCKING] SP-04 "실제 대화형 CLI 검증"과 "깨끗한 종료"는 실행된 근거가 없음** — `spikes/m0/SP-04/pty-host/src/main.rs:59`, `src/lib.rs:259-266`, `tests/conpty_tests.rs:92`

report §4는 "All 3 CLIs boot cleanly … and terminate cleanly"를 Passed로 적었습니다.
```
[K1] kill_pane -> Ok(()); 1.5s later grandchild_alive=true
[K2] kill_pane called again on dead pane -> Ok(())
[E1] child exits on its own: output_seen=true exited_flag_flipped_after_ms=None (8s window)
[E1b] write_input to naturally-exited pane -> Ok(())
```
- `ctrl_c_or_kill_clean`은 `kill_pane().is_ok()`인데, `kill_pane`은 오류를 버리고 항상 Ok를 돌려줍니다.
- 직계 자식만 종료되어 같은 콘솔의 손자 프로세스가 고아로 남습니다. node 자식을 띄우는 CLI에 그대로 해당합니다.
- 자식이 스스로 끝나도 `exited`가 8초 동안 바뀌지 않았습니다. 그래서 테스트의 `assert!(!reattached.exited)`("detach가 자식을 죽이지 않음")는 무엇이든 통과합니다.
- "real interactive CLI ConPTY probes verified"는 시작 바이트 수신과 resize API 수락까지만 뜻합니다.

**CLD-W2-005 [BLOCKING] SP-11 `secretValueExcludedFromBundle: true`는 하드코딩 값** — `spikes/m0/SP-11/tests/visual-review.spec.mjs:154`

- report §3은 "plaintext token excluded from bundle metadata — Passed"로, ADR-009는 "excluding sensitive DOM values from bundle metadata"로 적었습니다.
- 번들도 전송 경로도 없고, 이 값 뒤에 실행되는 검사가 없습니다.
- 제 실험에서 같은 페이지의 `innerText`에는 토큰이 그대로 있었습니다(`domTextStillContainsSecret: true`). 픽셀만 가리고 DOM 텍스트를 함께 보내면 유출됩니다.
- 픽셀 마스킹과 좌표 변환 자체는 독립 검증에서 사실로 확인했습니다.

**CLD-W2-006 [BLOCKING] SP-09 "비활성 탭 백그라운드 유지" 증거가 비활성 패널을 분리하지 못함** — `spikes/m0/SP-09/src/App.tsx:5,22,123-126`

- `sharedBgTick`은 worker 패널 세 개(`term`, `hidden-git`, `inspector`)가 함께 올리는 모듈 전역 값입니다. `term`을 활성화한 뒤 값이 늘었는지만 보므로, 보이는 패널만 돌아도 true가 됩니다.
- ADR-007(`docs/adr/ADR-007-dockview-native-webview.md`) 결정 1이 이 값을 근거로 인용합니다.
- 같은 종류의 약한 증거: `roundtripEqual`은 패널 개수만 비교하고(`App.tsx:132`), "DOM Modal Airspace Suppression — Passed"는 IPC가 예외 없이 끝났다는 뜻일 뿐입니다.

### NON-BLOCKING

| ID | 내용 | 위치 |
|---|---|---|
| CLD-W2-007 | Job Object 탈출 경로 2가지. 생성 후 할당이라 그 전에 뜬 손자는 생존(`[J2] grandchild_alive=true`), WMI로 만든 프로세스는 Job 밖(`[J1] wmi_child_alive=true`). ADR-006의 "zero orphans"는 `CREATE_SUSPENDED` 후 할당과 한계 명시가 필요 | `SP-08/src/lib.rs:202`, `tests/isolation_tests.rs:84-89` |
| CLD-W2-008 | 승인 레지스트리는 소비된 ID만 기억. 발급된 적 없는 토큰 수락(`[A1] Ok(())`), 레지스트리 재생성 후 재사용 수락(`[A2] Ok(())`). ADR-006의 "Eliminates approval replay/tampering" 문구는 발급 기록·영속화 전제로 고쳐야 함 | `SP-08/src/lib.rs:115-153` |
| CLD-W2-009 | 프로브 3번 항목은 실행 없이 넣은 고정 문자열 `"enforced"`. 단위 테스트가 실제로 있어 허위는 아니지만 raw 증거에서 "프로브"로 보이면 안 됨 | `SP-08/src/main.rs:157-163` |
| CLD-W2-010 | 위임 권한 상승 방지는 SP-08에 구현도 주장도 없음. 설계 요구는 M5 범위이므로 미검증으로 기록 | `SKIFF_FINAL_DESIGN/docs/02-architecture.md:11` |
| CLD-W2-011 | 무시 파일만 있는 워크트리는 `force=false`로도 삭제됨(`ignored-only .env: … Ok(Deleted)`). `git worktree remove`와 같은 동작이지만 `.env` 유일본이 사라짐. 잠긴 워크트리는 오류, 서브모듈 변경은 `exclude_submodules(true)`로 무시 | `SP-10/src/lib.rs:15-60` |
| CLD-W2-012 | fetch 실패·인증·타임아웃 처리와 증분·캐시 검증이 없음. p95는 표본 5개(사실상 최댓값). "sub-200ms"는 이 호스트에서 451.8ms | `SP-10/src/main.rs:283-289`, ADR-008 |
| CLD-W2-013 | `cargo check`가 깨끗한 체크아웃에서 실패(exit 101). report 명령 목록에 `pnpm build` 선행이 있으나 검증 지시와는 어긋남 | `SP-09/src-tauri/tauri.conf.json` (`frontendDist`) |
| CLD-W2-014 | report와 probe JSON이 존재하지 않는 `docs/verification/macos-platform-repro.md`를 인용 | `SP-09/report.md:8`, `src-tauri/src/lib.rs:164` |
| CLD-W2-015 | 자식 WebView의 IPC 격리 주장에 스파이크 프로브가 없음. 제 변형 실험 결과는 `internals-present; app-invoke-err: … not allowed by ACL; core-plugin-err: … not allowed by ACL`. 브리지 객체는 원격 출처에 주입되고 성공한 호출은 없었음. 요청이 자식 WebView와 fallback 창 중 어디서 왔는지는 구분하지 못함 | ADR-007 결정 2 |
| CLD-W2-016 | SP-09 미검증 범위: 포커스·키보드 라우팅, 실제 resize 추종, Command Palette·Annotation 오버레이, 캡처, 비활성 pane 자원 | `SP-09/report.md` §3 |
| CLD-W2-017 | 재접속 유실 구간에 명시 신호 없음(`[R1] earliest_seq=383 … dropped=57017`, 호출자가 `earliest_seq`로 추론해야 함). pane이 맵에서 제거되지 않음(`[K3] pane_count after kills = 2`). `revoke_control_lease`에 호출자 검증 없음. UI 종료 후 유지와 장시간 실행 미검증 | `SP-04/pty-host/src/lib.rs:184,210,259` |
| CLD-W2-018 | SP-11 좌표 검사의 `dx/dy = 0`은 같은 값을 두 방법으로 읽은 비교이고, 테두리 픽셀 검사는 x를 ±200px 옮겨도 통과. 마스킹 검증은 중앙 1픽셀뿐인데 주석은 "every pixel". 주장 자체는 독립 스캔으로 사실 확인 | `SP-11/tests/visual-review.spec.mjs:85-86,97-103,124-128` |
| CLD-W2-019 | 영역 캡처, 원본·주석 분리, Visual Feedback ↔ Artifact 연결은 SP-11에 없음. 제품 단계 범위로 기록 | `SP-11/report.md` |
| CLD-W2-020 | xterm 픽스처 문구에 "IME"가 들어가 있으나 출력 렌더링만 검증. WebGL 활성 여부는 addon 로드 시 예외가 없었다는 뜻 | `SP-04/xterm-harness/src/main.ts:31,40` |

## 5. Independent Gate Verdict

**`FAIL_BLOCKING_FOUND`**

| 스파이크 / ADR | BLOCKING | 통과에 필요한 최소 조치 |
|---|---|---|
| SP-08 / ADR-006 | CLD-W2-001, 002 | 핸들 기반 열기와 하드링크·reparse 검사를 넣거나 L1 주장을 축소. ACL deny를 L2에서 제외하고 "실제 CLI는 L2 이상 미검증, 무인 Autonomous 거부 유지"를 명시 |
| SP-10 / ADR-008 | CLD-W2-003 | 같은 정렬 조건으로 다시 재고 OID 목록 동등성을 검증한 뒤 결정 2를 다시 작성 |
| SP-04 / ADR-005 | CLD-W2-004 | 종료 판정을 실제 프로세스 생존 확인으로 교체하고 Job Object로 트리를 종료. `exited` 감지를 고치고 CLI 프로브 문구를 "시작·resize 수락"으로 축소 |
| SP-11 / ADR-009 | CLD-W2-005 | 하드코딩 필드를 지우거나 실제 번들 검사를 추가하고, DOM 텍스트 제외를 요구사항으로 명시 |
| SP-09 / ADR-007 | CLD-W2-006 | 패널별 카운터로 비활성 패널만 측정하고 레이아웃 JSON 구조를 비교 |

실행 재현성 자체는 양호합니다. 커밋된 SP-08, SP-09, SP-11 raw JSON은 재실행 결과와 일치했고, SP-11의 좌표 변환·픽셀 마스킹·정직 실패 보고와 SP-10의 개수·동시성 assert는 사실로 확인했습니다.