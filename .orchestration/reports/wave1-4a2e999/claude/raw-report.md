# M0 Wave 1 독립 검증 보고 (Claude Code)

판정은 **`PASS_WITH_CONSTRAINTS`** 입니다. 차단급(Critical/High) 발견은 없고, 신규 Medium 1건·Low 2건과 이월 Low 1건이 열려 있으며 macOS는 `Blocked`입니다.

## 1. 검증 헤더

| 항목 | 값 |
|---|---|
| `git rev-parse HEAD` | `4a2e999231486baea66951f8f100bb0b2e5e7572` (요구 SHA와 일치) |
| `git status --short` | 시작·종료 모두 빈 출력 (추적 파일 변경 0) |
| 워크트리 | `<WORKTREE_ROOT>` |
| OS / 하드웨어 | Windows 11 Pro 10.0.26300, x86_64, Ryzen 5 5600G, RAM 47GB |
| 도구 | rustc 1.100.1, cargo 1.100.1, node v24.13.0, pnpm 10.33.0, git 2.52.0, pwsh 7.7.1, MSVC 14.44.35207, WebView2 158.0.4370.61 |
| CLI | Claude Code 2.1.341, codex-cli 0.175.0, agy 1.5.28 |
| 빌드 출력 | `$env:CARGO_TARGET_DIR` (TEMP 아래, 워크트리 밖) |

명세 8개 문서(`SKIFF_FINAL_DESIGN/` 7개와 `docs/decisions/DEC-001-m0-baseline.md`)는 워크트리에서 직접 읽었습니다.

## 2. 독립 실행 매트릭스

| 대상 | 명령 | 기대 | 관측 | 상태 |
|---|---|---|---|---|
| **Wave 0** | `git diff d23f7e8 HEAD -- SKIFF_FINAL_DESIGN`, 버전 확인, `. .\scripts\env-msvc.ps1` 후 `link.exe` 조회 | diff 없음, 도구·링커 사용 가능 | diff 빈 출력. 버전은 위 표와 같고 `link.exe`는 MSVC 14.44.35207 경로에서 잡힘 | **Passed with Constraints** (`env-msvc.ps1`은 이 PC의 MSVC·SDK 경로가 하드코딩됨) |
| **SP-01** 단위 테스트 | `cargo test --manifest-path .\spikes\m0\SP-01\Cargo.toml` | 전부 통과 | `8 passed; 0 failed` (프롬프트의 5개가 아니라 8개. 5개 항목은 모두 포함) | Passed |
| **SP-01** 스크립트 | `cargo build --release …` 후 `powershell -File run-sp01.ps1 -RawDir <TEMP> -TmpDir <TEMP>` | 5개 시나리오 통과, 워크트리 깨끗 | `SP-01 ALL SCENARIOS PASSED`, exit 0. 중복 실행 exit 2, 손상 락 exit 3, 위조 PID 락 복구, `taskkill /F` 후 새 instance_id. 남은 `runtime` 프로세스 0, `git status` 빈 출력 | Passed |
| **SP-01** 독립 케이스 | `runtime.exe`/`client.exe`를 TEMP 락 파일로 직접 실행 | 아래 참조 | 아래 참조 | Passed |
| **SP-01 종합** | | | Windows만 검증. 비Windows 락·ACL·시작 시각 조회는 스텁 | **Passed with Constraints** |
| **SP-05** 테스트 | `cargo test --manifest-path .\spikes\m0\SP-05\Cargo.toml` | 전부 통과 | `10 passed; 0 failed` (프롬프트의 5개가 아니라 10개), 1.38초 | Passed |
| **SP-05** 벤치마크 | `cargo run --release … -- --run-benchmarks "$env:TEMP\sp05-claude-raw"` | JSON 2개 생성, trigram이 LIKE와 같은 집합 | exit 0. 15개 질의 모두 `trigram_exact_set_match: true`. 짧은 질의 3개 일치(625 / 0 / 35). 백업 매니페스트 watermark 10, blob 1개 복사·검증 | Passed |
| **SP-05** 독립 케이스 | 릴리스 exe `--crash-probe` 2개 모드 후 `node:sqlite` 읽기 전용 검사 | 미커밋 0행, 커밋분 보존 | 두 경우 모두 `integrity_check=ok`, FK 위반 0. `uncommitted_abort`는 메시지 1·이벤트 1, `committed_abort`는 메시지 2·이벤트 [1,2] | Passed |
| **SP-05 종합** | | | 비Windows `.writelock`은 스텁, 5,000건 합성 코퍼스 한정 | **Passed with Constraints** |
| **SP-02 (Windows)** | `pnpm install --offline --frozen-lockfile`, `pnpm build`, `cargo build --release --features custom-protocol`, `--sp02-probe` 3회 | 빌드 성공, cold < 1500ms, warm < 500ms(가설) | 세 빌드 모두 exit 0. cold **629.59ms**, warm-1 **637.88ms**, warm-2 **682.69ms**. 1280x720, dpr 1.0, 클립보드 왕복 true, 합성 단축키 11개 가로챔, `native_accelerator_suppression_verified: false` | **Passed with Constraints** |
| **SP-02 (macOS)** | 실행 불가 | WKWebView 시작 시간·Cmd 단축키·클립보드 | macOS 호스트에 접근할 수 없음 | **Blocked** |
| **SP-03** | `node test-classifier.mjs`, CLI 버전·인증, 헤드리스 프로브 2건 | 분류기 재현, 인증 확인, `OK` 응답 | `SP-03 CLASSIFIER REGRESSION TESTS PASSED`. Claude는 claude.ai 구독 로그인(API 키 없음), Codex는 `Logged in using ChatGPT`. 두 프로브 모두 exit 0에 `OK` (4.3초 / 8.1초) | **Passed with Constraints** (pty 3종과 5개 항목이 `unknown`, `codex.mcp`·`agy.sandbox`는 `error`, 신규 CLD-021) |

