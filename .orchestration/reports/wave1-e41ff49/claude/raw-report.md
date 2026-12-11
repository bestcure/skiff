# 독립 검증 보고서 — M0 Wave 1 (Claude Code)

판정은 **`PASS_WITH_CONSTRAINTS`** 입니다. Critical·High 지적은 없고, Medium 1건(CLD-011)은 수정하거나 명시적 예외 승인이 필요하며, macOS는 `Blocked`로 통과가 아닙니다.

## 1. Verification Header

| 항목 | 값 |
|---|---|
| `git rev-parse HEAD` | `e41ff493e5a3a83b723cf4381c7ad517bb22c65e` (시작·종료 시 모두 일치) |
| 작업 트리 | `<WORKTREE_ROOT>`, 분리 HEAD |
| `git status --short` | 시작·각 단계 후·종료 시 모두 비어 있음 |
| OS | Windows 11 Pro `10.0.26300`, x86_64, PowerShell 7.7.1, Git 2.52.0 (`core.autocrlf=true`) |
| 툴체인 | rustc 1.100.1, cargo 1.100.1, node v24.13.0, pnpm 10.33.0, MSVC 14.44.35207, WebView2 158.0.4370.61 |
| CLI | Claude Code 2.1.341, codex-cli 0.175.0, agy 1.5.28 (커밋된 매트릭스는 1.5.27) |
| 증거 위치 | `$env:TEMP\skiff-claude-evidence\` (사용자명 가림 처리) |

스펙 8개 문서(`AGENTS.md`, `docs/01`~`05`, `prompts/M0-CLAUDE.md`, `DEC-001`)는 작업 트리에서 직접 읽었습니다.

실행 중 생긴 일:
- **첫 SP-01 수동 실행이 멈춤**: 원인은 CLD-011이며, 남은 런타임 1개는 내 잠금 파일 경로로 식별해 종료했습니다.
- **클립보드**: SP-02 프로브가 시스템 클립보드를 덮어쓰므로 실행 전 텍스트를 저장했다가 복원했습니다.
- **작업 트리 잔여물**: gitignore 대상인 `spikes/m0/SP-02/node_modules/`와 `dist/`가 남아 있습니다(추적 파일 변경 없음).
- **증거 로그 오염**: `sp02-build.log`는 내 도우미 함수 이름 충돌로 본문이 깨졌습니다. 종료 코드 기록은 유효합니다.

## 2. Independent Execution Matrix

| 영역 | 명령 | 기대 | 관찰 | 상태 |
|---|---|---|---|---|
| Wave 0 | `git diff d23f7e8 HEAD -- SKIFF_FINAL_DESIGN` | 비어 있음 | 0줄 | Passed |
| Wave 0 | 버전 확인 4종, `. .\scripts\env-msvc.ps1` | 툴체인·링커 사용 가능 | `link.exe`·`cl.exe` 모두 MSVC 14.44.35207 경로로 해석됨 | Passed with Constraints (스크립트가 MSVC/SDK 버전을 고정 경로로 박아 둠) |
| SP-01 | `cargo test --manifest-path .\spikes\m0\SP-01\Cargo.toml` | 전부 통과 | 6 passed, 0 failed (요청서는 5개라 했으나 실제 6개, 토큰 가림 테스트 포함) | Passed |
| SP-01 | `cargo build --release ...` | 성공 | exit 0 | Passed |
| SP-01 | `run-sp01.ps1` 자체 | — | 추적 중인 `raw/*.log`를 덮어쓰므로 실행하지 않고 소스만 검토 | Not Run |
| SP-01 | `runtime.exe`/`client.exe`를 `$env:TEMP\sp01-claude\`의 잠금 파일로 수동 실행 | 스크립트 5개 시나리오 + 추가 케이스 | 아래 SP-01 상세 참조 | Passed with Constraints (CLD-011, Windows 전용) |
| SP-02 (Windows) | `pnpm install --offline --frozen-lockfile`, `pnpm build`, `cargo build --release --locked --features custom-protocol` | 성공 | 모두 exit 0, 추적 파일 변경 없음 | Passed |
| SP-02 (Windows) | `--sp02-probe` cold 1회 + warm 2회 | 창 1280x720, 클립보드 왕복, warm > 500ms 가설 | 아래 SP-02 상세 참조 | Passed with Constraints |
| SP-02 (macOS) | — | WKWebView 시작 시간·Cmd 단축키·클립보드 | 접근 가능한 macOS 호스트 없음 | **Blocked** |
| SP-03 | `node .\spikes\m0\SP-03\test-classifier.mjs` | 통과, 매트릭스 재현 | exit 0, 메모리 내 재생성 결과가 커밋본과 동일 | Passed |
| SP-03 | `claude --version`, `claude auth status`, `codex --version`, `codex login status` | 로그인 상태 | 둘 다 로그인됨(구독 인증, API 키 없음) | Passed |
| SP-03 | `claude -p "Reply OK" --tools "" --no-session-persistence` | `OK` | `OK`, exit 0 | Passed |
| SP-03 | `codex exec --ephemeral -s read-only "Reply OK"` (지정 그대로) | `OK` | exit 1: git 저장소가 아닌 TEMP 디렉터리 거부 | Failed (환경 조건) |
| SP-03 | 위에 `--skip-git-repo-check` 추가 | `OK` | `OK`, exit 0, `sandbox: read-only`, 디렉터리에 파일 없음 | Passed |
| SP-03 | 종합 | — | PTY 3종·일부 approval/live_input/mcp는 `unknown`, `codex.mcp`·`agy.sandbox`는 `error` | Passed with Constraints |
| SP-05 | `cargo test --manifest-path .\spikes\m0\SP-05\Cargo.toml` | 전부 통과 | 6 passed, 0 failed (요청서는 5개, 실제 6개) | Passed |
| SP-05 | `cargo run --release --locked ... -- --run-benchmarks "$env:TEMP\sp05-claude-raw"` | JSON 2개 생성 | 아래 SP-05 상세 참조 | Passed |
| SP-05 | 추가 독립 케이스(TEMP 일회용 크레이트, Python sqlite3) | — | 충돌 원자성 확인, 경계 조건 4건 재현 | Passed with Constraints (CLD-012, CLD-013) |

### SP-01 상세 (수동 실행)
- **분리 실행·단일 인스턴스**: 시작 exit 0. 중복 실행은 분리·전경 모두 exit 2에 `ALREADY_RUNNING` JSON을 냈습니다.
- **프로세스 식별**: 잠금 파일의 PID·시작 시각이 OS 값과 일치하고 인스턴스 ID는 UUIDv7입니다.
- **잠금 파일 권한**: `Get-Acl` 기준 `protected=True aceCount=1 rights=FullControl aceIsMe=True`입니다.
- **인증**: 헤더 없음, 틀린 토큰, `Basic` 스킴, 토큰 앞 20자 네 경우 모두 `/health`·`/events`·`/shutdown`에서 401이었고, 런타임은 계속 살아 있었습니다. 리스너는 `127.0.0.1`에만 바인딩됩니다.
- **UI 닫기·재접속**: 클라이언트 종료 1.5초 뒤 런타임이 살아 있었고, `after_seq=15` 재접속에서 seq 16~26을 빠짐없이 같은 인스턴스 ID로 받았습니다.
- **정상 종료**: 잠금 파일이 제거되고 프로세스가 사라졌습니다.
- **손상된 잠금 파일**: 깨진 JSON과 빈 파일 모두 exit 3, 파일 보존.
- **PID 재사용**: 셸 PID로 위조한 잠금에서 정상 시작했고 셸은 건드리지 않았습니다.
- **강제 종료 후 재시작**: `taskkill /F` 후 재시작 exit 0, 새 인스턴스 ID. 죽은 런타임에 붙은 클라이언트는 exit 1이고 stderr에 토큰이 없었습니다.
- **동시 실행 6개**: 종료 코드 `0,2,2,2,2,2`, `STARTED_DETACHED` 1개, 살아남은 런타임 1개, stdout이 빈 경우 없음.
- **정리**: 내가 띄운 PID만(시작 시각 대조) 정리했고 잔여 0개입니다.
- **`run-sp01.ps1` 소스 검토**: `$PSScriptRoot` 기준 경로, `-TargetDir` → `$env:CARGO_TARGET_DIR` → 로컬 `target` 순서, PID+시작 시각+프로세스명으로 자기 것만 종료하는 구조를 확인했습니다. `taskkill`·`icacls`를 쓰는 Windows 전용 스크립트입니다.

### SP-02 상세 (Windows)

| 실행 | setup_ms | effect_mount_ms | fcp | after_clipboard_ms | total_probe_ready_ms |
|---|---|---|---|---|---|
| cold | 494.19 | 83.20 | null | 198.10 | 674.37 |
| warm-1 | 453.37 | 65.10 | null | 197.30 | 639.87 |
| warm-2 | 455.97 | 58.70 | null | 178.90 | 623.54 |

- 창 1280x720, DPR 1.0, 클립보드 왕복 성공, 합성 단축키 11개 가로챔, `native_accelerator_suppression_verified: false`.
- 커밋된 값(cold 607.69, warm 567.00~593.45)보다 약 5~10% 느리지만 같은 대역입니다. warm이 500ms 가설을 넘는다는 보고는 정직합니다.
- 버전 주장(Tauri 2.13.0, React 19.3.1, Vite 6.4.6, WebView2 158.0.4370.61)은 lockfile·레지스트리와 일치합니다.
- **관찰(원인 미확정)**: 첫 cold 실행은 프로세스 수명이 4072ms였는데 보고 지표는 674ms였습니다. 새 프로필로 한 두 번째 cold는 967ms(지표 653ms)로 재현되지 않았습니다. 지표는 Rust `run()` 진입부터 재므로 그 이전 구간은 포함되지 않습니다.
- "cold"는 WebView2 프로필만 새것이고 OS 파일 캐시는 따뜻한 상태입니다.

### SP-05 상세
- **벤치마크**: 15개 질의 모두 trigram 결과가 LIKE 기준 집합과 동일했습니다. unicode61은 `배포파이프라인`·`파이프라인`·`핸들링`에서 0건이었습니다.
- **지연**: trigram p50 0.54ms / p95 4.34ms / p99 6.65ms (커밋본 0.47 / 4.37 / 4.82). 문서 5,000건 규모입니다.
- **짧은 질의**: `에러` 625건, `AI` 0건, `DB` 35건으로 LIKE와 일치합니다.
- **백업 매니페스트**: 워터마크 10, 복사된 blob 1개, blob 해시가 커밋본과 같습니다.
- **충돌 프로브(Python sqlite3 3.50.4로 확인)**: 커밋 전 중단은 `integrity=ok`, 메시지·이벤트·영수증 각 1건, 미커밋 행 0건. 커밋 후 중단은 각 2건, seq 1·2 연속.
- **테스트 단언 확인**: 동시 쓰기(51건, 브로드캐스트 순서), 롤백 시 이벤트 0건, 누락 blob·해시 불일치 시 부분 백업 삭제를 테스트가 실제로 단언합니다.

## 3. Cross-Check & Security/Hygiene Audit

- **`SKIFF_FINAL_DESIGN/` 무결성**: `d23f7e8` 대비 변경 0줄.
- **PII·비밀 스캔(HEAD 추적 파일, `spikes`·`docs`·`scripts`·`.orchestration`)**: 실제 사용자명, 이메일, `C:\Users\<실명>`, `/Users/`, SID, 토큰 접두사, Bearer 토큰, 조직명·메일 도메인, Tailscale 주소 모두 0건입니다. 호스트명 1건은 `pnpm-lock.yaml`의 해시 문자열 안 우연 일치입니다.
- **스캔 참고**: SP-03 원시 로그에 CLI 세션 UUID 51건과 저장소 경로 `<REPO_ROOT>`가 있습니다. 자격 증명은 아닙니다.
- **git 이력**: HEAD는 깨끗하지만 조상 커밋에 사용자명이 든 파일이 남아 있습니다(CLD-015).
- **분류기 일치**: 재생성 결과가 커밋본과 동일하고 `agy.sandbox=error`, PTY 3종 `unknown`, `codex.mcp=error`가 맞습니다.
- **보안 셀 원시 로그**:
  - `claude.approval`·`claude.sandbox`: `permission_denials`에 `Write` 거부 항목이 실제로 있습니다.
  - `codex.sandbox`: OS 수준 쓰기 거부(`PermissionDenied`)가 기록돼 있습니다.
  - `agy.sandbox`: `print_timeout` exit 3입니다.
  - 로그에 쓰인 플래그 8종은 설치된 `claude --help`에 모두 있습니다.
- **정직성**: ADR 4건 모두 `Proposed`, SP-02의 미검증 항목과 macOS `Blocked` 표기는 정확합니다. 불일치는 CLD-014로 묶었습니다.

### 이전 라운드(7b28fdd) 지적 회귀 확인

| ID | 결과 |
|---|---|
| CDX-006 | 해결: 무동작 성공·빈 거부 배열이 `error`로 분류됨(부정 테스트 통과) |
| CDX-016 | 해결: 누락·디렉터리 생략·해시 불일치 시 백업 실패와 부분 파일 삭제 |
| CLD-001 / CDX-017 | 해결: `.gitattributes` 적용, `autocrlf=true`에서도 로그가 LF로 체크아웃되고 테스트 통과 |
| CDX-004 | 해결: `write_pool` 비공개, 읽기 풀로 쓰기 시도 거부됨 |
| CDX-009 / CLD-002 | HEAD에서는 해결, 이력에는 잔존(CLD-015) |
| CDX-010 / CLD-006 | 해결: 생성 시점 DACL |
| CDX-013 | 해결: 원시 문자열 누적 0건, `appendBounded` 18곳 |
| CDX-014 | 부분 해결: 단위 테스트 로그는 추가됐으나 보고서에 소스 SHA 없음, 명령 표기 축약 잔존(CLD-014) |
| CLD-003 | 해결: 빌드 후 `gen/schemas` 변경 없음 |
| CLD-004 | 문서화로 종결: 시스템 소유 PID(4, csrss)를 가리키는 잠금은 지금도 exit 3으로 시작을 거부하며, 수동 복구 절차가 `SP-01/report.md` §4.2에 있음 |
| CLD-005 | 해결: 토큰 출력 없음 |
| CLD-007 | 해결: 손상 로그의 usage가 `error` |
| CLD-008 | 부분: 대상 디렉터리 검사는 추가됐으나 `secrets_excluded`는 여전히 상수 `true` |
| CLD-009 | 해결: "Validated with Constraints", 비Windows 스텁 명시 |
| CLD-010 | 해결: exit 2에서 항상 JSON stdout |

## 4. Structured Findings

모든 항목 공통: `source: claude`, `SHA: e41ff493e5a3a83b723cf4381c7ad517bb22c65e`, `status: Open`.

**CLD-011**
- severity: Medium / category: lifecycle·process-independence / kind: reproduced
- requirement: SP-01 "Launch independent runtime… verify lifecycle" (`03-delivery.md`), `02-architecture.md` 독립 런타임
- location: `spikes/m0/SP-01/src/bin/runtime.rs:89-115` (`spawn_detached_child`)
- expected: 분리 실행 후 런처가 끝나면 호출자의 stdout 파이프가 닫힌다.
- observed: 런처는 exit 0으로 끝났지만 파이프 EOF가 5초 안에 오지 않았고, 데몬을 종료한 뒤에야 왔습니다. 파이프로 stdout을 읽는 호출자는 런타임이 살아 있는 동안 멈춥니다.
- evidence: `sp01-pipe-hang.log`. `run-sp01.ps1`은 파일 리다이렉션만 쓰며, `report.md`와 ADR-001에 이 제약이 없습니다.

**CLD-012**
- severity: Low / category: data-integrity·resync / kind: reproduced
- requirement: SP-05 이벤트 정리 후 스냅샷 재동기화, `02-architecture.md` 커서 의미
- location: `spikes/m0/SP-05/src/lib.rs:441-471` (`prune_events_through`), `:495`
- expected: 최신 seq보다 큰 값으로 정리해도 최신 커서는 델타를 받는다.
- observed: 최신 seq 10에서 1000까지 정리 후, 최신 커서(11)가 `SnapshotRequired`(pruned_through=1000, watermark=11)를 받습니다. seq가 1000에 닿을 때까지 스냅샷 모드를 벗어날 수 없습니다.
- evidence: `sp05-independent.log` CASE-A

**CLD-013**
- severity: Low / category: correctness·robustness / kind: reproduced
- requirement: SP-05 한국어 검색, 중복 영수증, 백업
- location: `spikes/m0/SP-05/src/lib.rs:756-763`, `:307-322`, `:633-635`; `docs/adr/ADR-004…md` 결정 1
- observed (4건):
  - 3자 미만 질의 `%`와 `_`가 LIKE 와일드카드로 처리돼 전체 문서가 반환됩니다.
  - `command_id` 중복 제거가 호스트 구분 없이 전역이고 페이로드를 비교하지 않습니다(다른 호스트·다른 내용도 `deduplicated=true`).
  - 백업 경로에 이미 있는 파일을 확인 없이 삭제하고 덮어씁니다.
  - 같은 DB에 저장소 두 개를 열면 쓰기 400건 중 291~312건이 `database is locked (code 5)`로 실패합니다(무결성은 유지). ADR-004는 프로세스 간 단일 소유가 "SP-01 잠금으로 강제된다"고 쓰지만 SP-05 코드에는 그 연결이 없습니다.
- evidence: `sp05-independent.log` CASE-B~E

**CLD-014**
- severity: Low / category: evidence-provenance / kind: reproduced
- requirement: `03-delivery.md` "record exact version/OS/SHA, commands… raw evidence"
- location: `spikes/m0/SP-03/report.md:8`, `:42`; `spikes/m0/SP-03/classify-matrix.mjs:91-94`; `spikes/m0/SP-05/report.md:27`; 각 스파이크 `report.md`
- observed (5건):
  - SP-03 보고서가 가리키는 `wave0-env/raw/00-versions.log`가 없습니다(실제 파일은 `agy-cli-check.log`).
  - AGY 버전 `1.5.27`이 분류기에 문자열로 박혀 있는데 매트릭스는 `generated_from_logs: true`입니다.
  - SP-03 보고서는 명령 표기에 `...` 축약이 없다고 하지만 커밋된 원시 로그 COMMAND 37줄 중 16줄에 `...`가 있습니다.
  - SP-05 보고서의 `pruned_through_seq=30`은 테스트 단언 값인데, 증거로 든 `backup-manifest.json`은 `0`입니다.
  - 스파이크 보고서 4건에 소스 SHA가 없습니다.

**CLD-015**
- severity: Low / category: security·PII / kind: reproduced
- requirement: `03-delivery.md` "No real production credentials in logs", 위생 감사
- location: git 이력 — `7b28fdd`(2개 파일: `.orchestration/reports/wave1-abd7f23/claude/raw-stream.jsonl`, `codex/raw-events.jsonl`), `abd7f23`(7개 파일), `2c0982f`(2개 파일)
- observed: HEAD는 0건이지만 `spike/m0-wave1`의 조상 커밋에 실제 Windows 프로필 경로가 남아 있습니다. 원격은 설정돼 있지 않습니다.
- 비고: 제거하려면 이력 재작성이 필요하고, 이는 사용자 승인 대상입니다.

**CLD-016**
- severity: Low / category: performance-measurement / kind: risk (1회 관찰, 재현 안 됨)
- requirement: SP-02 시작 시간 측정, `02-architecture.md` cold 1.5s 가설
- location: `spikes/m0/SP-02/src-tauri/src/lib.rs:122`, `spikes/m0/SP-02/report.md` §3
- observed: 지표가 `run()` 진입부터 시작해 프로세스 생성·이미지 로드를 포함하지 않습니다. 첫 실행에서 벽시계 4072ms 대 지표 674ms 차이가 한 번 관찰됐습니다. "cold"는 OS 콜드 스타트가 아닙니다.

제약(결함 아님):
- AGY CLI가 1.5.28로 올라가 있어 1.5.27 기준 매트릭스는 재프로브가 필요합니다.
- `tauri.conf.json`의 `csp: null`은 스파이크 한정으로 보이며 M1에서 CSP 설정이 필요합니다.
- `scripts/env-msvc.ps1`이 MSVC·SDK 버전을 고정합니다.
- 분류기 출력의 `os` 필드가 실행 플랫폼을 따라가므로 `test-classifier.mjs`는 Windows x64 밖에서 커밋본과 달라집니다(코드 검토, 미재현).

## 5. User Reproduction Steps for Blocked Devices (macOS)

SP-02 (MacBook에서):
1. `git rev-parse HEAD`가 `e41ff493e5a3a83b723cf4381c7ad517bb22c65e`인지, `git status --short`가 비어 있는지 확인합니다.
2. `rustc --version`, `node --version`, `pnpm --version`, `sw_vers`를 기록합니다.
3. `pnpm --dir spikes/m0/SP-02 install --frozen-lockfile && pnpm --dir spikes/m0/SP-02 build`
4. `cargo build --release --locked --features custom-protocol --manifest-path spikes/m0/SP-02/src-tauri/Cargo.toml`
5. 빌드된 `sp02-tauri-shell`을 `--sp02-probe --out-dir /tmp/sp02-mac-raw --run-label cold`로 1회, 이어서 `warm-1`, `warm-2`, `warm-3`으로 실행합니다. 프로브가 클립보드를 덮어씁니다.
6. 프로브 플래그 없이 앱을 띄워 실제 키보드로 `Cmd+K`, `Cmd+1`~`Cmd+5`, `Cmd+,`, `Cmd+W`, `Cmd+R`, `Cmd+F`, `Cmd+P`를 눌러 "Last Key" 표시와 기본 동작(새로고침·찾기·인쇄·창 닫힘) 발생 여부를 적습니다.
7. `/tmp/sp02-mac-raw/startup-timings.csv`, `platform-capabilities.json`, 6번 결과 메모, 2번 버전 기록을 돌려주세요.

SP-01 (참고): macOS에서는 `cargo test --manifest-path spikes/m0/SP-01/Cargo.toml`만 돌려 결과를 보내 주세요. 비Windows 구현은 스텁이라 실패가 예상되며, 그 자체가 기록 대상입니다.

## 6. Independent Gate Verdict

**`PASS_WITH_CONSTRAINTS`**

- Critical·High 0건입니다. 어떤 지적도 스파이크의 수용 주장을 뒤집거나 비밀을 노출하지 않습니다.
- Medium 1건(CLD-011)은 수정 또는 명시적 예외 승인이 필요합니다.
- Low 5건(CLD-012~016)은 백로그 가능하며, CLD-015는 push 전에 처리해야 합니다.
- 통과가 아닌 항목: SP-02 macOS `Blocked`, `run-sp01.ps1` 자체 `Not Run`, 지정 그대로의 codex 프로브 `Failed`(환경 조건, 조정 후 통과), 네이티브 단축키 억제 미검증, SP-01 비Windows 미구현.