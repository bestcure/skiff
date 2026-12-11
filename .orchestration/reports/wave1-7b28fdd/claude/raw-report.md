# M0 Wave 1 독립 검증 보고서 (Claude Code)

**게이트 판정: `FAIL_BLOCKING_FOUND`** — SP-03 필수 검사인 분류기 회귀 테스트(`test-classifier.mjs`)가 후보 SHA의 새 체크아웃에서 exit 1로 실패합니다. SP-01·SP-05·SP-02(Windows)는 독립 실행에서 기대대로 동작했고, macOS는 Blocked입니다.

## 1. 검증 헤더

| 항목 | 값 |
|---|---|
| `git rev-parse HEAD` | `7b28fdd19fdccfb81d1c9057c6323da3cde945ed` (일치) |
| 시작 시 `git status --short` | 깨끗함 |
| 워크트리 | `<WORKTREE_ROOT>` |
| OS | Windows 11 Pro 10.0.26300, x86_64 |
| 툴체인 | rustc 1.100.1, cargo 1.100.1, node v24.13.0, pnpm 10.33.0, git 2.52.0.windows.1, pwsh 7.7.1 |
| MSVC | `scripts\env-msvc.ps1` 적용 후 `link.exe` 확인 (MSVC 14.44.35207) |
| WebView2 런타임 | 158.0.4370.61 (보고서와 동일) |
| CLI | `2.1.341 (Claude Code)`, `codex-cli 0.175.0` (보고서와 동일) |
| 빌드·임시 출력 | `$env:CARGO_TARGET_DIR`, `$env:TEMP\sp0x-claude-*` |

사양 문서 8종(AGENTS, docs 01~05, M0-CLAUDE, DEC-001)은 워크트리에서 직접 읽었습니다.

## 2. 독립 실행 매트릭스

