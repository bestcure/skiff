# M0 Wave 1 독립 검증 보고서 (Claude Code)

**판정: `PASS_WITH_CONSTRAINTS`** — Critical/High는 없습니다. Medium 1건(CLD-017)은 게이트 전에 수정하거나 명시적 예외 승인이 필요하고, macOS는 `Blocked`로 남습니다.

## 1. 검증 헤더

| 항목 | 값 |
|---|---|
| `git rev-parse HEAD` | `373e37d8afde23340110e8e3fb8bc65d4f096f3f` (요구값과 일치) |
| 워크트리 | `<WORKTREE_ROOT>` |
| `git status --short` | 시작·각 단계 후·종료 시 모두 빈 출력 |
| OS / 하드웨어 | Windows 11 Pro 10.0.26300, x86_64, Ryzen 5 5600G 6코어, RAM 47GB |
| 툴체인 | rustc 1.100.1, cargo 1.100.1, host `x86_64-pc-windows-msvc`, node v24.13.0, pnpm 10.33.0, pwsh 7.7.1 |
| 링커 | `env-msvc.ps1` 적용 후 MSVC 14.44.35207 `link.exe` 확인 |
| WebView2 / CLI | WebView2 158.0.4370.61, Claude Code 2.1.341, codex-cli 0.175.0, AGY 1.5.28 |

읽은 사양: `SKIFF_FINAL_DESIGN/AGENTS.md`, `SKIFF_FINAL_DESIGN/docs/01`~`05`, `SKIFF_FINAL_DESIGN/prompts/M0-CLAUDE.md`, `docs/decisions/DEC-001-m0-baseline.md`.