**SP-01 독립 케이스 결과**
- **동시 실행 경합:** 8개를 동시에 띄우자 exit 0이 1개, exit 2가 7개였고(`ALREADY_RUNNING` 6, `ALREADY_LOCKED` 1) 살아 있는 runtime은 1개였습니다.
- **인증:** `/health`, `/events`, `/shutdown` 각각에 헤더 없음·틀린 토큰·소문자 `bearer`·`Basic` 방식을 보냈고 12건 모두 401이었습니다. 올바른 토큰은 200이었고, 무인증 종료 시도 뒤에도 프로세스가 살아 있었습니다.
- **락 파일 권한:** ACE 1개, 상속 차단(`D:PAI(A;;FA;;;<SID>)`)이었습니다. 리스너는 `127.0.0.1`에만 바인딩됐습니다.
- **버퍼 잘림:** `--max-retained 20`에서 `TRUNCATED_CURSOR`가 나왔고, 돌려받은 20개(seq 123–142)는 연속·단조 증가였습니다.
- **UI 종료 생존:** 실행한 셸 트리를 `taskkill /F /T`로 죽여도 runtime이 살아 있었고 `/health`에 응답했습니다.
- **위조 락:** PID 4(System)를 가리키는 락은 exit 3으로 거부되고 파일이 보존됐습니다. 죽은 PID 락은 새 instance_id로 복구됐습니다.

**SP-02 측정 조건**
- 표본은 3회이고, 릴리스 빌드 직후 SP-01 테스트가 일부 겹친 상태에서 쟀습니다.
- "cold"는 새 WebView2 데이터 폴더라는 뜻뿐입니다(`EBWebView` 생성 확인).
- 제 수치는 커밋된 범위(567–608ms)보다 높고 warm이 cold보다 빠르지 않았습니다. warm이 500ms 가설을 넘는다는 결론은 같습니다.

**지시와 다르게 한 것**
- `run-sp01.ps1`은 `-RawDir`/`-TmpDir`로 TEMP에 출력했습니다.
- pnpm에 `--frozen-lockfile`, codex에 `--skip-git-repo-check`(TEMP가 git 저장소가 아니어서)를 붙였습니다.
- SP-02 출력·데이터 폴더는 이전 라운드 잔여물과 섞이지 않게 `$env:TEMP\sp02-claude-raw\r4-<시각>`, `…\sp02-claude-wv2\r4-<시각>`을 썼습니다.
- 크래시 프로브의 종료 코드는 Git Bash가 보고한 127입니다(abort이므로 0이 아니면 정상).

**부작용**
- SP-02 프로브가 시스템 클립보드를 프로브 토큰으로 3번 덮어썼습니다. 복사해 둔 내용이 있었다면 사라졌습니다.
- 워크트리에 무시 대상인 `spikes/m0/SP-02/node_modules/`, `dist/`가 남아 있습니다.
- `$env:TEMP` 아래 `sp01-claude-*`, `sp02-claude-*`, `sp05-claude-*`, `sp03-claude-probe`, `skiff-claude-logs`가 남아 있습니다.

## 3. 교차 확인과 보안·위생 점검