| 대상 | 명령 | 기대 | 관측 | 상태 |
|---|---|---|---|---|
| Wave 0 | `git diff d23f7e8 HEAD -- SKIFF_FINAL_DESIGN`, 버전 명령, `env-msvc.ps1` | diff 없음, 툴체인·링커 사용 가능 | diff 없음, 전부 확인. ADR 4건 모두 `Proposed`, `apps/`·`crates/`·`packages/` 없음 | **Passed** |
| SP-01 | `cargo test`, `cargo build --release`, `runtime.exe`/`client.exe`를 `$env:TEMP\sp01-claude\`의 lock으로 직접 실행 | 단위 테스트 5건 통과, 5개 시나리오와 추가 케이스 동작 | 5 passed. 시나리오 전부 기대대로(아래 상세). `run-sp01.ps1`은 실행하지 않고 소스만 검토 | **Passed with Constraints** |
| SP-02 (Windows) | `pnpm install --offline --frozen-lockfile`, `pnpm build`, `cargo build --release --features custom-protocol`, `--sp02-probe` 3회 | 빌드 성공, 콜드 < 1500ms, 웜 > 500ms 가설 초과, `native_accelerator_suppression_verified: false` | 빌드 성공(3분 5초). 콜드 850.82ms, 웜 816.35 / 670.16ms. 클립보드 왕복 성공, 1280x720 | **Passed with Constraints** |
| SP-02 (macOS) | — | WKWebView 시작·단축키·클립보드 측정 | macOS 호스트 접근 불가 | **Blocked** |
| SP-03 | `node .\spikes\m0\SP-03\test-classifier.mjs`, CLI 버전·인증·헤드리스 프로브, PII 스캔 | 분류기 테스트 통과 | **exit 1** (`capability-matrix.json drifted`, 30개 셀이 `error`/`unsupported`로 바뀜). CLI 프로브는 통과 | **Failed** |
| SP-05 | `cargo test`, `cargo run --release -- --run-benchmarks "$env:TEMP\sp05-claude-raw"`, `--crash-probe` 직접 실행 | 테스트 5건 통과, 벤치마크 JSON 생성 | 5 passed(2.81s). 시간 외 필드는 커밋된 raw와 차이 0건 | **Passed with Constraints** |

### SP-01 상세 (릴리스 바이너리 직접 실행)

| 케이스 | 관측 |
|---|---|
| 분리 실행 | exit 0, 프로세스 경로가 이 워크트리의 타깃 바이너리, `127.0.0.1`에만 리슨 |
| lock 파일 ACL | 보호된 DACL, ACE 1개(현재 사용자 F) |
| 중복 실행 | exit 2, `ALREADY_RUNNING` |
| 인증 | 토큰 없음·잘못된 토큰·Basic 스킴 모두 401 (`/health`, `/events`, `/shutdown`) |
| UI 종료 후 재접속 | 런타임 생존, `LAST_SEQ=36` 다음 첫 이벤트 37, 12건 연속, 같은 instance id |
| 정상 종료 | lock 제거, 프로세스 종료 |
| 손상 lock / 0바이트 lock | exit 3, 파일 유지 |
| PID 재사용 위조 lock | exit 0으로 복구, 셸 프로세스 영향 없음 |
| `taskkill /F` 후 재시작 | exit 0, 새 instance id |
| 잘림(추가) | `--max-retained 10`에서 `TRUNCATED_CURSOR` 출력, seq 63~72 단조 증가 |
| 동시 실행 8개(추가) | exit `0,2,2,2,2,2,2,2`, 살아 있는 런타임 1개 |
| 열 수 없는 PID 위조 lock(추가) | PID 4로 위조 시 exit 3 (CLD-004) |

- 정리는 이 타깃 경로의 `runtime.exe`만 대상으로 했고, 종료 시 남은 프로세스는 0개였습니다.
- `run-sp01.ps1` 소스 검토 결과:
  - 바이너리 경로는 `-TargetDir` → `$env:CARGO_TARGET_DIR` → `target` 순으로 찾습니다.
  - 정리는 자신이 등록한 PID만, 이름과 시작 시각이 일치할 때 종료합니다.
  - 실행할 때마다 추적 중인 `raw/` 4개 파일을 덮어씁니다.
- 제약: Windows에서만 검증했습니다. 비Windows용 잠금·시작 시각·ACL 함수는 빈 구현입니다.

### SP-05 상세

- 15개 쿼리의 hit 수, `trigram_exact_set_match`, 짧은 쿼리 폴백, 매니페스트(DB 해시 제외)가 커밋된 raw와 같습니다.
- `unicode61`은 `배포파이프라인`·`파이프라인`·`핸들링`에서 0 hit, trigram은 전 쿼리에서 LIKE와 동일 집합입니다.
- trigram 지연: 내 실행 p50 0.469 / p95 4.285 / p99 4.571ms, 커밋본 0.406 / 4.456 / 4.851ms.
- 크래시 프로브(추가): 두 모드 모두 `0xC0000409`로 중단됐습니다. `node:sqlite`로 따로 열어 본 결과는 다음과 같습니다.
  - `uncommitted_abort`: integrity ok, messages 1, 미커밋 행 0.
  - `committed_abort`: integrity ok, messages 2.
- 제약: 5,000건 합성 코퍼스(템플릿 8종)입니다. 짧은 쿼리 `AI`는 0 hit이라 일치 판정이 내용 없는 일치입니다.

### SP-02 (Windows) 상세

| 실행 | 내 측정 `total_probe_ready_ms` | 커밋된 값 |
|---|---|---|
| cold | 850.82 | 607.69 |
| warm-1 | 816.35 | 593.45 |
| warm-2 | 670.16 | 567.00 |

- "웜 시작이 500ms 가설을 넘는다"는 서술은 맞지만, 커밋된 수치 범위 자체는 재현되지 않았습니다(내 값이 더 높음).
- 콜드는 WebView2 프로필 폴더가 없는 상태 기준이며, OS 캐시까지 비운 콜드는 아닙니다.
- `first_contentful_paint_ms`는 `null`, 합성 단축키 11개 가로채기, `native_accelerator_suppression_verified: false`로 보고서 서술과 일치합니다.
- 프로브가 시스템 클립보드를 덮어씁니다. 실행 전 내용을 저장했다가 복원했습니다.

### SP-03 상세

- **분류기 실패 원인**: 저장소에 `.gitattributes`가 없고 전역 `core.autocrlf=true`라서 로그가 CRLF로 체크아웃됩니다. `lib-probes.mjs`의 `parseLogFile`은 `"--- STDOUT (redacted) ---\n"` 리터럴로 자르므로 stdout이 빈 문자열이 됩니다.
- **교차 확인**: `$env:TEMP` 사본을 LF로 바꾸면 같은 테스트가 통과합니다(`SP-03 CLASSIFIER REGRESSION TESTS PASSED`). 매트릭스 내용 자체는 LF 기준으로 로그와 일치합니다.
- **CLI 프로브**:
  - `claude auth status`: 로그인됨, claude.ai 구독(team), API 키 환경 변수 없음.
  - `codex login status`: `Logged in using ChatGPT`.
  - `claude -p "Reply OK" --tools "" --no-session-persistence`: exit 0, `OK` (약 6초).
  - `codex exec --ephemeral -s read-only "Reply OK"`: **exit 1** (`Not inside a trusted directory`). `--skip-git-repo-check`를 붙이면 exit 0, `OK` (약 12초).

## 3. 교차 확인 및 보안·위생 감사

| 항목 | 결과 |
|---|---|
| `SKIFF_FINAL_DESIGN/` 무결성 | `d23f7e8` 대비 변경 없음 |
| `spikes/`·`docs/`·`scripts/` PII·비밀 스캔 (추적 파일 112개) | 프로필 경로, 실제 이메일, JWT, `sk-`, Bearer 토큰, `.ts.net`, Tailscale IP, 호스트명 모두 0건. 이메일은 픽스처 `fixture@local.test`뿐 |
| `.orchestration/reports/wave1-abd7f23/` (Round 0 보관본) | 실제 Windows 계정명이 프로필 경로로 131회, `session_id` 445회 포함 (CLD-002). 이메일·조직 ID는 없음 |
| 분류기 일치 | 워크트리에서 실패, LF 사본에서 통과 (CLD-001) |
| 정직한 보고 | SP-02·SP-03·SP-05 보고서의 제약 서술은 관측과 일치. SP-01만 판정이 과함 (CLD-009) |
| 워크트리 최종 상태 | `gen/schemas/desktop-schema.json`, `windows-schema.json` 2개가 `M`으로 표시됨 (CLD-003). 되돌리지 않았음. 무시 대상 `node_modules/`, `dist/` 생성됨 |

## 4. 구조화된 발견 사항

공통: `source: claude`, `SHA: 7b28fdd19fdccfb81d1c9057c6323da3cde945ed`, `status: Open`.

| ID | 심각도 | 범주 | kind | 요구 사항 | 위치 |
|---|---|---|---|---|---|
| CLD-001 분류기 테스트가 새 체크아웃에서 실패 | high | 증거 재현성 | reproduced | SP-03 보고서 §4.1 "exact parity" 보장, 04-acceptance "Failed는 통과 아님" | `spikes/m0/SP-03/lib-probes.mjs` `parseLogFile`, `.gitattributes` 없음 |
| CLD-002 보관된 에이전트 원시 스트림에 실제 계정명 | medium | 위생·PII | reproduced | 03-delivery "no credentials/PII in logs", SP-03 §4.2 | `.orchestration/reports/wave1-abd7f23/claude/raw-stream.jsonl`, `codex/raw-events.jsonl` |
| CLD-003 빌드가 추적 파일을 변경 상태로 만듦 | low | 워크트리 위생 | reproduced | 검증 워크트리 무변경 | `spikes/m0/SP-02/src-tauri/gen/schemas/*.json` |
| CLD-004 열 수 없는 PID를 가리키는 lock은 자동 복구 안 됨 | low | 복구·가용성 | reproduced | 02-architecture "reconcile process identity beyond PID" | `spikes/m0/SP-01/src/lib.rs` `query_process_start_time_100ns` |
| CLD-005 클라이언트가 오류 시 lock 레코드를 토큰째 출력 | low | 보안 | reproduced | "no plaintext credentials" | `spikes/m0/SP-01/src/bin/client.rs:90` |
| CLD-006 임시 lock 파일이 ACL 적용 전에 기록됨 | low | 보안 | risk | 사용자 전용 DACL | `spikes/m0/SP-01/src/lib.rs:428-429` |
| CLD-007 `generated_from_logs: true`인데 일부 셀은 고정값 | low | 정직한 보고 | 일부 reproduced | SP-03 "reproduced directly from raw logs" | `spikes/m0/SP-03/classify-matrix.mjs` |
| CLD-008 백업이 누락된 고정 blob을 조용히 건너뜀 | low | 백업 무결성 | risk | 02-architecture "manifest/hash/pinned refs" | `spikes/m0/SP-05/src/lib.rs` `online_backup_with_blobs` |
| CLD-009 SP-01 판정이 "Validated" | low | 정직한 보고 | 소스 확인 | 03-delivery 판정 체계 | `spikes/m0/SP-01/report.md` |
| CLD-010 동시 실행 시 exit 2인데 stdout이 빈 경우 | low | 계약 일관성 | reproduced | 호출자가 stdout JSON을 파싱 | `spikes/m0/SP-01/src/bin/runtime.rs:170` |

기대·관측·증거:

- **CLD-001**
  - 기대: `node test-classifier.mjs`가 exit 0.
  - 관측: exit 1, 30개 셀이 달라짐. `cancel` 3개만 `supported` 유지.
  - 증거: 워크트리 로그는 CR 6 / LF 6, `git ls-files --eol`이 `i/lf w/crlf`. LF 사본에서는 통과.
  - 완화 요소: 실패 방향이 `error`라 능력을 부풀리지는 않습니다. 수정은 `.gitattributes`에 LF 고정 또는 `\r?\n` 분리 정도로 작습니다.
  - 미확인: 구현자 본인 체크아웃에서 통과하는지는 이 워크트리 밖이라 확인하지 못했습니다.
- **CLD-002**
  - 기대: 추적 파일에 계정명 없음.
  - 관측: 두 파일에 66회 + 65회.
  - 참고: 계정명은 git 작성자 이름에도 일부 들어 있습니다. 이번 실행의 스트림에도 같은 경로와 제가 스캔에 쓴 이메일 조각·git 사용자명 패턴이 들어 있으니, 보관 전에 마스킹이 필요합니다.
- **CLD-003**
  - 관측: `cargo build` 후 `git status`에 `M` 2건, `git diff --quiet`는 exit 0.
  - 증거: 두 파일의 원시 해시가 HEAD blob `1d1c4c4f…`와 같아 줄바꿈 차이뿐입니다. 원인은 CLD-001과 같습니다.
- **CLD-004**
  - 관측: PID 4로 위조한 lock에서 `FAIL_CLOSED … (os error 5)` exit 3, lock 유지. 수동 삭제 전까지 시작 불가.
  - 판단: 안전한 방향이지만 복구 절차가 문서에 없습니다.
- **CLD-005**
  - 관측: 죽은 런타임에 클라이언트를 붙이면 stderr에 `auth_token: "<36자>"`가 출력됩니다(`$env:TEMP\sp01-claude\cdead.err`에서 패턴 일치 확인).
  - 판단: 이미 죽은 인스턴스의 토큰이라 영향은 작습니다.
- **CLD-006**
  - 소스상 `fs::write` 다음에 `apply_user_only_acl`을 호출합니다. 그 사이 상속 ACL로 토큰이 노출될 수 있습니다. 실행으로 재현하지는 않았습니다.
- **CLD-007**
  - 실행으로 확인: `claude/12-pty.log`와 `agy/07-mcp.log`를 쓰레기 값으로 바꿔도 상태가 `unknown` 그대로였고, `claude/02-headless.log` 토큰을 바꾸면 `error`로 뒤집혔습니다.
  - 소스 확인만 한 것: codex `approval`·`live_input`, agy `approval`, 버전 문자열이 리터럴입니다.
  - 추가 관측: 로그를 읽지 못하면 `usage` 3개 셀은 `error`가 아니라 `unsupported`가 됩니다. "fail-closed"와 어긋나는 단정적 부정입니다.
- **CLD-008**
  - 소스상 `src_blob.exists()`가 거짓이면 오류 없이 넘어가고 매니페스트에는 고정 목록으로 남습니다. `secrets_excluded: true`는 상수이고, 테스트의 `secrets/`는 애초에 복사 원본이 아닙니다.
- **CLD-009**
  - 보고서 §4.4가 macOS·Linux 미검증을 인정하면서 판정은 제약 없는 "Validated"입니다. "Validated with Constraints"가 맞습니다.
- **CLD-010**
  - 관측: 8개 동시 실행 중 1개가 exit 2, stdout 없음, stderr `ALREADY_LOCKED`만 출력했습니다.

발견 사항 외 관측: SP-02 `tauri.conf.json`의 `csp: null`은 스파이크 범위로 보고 발견 사항에 넣지 않았습니다.

## 5. Blocked 기기(macOS) 사용자 재현 절차

MacBook에서 후보 SHA를 체크아웃한 뒤 실행합니다.

```bash
git checkout 7b28fdd19fdccfb81d1c9057c6323da3cde945ed
# SP-02
pnpm --dir spikes/m0/SP-02 install --frozen-lockfile
pnpm --dir spikes/m0/SP-02 build
cargo build --release --features custom-protocol --manifest-path spikes/m0/SP-02/src-tauri/Cargo.toml
OUT=/tmp/sp02-mac-raw
for L in cold warm-1 warm-2 warm-3; do
  spikes/m0/SP-02/src-tauri/target/release/sp02-tauri-shell --sp02-probe --out-dir "$OUT" --run-label "$L"
done
cat "$OUT/startup-timings.csv" "$OUT/platform-capabilities.json"
# SP-01
cargo test --manifest-path spikes/m0/SP-01/Cargo.toml
cargo build --release --manifest-path spikes/m0/SP-01/Cargo.toml
R=spikes/m0/SP-01/target/release
$R/runtime --detached --lock-file /tmp/sp01-mac.lock.json; echo "exit=$?"
$R/runtime --detached --lock-file /tmp/sp01-mac.lock.json; echo "exit=$?"   # 2가 나와야 함
ls -l /tmp/sp01-mac.lock.json
$R/client --lock-file /tmp/sp01-mac.lock.json --shutdown
```

- **SP-02**: 실제 키보드로 `Cmd+K`, `Cmd+1..5`, `Cmd+,`, `Cmd+W`, `Cmd+R`을 눌러 앱이 가로채는지 기록합니다. 프로브 실행 전 클립보드 내용을 따로 보관하세요.
- **SP-01**: 소스상 예상(실행 전)으로는 두 번째 실행이 exit 2가 아니고 런타임이 2개 뜰 수 있습니다. 비Windows에서는 `flock`이 없고 시작 시각 조회가 항상 `None`이기 때문입니다. `ps`로 런타임 개수와 lock 파일 권한(0600 여부)을 함께 기록해 주세요.
- 결과 CSV·JSON과 종료 코드를 전달해 주시면 해당 행을 다시 판정합니다.

## 6. 독립 게이트 판정

**`FAIL_BLOCKING_FOUND`**

- **근거**: CLD-001(high, 재현됨). 필수 검사가 후보 SHA의 새 체크아웃에서 결정적으로 실패하고 원인이 확인됐으므로 `INCONCLUSIVE`가 아닙니다. Failed 행이 있어 `PASS_WITH_CONSTRAINTS`도 아닙니다.
- **재작업 범위**: 줄바꿈 고정(CLD-001·003), 보관 스트림 마스킹(CLD-002)이 최소입니다. 나머지 low 항목은 백로그로 둘 수 있습니다.
- **재검증 범위**: 새 SHA에서 SP-03 분류기 테스트, 위생 스캔, SP-02 빌드 후 `git status`를 다시 봅니다. SP-01·SP-05 실행 결과는 해당 코드가 바뀌지 않으면 영향받지 않습니다.
- **남는 제약**: macOS 전체(Blocked), 네이티브 단축키 억제 미검증, 3개 CLI의 `pty`와 일부 `approval`·`live_input`·`mcp` 셀 `unknown`/`error`, AGY CLI는 이번에 독립 실행하지 않았습니다(지정 범위 밖).