지시와 다르게 한 점:
- **TEMP 경로**: 지시에 적힌 `sp02-claude-raw`, `sp02-claude-wv2` 등에는 이전 세션 잔여물이 있어 건드리지 않고, `$env:TEMP\skiff-claude-verify\` 아래 새 폴더를 썼습니다.
- **SP-02 실행 횟수**: cold 1회 + warm 2회 대신 cold 3회 + warm 3회를 돌렸습니다.
- **클립보드**: SP-02 프로브가 클립보드를 덮어씁니다. 텍스트만 저장했다가 복원했습니다.
- **워크트리 잔여물**: gitignore 대상인 `spikes/m0/SP-02/node_modules/`, `dist/`가 남아 있습니다(추적 파일 변경 없음).
- **테스트 개수**: 지시문은 각 5개라고 했지만 실제 스위트는 SP-01 8개, SP-05 8개이며 지목된 5개는 모두 포함돼 있습니다.

## 2. 독립 실행 매트릭스

| 대상 | 명령 | 기대 | 관측 | 상태 |
|---|---|---|---|---|
| Wave 0 | `git diff d23f7e8 HEAD -- SKIFF_FINAL_DESIGN`, 버전 명령들, `env-msvc.ps1` | 사양 무변경, 툴체인·링커 사용 가능 | diff 0줄, 전부 확인. ADR 4건 모두 `Proposed`, `apps/`·`crates/`·`packages/` 없음 | **Passed** |
| SP-01 | `cargo test`, `cargo build --release`, 이후 `runtime.exe`/`client.exe`를 TEMP 잠금 파일로 직접 구동 | 테스트 통과, 수명주기·크래시·PID 위조 복구 | 8/8 통과, 독립 시나리오 A~G 전부 기대대로(아래) | **Passed with Constraints** |
| SP-01 `run-sp01.ps1` | 소스 검토만 | — | 추적되는 `raw/`에 고정 출력이라 실행하지 않음(CLD-018) | **Not Run** |
| SP-02 (Windows) | `pnpm install --offline --frozen-lockfile`, `pnpm build`, `cargo build --release --locked --features custom-protocol`, `--sp02-probe` 6회 | 빌드 성공, cold < 1500ms·warm < 500ms 가설 | 빌드 3단계 exit 0. cold 637~702ms, warm 588~620ms로 **warm 가설 미달** | **Passed with Constraints** |
| SP-02 (macOS) | — | WKWebView 기동·Cmd 단축키·클립보드 | 접근 가능한 macOS 호스트 없음 | **Blocked** |
| SP-03 | `node test-classifier.mjs`, `claude --version`/`auth status`, `codex --version`/`login status`, 헤드리스 프로브 각 1회 | 분류기 재현, 인증·헤드리스 동작 | 분류기 테스트 통과. 다만 `agy.stream` 셀이 보고서와 매트릭스에서 다름(CLD-017) | **Passed with Constraints** |
| SP-05 | `cargo test`, `cargo run --release -- --run-benchmarks $env:TEMP\sp05-claude-raw` | 테스트 통과, 벤치 재현 | 8/8 통과, 히트 수가 커밋된 JSON과 완전 일치, 독립 케이스 5건 통과 | **Passed with Constraints** |

### SP-01 독립 시나리오
- **A. 수명주기**:
  - 분리 실행 뒤 호출자 파이프가 EOF에 도달했고, 중복 실행은 exit 2와 `ALREADY_RUNNING` JSON을 냈습니다.
  - 잠금 파일 ACL은 보호됨 + ACE 1개(현재 사용자 FullControl)이고, 바인딩은 `127.0.0.1` 전용입니다.
  - 토큰 없음·틀린 토큰·`Bearer` 누락 × `/health`·`/events`·`/shutdown` 9개 조합이 전부 401입니다.
  - 클라이언트 종료 1.5초 뒤에도 런타임이 살아 있었고, 재접속 시 seq 18~28이 빈틈 없이 이어졌으며 instance id가 같았습니다.
  - 정상 종료 후 잠금 파일이 제거됐습니다.
- **B. 손상된 잠금 파일**: exit 3, 파일 보존.
- **C. 살아 있는 PID + 틀린 시작 시각 위조**: 정상 기동, 셸 프로세스 무사.
- **D. `taskkill /F` 후 재시작**: 새 instance id로 기동. 죽은 런타임에 붙은 클라이언트 오류 출력에서 토큰은 `<REDACTED>`입니다.
- **E. PID 4 위조**: exit 3(os error 5), 파일 보존. 보고서 §4.3 주장을 재현했습니다.
- **F. 버퍼 넘침**(`--max-retained 20`): `TRUNCATED_CURSOR`가 나오고 seq는 엄격히 증가합니다.
- **G. 동시 6개 실행**: `STARTED_DETACHED` 1개, 나머지 5개는 exit 2 + JSON, 살아 있는 런타임 1개.

제약: Windows에서만 검증했습니다. `src/lib.rs`의 비Windows 구현은 스텁입니다(보고서에 명시됨).

### SP-02 측정값 (release, 프로세스 내부 `total_probe_ready_ms`)

| 실행 | 내가 잰 값 | 커밋된 값 |
|---|---|---|
| cold (새 WebView2 프로필, 3회) | 637.17 / 689.93 / 701.64 ms | 607.69 ms |
| warm (3회) | 620.48 / 609.54 / 588.44 ms | 567.00~593.45 ms |

- 창 1280x720, dpr 1.0, 클립보드 왕복 성공, 합성 JS 단축키 11개 가로챔, `first_contentful_paint_ms`는 `null`.
- `native_accelerator_suppression_verified: false`가 그대로 기록됩니다. 실제 키 입력 억제는 검증되지 않았습니다.
- 커밋된 `startup-timings.csv`와 `platform-capabilities.json`은 정직합니다. warm이 500ms 가설을 넘는다는 점을 보고서가 직접 밝히고 있고, 내 측정도 같은 결론입니다.
- 타이머는 Rust `run()` 진입부터 재므로 프로세스 생성 구간이 빠집니다. cold 2·3회차에서 CSV 기록까지의 벽시계 시간(749~906ms)이 지표보다 50~200ms 길었습니다. 새 바이너리의 첫 실행은 벽시계 3501ms였지만 원인은 분리하지 못했습니다. 이전 라운드의 CLD-016(SP-02 타이머 시작점, `.orchestration/reports/wave1-e41ff49/SUMMARY.md:31`)과 같은 현상입니다.

### SP-03 CLI 프로브 (빈 TEMP 폴더에서 실행)
- `claude auth status`: 로그인됨, 방식 `claude.ai`, 구독 `team`. 나머지 필드는 출력하지 않았습니다.
- `codex login status`: `Logged in using ChatGPT`.
- `claude -p "Reply OK" --tools "" --no-session-persistence`: `OK`, exit 0, 5.8초.
- `codex exec --ephemeral -s read-only "Reply OK"`: **exit 1** (`Not inside a trusted directory and --skip-git-repo-check was not specified`). `--skip-git-repo-check`를 붙여 다시 실행하니 `OK`, exit 0, sandbox `read-only`. 지시된 명령 그대로는 git 저장소 밖에서 실패합니다.
- 버전은 커밋된 증거(2.1.341, 0.175.0)와 같습니다.

### SP-05 벤치마크·독립 케이스
- 15개 쿼리와 짧은 쿼리 3개(`에러` 625, `AI` 0, `DB` 35)의 히트 수가 커밋된 JSON과 같습니다. `unicode61`은 한국어 복합어 3개에서 0건, `trigram`은 LIKE와 동일 집합입니다.
- 지연(내 값 / 커밋 값): trigram p50 0.57 / 0.73ms, p95 4.64 / 7.27ms, p99 6.54 / 8.07ms.
- 매니페스트: watermark 10, pruned 0, blob 1개 복사. `db_sha256`만 다릅니다(실행마다 달라지는 값).
- 독립 케이스(TEMP 임시 크레이트, 5/5 통과):
  - 다른 프로세스가 같은 DB를 열면 `already owned`로 거부되고(exit 101) 쓰기가 일어나지 않습니다.
  - 커밋 후 크래시 → 같은 명령 재시도는 중복 제거됩니다. 페이로드를 바꾸면 거부됩니다.
  - 미커밋 크래시 → 재시도는 정확히 1번 적용됩니다.
  - 이벤트를 전부 정리한 뒤에도 재전송은 중복 제거되고, 다음 seq는 11로 이어집니다.
  - FTS 연산자·따옴표가 섞인 쿼리 14종이 모두 오류 없이 처리됩니다.

## 3. 교차 점검 및 보안·위생 감사

- **사양 무결성**: `SKIFF_FINAL_DESIGN/`은 `d23f7e8` 이후 변경 없음.
- **PII·시크릿 스캔** (`spikes/`, `docs/`, `scripts/`의 추적 파일): 실제 사용자명, 조직·이메일 도메인, SID, 토큰류(`sk-`, `eyJ`, `ghp_`, `glpat-`, `tskey-`, `Bearer` 리터럴) 모두 0건.
  - `Users\` 경로는 전부 `<REDACTED_USER>` 또는 `<USER>`입니다.
  - 이메일은 `@local.test` 1건뿐입니다.
  - `01-auth*` 로그 3개는 전체를 읽었고 식별 필드는 `<REDACTED>`입니다.
  - git이 바이너리로 취급해 건너뛴 비이미지 파일은 없습니다.
- **git 이력**: HEAD와 `e41ff49`는 깨끗하지만 조상 커밋 `7b28fdd`(2개 파일), `abd7f23`(7개), `2c0982f`(2개)에 사용자명이 남아 있습니다. 이전 라운드 CLD-015(이력 내 PII, `.orchestration/reports/wave1-e41ff49/SUMMARY.md:30`)가 그대로 유효하며, push 전에 처리해야 합니다.
- **분류기 일치**: `test-classifier.mjs`가 이 워크트리의 `raw/`를 읽는 것을 확인했습니다. `agy.sandbox == error`, `pty == unknown` ×3, `codex.mcp == error` 등 단언은 통과합니다.
- **정직한 보고**:
  - SP-03 상태 39개 셀을 보고서 표와 대조했고 `agy.stream` 1개만 다릅니다.
  - SP-01의 `lifecycle.log`, `reattach.log`, `crash-restart.log`, `process-identity.json`, 테스트 수가 보고서 표와 일치합니다.
  - SP-05의 `crash-recovery.log`와 테스트 수가 보고서 표와 일치합니다.
  - SP-02 보고서에는 검증한 리비전 SHA가 적혀 있지 않습니다(CLD-020).
- **정리**: 내가 띄운 프로세스는 남아 있지 않습니다.

## 4. 구조화된 Findings

모두 `source: claude`, `SHA: 373e37d8afde23340110e8e3fb8bc65d4f096f3f`, `status: Open`입니다.

**CLD-017** — `agy.stream`이 매트릭스와 보고서에서 서로 다름
- severity: Medium / category: evidence-integrity / kind: reproduced
- requirement: 능력은 CLI별로 증거에 따라 `supported/unsupported/unknown/error`로 기록 (`02-architecture.md` Agent runtime, `03-delivery.md` SP-03)
- location: `spikes/m0/SP-03/classify-matrix.mjs:31-37`, `spikes/m0/SP-03/raw/capability-matrix.json:139-142`, `spikes/m0/SP-03/report.md:28`, `docs/adr/ADR-003-agent-cli-adapters.md:14`
- expected: 보고서 표(§3 제목이 "Reproduced by `classify-matrix.mjs`")와 매트릭스가 같은 값
- observed: 매트릭스는 `error`, 보고서와 ADR-003은 `supported`. 보고서 §4.4의 `error` 목록에도 빠져 있습니다.
- evidence: `raw/agy/03-stream.log`는 exit 0, 엄격 JSON 5개, `result.status == SUCCESS`, `STREAM_OK` 포함입니다. 분류기의 AGY 성공 판정은 최상위 `status`만 찾는데 스트림 모드는 `result` 아래에 중첩돼 있어 0건이 됩니다. 즉 과대 주장이 아니라 분류기의 거짓 음성이고, raw 증거는 능력을 뒷받침합니다. `test-classifier.mjs`는 이 셀을 단언하지 않습니다.

**CLD-018** — `run-sp01.ps1`을 독립 검증자가 추적 파일 변경 없이 실행할 수 없음
- severity: Low / category: verification-portability / kind: risk (소스 검토, 미실행)
- requirement: 검증자는 구현·증거를 수정하지 않고 같은 SHA에서 독립 실행 (`03-delivery.md` Workflow)
- location: `spikes/m0/SP-01/run-sp01.ps1:8`, `:107`, `:201-203`
- expected: 출력 디렉터리를 바꿀 수 있어야 함
- observed: `raw/`에 고정으로 쓰며 PID·시각이 매번 달라져 추적 파일 4개가 반드시 바뀝니다. `-TargetDir`와 `$PSScriptRoot` 처리, 소유 PID만 종료하는 정리 로직은 문제없습니다.
- evidence: 소스 열람. 같은 시나리오는 TEMP에서 수동 재현해 통과했습니다.

**CLD-019** — 백업 파일을 스토어로 열면 매니페스트 해시와 달라짐
- severity: Low / category: recovery / kind: reproduced
- requirement: 매니페스트·해시를 갖춘 일관된 온라인 백업과 복원 (`02-architecture.md` Persistence, E2E-20)
- location: `spikes/m0/SP-05/src/main.rs:339`, `spikes/m0/SP-05/tests/persistence_tests.rs:329`, `spikes/m0/SP-05/src/lib.rs:957`
- expected: 복원 검증이 백업 원본을 바꾸지 않고, `db_sha256`를 어디선가 검증
- observed: 백업 직후에는 파일 해시가 매니페스트와 같습니다. 벤치·테스트가 쓰는 방식대로 `PersistenceStore::open`으로 연 뒤에는 해시가 달라지고 옆에 `.writelock` 파일이 생깁니다. 무엇이 바뀌었는지는 확인하지 않았습니다. `db_sha256`를 검증하는 테스트는 없습니다.
- evidence: 독립 케이스 I1 (`manifest_matches_file_after_backup=true`, `backup_file_unchanged_after_open_as_store=false`)

**CLD-020** — SP-02 보고서에 검증 대상 SHA가 없음
- severity: Low / category: traceability / kind: reproduced
- requirement: 스파이크마다 정확한 버전/OS/SHA 기록 (`03-delivery.md` M0 spike plans)
- location: `spikes/m0/SP-02/report.md:3-7`
- expected: 다른 스파이크 보고서처럼 리비전 표기
- observed: 브랜치와 "Round 1 Rework"만 있고 SHA가 없습니다.
- evidence: 보고서에서 revision/SHA/commit 검색 시 49행(macOS 절차)만 걸립니다.

Finding으로 올리지 않은 관찰 (SP-05 범위 밖):
- 호스트보다 앞선 커서(예: 9999)로 재동기화하면 빈 `DeltaEvents`가 돌아오고 복원 시점을 알리는 신호가 없습니다. SP-06/SP-13에서 다뤄야 합니다.
- `append_message_atomic`으로 넣은 실제 메시지는 검색 색인에 들어가지 않습니다. 한국어 검색 검증은 별도 픽스처 테이블에서만 이뤄졌습니다.

## 5. macOS 재현 절차 (Blocked 해소용, 미검증)

MacBook에서 후보 SHA를 체크아웃한 뒤 실행합니다. 이 절차는 내가 직접 돌려 보지 못했습니다.

```bash
git rev-parse HEAD   # 373e37d8afde23340110e8e3fb8bc65d4f096f3f 확인
pnpm --dir spikes/m0/SP-02 install --frozen-lockfile
pnpm --dir spikes/m0/SP-02 build
cargo build --release --locked --features custom-protocol \
  --manifest-path spikes/m0/SP-02/src-tauri/Cargo.toml