| 점검 | 결과 |
|---|---|
| `SKIFF_FINAL_DESIGN/` 무결성 | `d23f7e8` 대비 변경 0 |
| M1 스캐폴딩 / ADR 상태 | `apps/`, `crates/`, `packages/` 없음. ADR 4개 모두 `Proposed` |
| provenance(출처 해시 목록) | `node spikes\m0\generate-provenance.mjs --verify` → `PROVENANCE VERIFIED OK (50 sources, 54 raw files)` |
| 분류기 동등성 | `raw/capability-matrix.json`이 원시 로그에서 그대로 재생성됨(LF/CRLF 동일). `agy.sandbox=error`, pty 3종 `unknown`, `codex.mcp=error`. `report.md` 표와 13개 항목 × 3개 CLI 전부 일치 |
| `05-file` 재프로브 | 3개 로그 모두 명령 헤더가 축약 없이 기록됐고 프롬프트에 토큰이 없으며 SHA-256만 기록됨 |
| SP-02 정직성 | `native_accelerator_suppression_verified: false`, warm 567–593ms로 가설 미달 명시, macOS `Blocked` 명시. SP-02 코드·원시 증거는 `7b28fdd` 이후 `report.md`만 변경됨 |
| 보고서 수치 대조 | SP-01(8 passed, PID 32224, LAST_SEQ 22→33)과 SP-05(10 passed 10.99초, 크래시 8.80초, FTS 적중 수)가 커밋된 원시 로그와 일치 |
| 비밀·개인 정보 스캔 (HEAD 추적 파일 166개) | 실명, 이메일(픽스처 `fixture@local.test` 제외), 가려지지 않은 프로필 경로, SID, 토큰류, Tailscale IP·`.ts.net`, 호스트명, `.env`·키 파일 모두 0건. 이미지 외에 git이 바이너리로 보는 파일 없음 |
| 환경 식별자 노출 | **있음** → CLD-021 |
| git 이력 | 실제 프로필 이름이 들어간 조상 커밋 4개가 그대로 있음 → CLD-015 이월 |

**이전 발견 사항의 현재 상태**
- **CLD-017** (AGY 스트림 분류 불일치): 해소. `agy.stream=supported`가 분류기로 재현됩니다.
- **CLD-018** (`run-sp01.ps1`이 추적 파일을 더럽힘): 해소. `-RawDir`/`-TmpDir`로 실행해 워크트리가 깨끗했습니다.
- **CLD-019** (백업 해시가 열기 후 달라짐): 해소로 봅니다. 읽기 전용 검증이 들어간 테스트와 벤치마크가 통과했습니다.
- **CLD-020** (SP-02 보고서에 검증 SHA 누락): 해소.
- **CLD-015** (이력 속 개인 경로): Open 유지.

## 4. 구조화된 발견 사항

세 건 모두 `source: claude`, `SHA: 4a2e999231486baea66951f8f100bb0b2e5e7572`, `status: Open`, `kind: reproduced` 입니다.

| ID | 심각도 | 범주 | 요구 사항 | 위치 |
|---|---|---|---|---|
| **CLD-021** | Medium | security / privacy-hygiene | `03-delivery.md` M0 스파이크 계획(로그 위생), SP-03 `report.md` §1의 "zero PII/username leaks" | `spikes/m0/SP-03/raw/claude/03-stream.log:8`, `05-file.log:9`, `09-live-input.log:8,12`, `lib-probes.mjs:28-47` |
| **CLD-022** | Low | side-effect / reporting | `AGENTS.md`(일회용 픽스처), `03-delivery.md` "Use disposable fixtures" | `spikes/m0/SP-02/src/App.tsx:76-79`, `spikes/m0/SP-02/report.md` |
| **CLD-023** | Low | observability / recovery | `02-architecture.md` Persistence(시작 시 락·프로세스 신원 정합), Security(Audit) | `spikes/m0/SP-01/src/bin/runtime.rs:102-104, 286-302` |

**CLD-021 — Claude 원시 로그에 사용자 환경 목록이 그대로 들어 있음**
- **기대:** 커밋되는 원시 로그에는 검증에 필요한 정보만 남고, 사용자의 개인·업무 환경은 가려져야 합니다.
- **관측:** Claude `stream-json`의 `init` 이벤트가 통째로 커밋돼 있습니다. MCP 서버 이름 22개, 스킬 63개(고객사 프로젝트 약칭이 들어간 개인 스킬 이름 포함), 플러그인 10개, 메모리 경로가 담겨 있습니다. 가림 함수는 이메일·비밀·프로필 경로만 처리합니다.
- **증거:** `git grep`으로 세 파일 네 줄에서 확인했습니다. `05-file.log`는 Round 4에서 새로 생성된 파일입니다.
- **판단:** 자격 증명이나 실명은 아니어서 차단급은 아닙니다. 원격 push 전에 `init` 이벤트를 허용 목록 방식으로 줄이거나 명시적 예외 승인을 받아야 합니다. 이전 라운드의 제 스캔이 이것을 놓쳤습니다.