git status --short   # 빈 출력이어야 함
OUT=$(mktemp -d)
BIN=spikes/m0/SP-02/src-tauri/target/release/sp02-tauri-shell
for L in cold warm-1 warm-2 warm-3; do "$BIN" --sp02-probe --out-dir "$OUT" --run-label "$L"; sleep 2; done
cat "$OUT/startup-timings.csv" "$OUT/platform-capabilities.json"
```

- `CARGO_TARGET_DIR`를 설정해 두었다면 `BIN` 경로를 그에 맞춥니다.
- 프로브가 클립보드를 덮어씁니다.
- 수동 확인: 프로브 플래그 없이 앱을 띄우고 `Cmd+K`, `Cmd+1`~`5`, `Cmd+,`, `Cmd+W`, `Cmd+R`, `Cmd+F`, `Cmd+P`를 실제 키보드로 눌러 "Last Key" 표시와 기본 동작(새로고침·찾기·인쇄·창 닫힘) 발생 여부를 적습니다.
- 회신할 것: CSV, JSON, macOS 버전과 칩, `git status` 출력, 키별 수동 결과.
- SP-01·SP-05는 비Windows 잠금 구현이 스텁이므로 macOS에서 통과하더라도 단일 소유 보장의 증거가 되지 않습니다.

## 6. 독립 게이트 판정

**`PASS_WITH_CONSTRAINTS`**

- Critical/High: 없음.
- Medium 1건(CLD-017): 분류기 수정 후 매트릭스 재생성, 또는 명시적 예외 승인이 필요합니다.
- Low 3건(CLD-018~020): 백로그 가능.
- 이전 라운드 CLD-015(이력 내 사용자명)는 여전히 남아 있어 push 전 처리 대상입니다.
- 통과가 아닌 항목: SP-02 macOS `Blocked`, `run-sp01.ps1` 스크립트 `Not Run`, WebView2 네이티브 단축키 억제 미검증, warm 기동 500ms 가설 미달, SP-01·SP-05 비Windows 경로 미구현.