**CLD-022 — SP-02 프로브가 시스템 클립보드를 복원 없이 덮어씀**
- **기대:** 프로브가 사용자 상태를 바꾸지 않거나, 바꾼다면 보고서에 경고가 있어야 합니다.
- **관측:** `writeText(probeToken)` 후 원래 내용을 되돌리지 않습니다. Windows `report.md`에는 경고가 없고 macOS 안내서에만 있습니다.
- **증거:** 프로브 3회 실행 뒤 `Get-Clipboard` 값이 `skiff-sp02-clip-<숫자>` 형식이었습니다.

**CLD-023 — 오래된 락 복구 사유가 어디에도 남지 않음**
- **기대:** 락을 복구했다는 사실과 사유(죽은 PID인지, PID 재사용인지)를 호출자나 로그에서 확인할 수 있어야 합니다.
- **관측:** `RECOVERED_STALE_LOCK` 메시지는 분리 실행된 자식의 stderr로만 나가는데 그 stderr가 null입니다. 실행기의 JSON 출력에도 복구 여부가 없습니다.
- **증거:** `run-sp01.ps1` 실행 결과의 시나리오 4·5에서 `Stderr:`가 빈 줄이었습니다. 커밋된 `raw/crash-restart.log`도 같습니다.

발견 사항에 넣지 않은 관측:
- SP-02 `tauri.conf.json`의 `csp: null`은 스파이크 한정으로 보며, 이전 라운드에서 이미 기록됐습니다.
- SP-01 `report.md` §2는 `run-sp01.ps1`을 "이번 실행" 명령으로 적었지만 생명주기 로그 4개는 Round 3 것을 보존한 것입니다. provenance 목록에는 `preserved_round3_373e37d`로 정확히 표시돼 있습니다.

## 5. Blocked 기기(macOS) 재현 절차

저장소의 `docs/verification/macos-platform-repro.md`를 그대로 따르면 됩니다. 요약하면 다음과 같습니다.

1. MacBook에서 `git checkout 4a2e999231486baea66951f8f100bb0b2e5e7572` 후 `git status --short`가 비어 있는지 확인합니다.
2. `sw_vers`, `uname -m`, `rustc --version`, `cargo --version`, `node --version`, `pnpm --version`, `xcodebuild -version`을 기록합니다.
3. 빌드합니다.
   ```bash
   pnpm --dir spikes/m0/SP-02 install --frozen-lockfile
   pnpm --dir spikes/m0/SP-02 build
   cargo build --release --locked --features custom-protocol --manifest-path spikes/m0/SP-02/src-tauri/Cargo.toml
   ```
4. 클립보드 내용을 따로 저장해 둔 뒤(CLD-022) 프로브를 4회 돌립니다.
   ```bash
   OUT=$(mktemp -d); BIN=spikes/m0/SP-02/src-tauri/target/release/sp02-tauri-shell
   for L in cold warm-1 warm-2 warm-3; do "$BIN" --sp02-probe --out-dir "$OUT" --run-label "$L"; sleep 2; done
   cat "$OUT/startup-timings.csv" "$OUT/platform-capabilities.json"
   ```
5. `--sp02-probe` 없이 실행해 실제 키보드로 `Cmd+K`, `Cmd+1..5`, `Cmd+,`, `Cmd+R`, `Cmd+F`, `Cmd+P`, `Cmd+W`를 누르고, 앱이 가로챘는지와 기본 동작(새로 고침·찾기·인쇄·종료)이 일어났는지를 표로 적습니다.
6. 2번 출력, CSV·JSON 원본, 단축키 표, 빌드·실행 후 `git status --short`를 돌려주시면 됩니다.

안내서에 없는 주의점이 하나 있습니다. macOS에는 `WEBVIEW2_USER_DATA_FOLDER`에 해당하는 것이 없어 cold/warm 기준이 정해져 있지 않습니다. "cold"를 어떻게 만들었는지(재부팅 직후, 앱 데이터 삭제 후 등) 함께 적어 주셔야 수치를 해석할 수 있습니다.

## 6. 독립 게이트 판정

**`PASS_WITH_CONSTRAINTS`**

- **통과 근거:** Wave 0, SP-01, SP-02(Windows), SP-03, SP-05를 같은 SHA에서 직접 실행해 모두 재현했고, 보고서 수치와 원시 증거가 일치합니다.
- **제약:**
  - SP-02 macOS는 `Blocked`이며 통과가 아닙니다.
  - SP-01·SP-05의 비Windows 경로는 스텁입니다.
  - warm 시작 500ms 가설은 미달입니다(제 측정 638–683ms).
  - 네이티브 단축키 억제는 검증되지 않았습니다.
  - SP-03의 `unknown`·`error` 항목이 남아 있습니다.
- **열린 발견:** CLD-021(Medium)은 수정하거나 명시적 예외가 필요합니다. CLD-022·CLD-023(Low)과 CLD-015(Low 이월)는 백로그로 둘 수 있지만, CLD-021과 CLD-015는 원격 push 전에 정리해야 합니다.