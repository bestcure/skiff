# M0 Wave 2 Round 2 독립 검증 보고 (Claude Code)

**판정: `FAIL_BLOCKING_FOUND`** — Round 1 차단 항목 16건 중 14건은 해소됐지만, SP-08 경로 가둠의 쓰기 쪽 탈출 2건(`CLD-W2-001`, `CDX-W2-005`)이 그대로 재현됩니다. 지정된 명령은 모두 통과했습니다.

## 1. Verification Header

| 항목 | 값 |
|---|---|
| 검증 SHA | `4d44a803fd550e3b60b648476b7d94797b49184f` (일치) |
| 워크트리 | 시작·종료 모두 `git status --short --ignored` 0줄 |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 |
| 도구 | rustc/cargo 1.100.1, Node v24.13.0, pnpm 10.33.0, git 2.52.0.windows.1, `@playwright/test` 1.66.0, Edge 158.0.4370.61 |
| 스크래치 | `<TEMP_DIR>` 사용 후 삭제 확인 |

- SP-04·SP-08 테스트가 워크트리에 남긴 빈 `tmp/` 디렉터리 2개(`spikes/m0/SP-04/pty-host/tmp`, `spikes/m0/SP-08/tmp`)는 제가 지웠습니다.
- 스크래치 크레이트의 빌드 산출물은 미리 지정된 cargo target 디렉터리에 남아 있습니다.
- 추적 파일은 건드리지 않았고, Codex Round 2 보고서는 읽지 않았습니다.
- SP-04의 `--probe-clis`와 xterm 하네스는 재실행하지 않고 코드·증거만 검토했습니다.

## 2. Round 1 Blocking Disposition Table

| ID | Spike | Status | Verified Evidence |
|---|---|---|---|
| `CDX-W2-001` 취소가 종료를 확인하지 않고 성공 보고 | SP-04 | RESOLVED | `kill_pane`이 오류를 전파하고 Job을 닫음(`pty-host/src/lib.rs:420`). 제 실행: kill 후 부모·손자 모두 종료, 두 번째 kill은 `Err(pane_already_exited)` |
| `CDX-W2-002` 재생 시 UTF-8 분할 손상 | SP-04 | RESOLVED | 스냅샷에 `raw_bytes`가 추가됨. 한글 13.6만 바이트를 85회 증분 스냅샷으로 받아 이어 붙인 바이트가 0부터 받은 것과 동일, U+FFFD 0건 |
| `CLD-W2-004` "대화형 CLI 검증·깨끗한 종료" 근거 없음 | SP-04 | RESOLVED | 자연 종료 후 `exited`가 40ms에 전환, 이후 `write_input`은 `Err(pane_exited)`. 프로브 JSON·report·ADR-005가 "시작 ANSI와 resize IPC만"으로 축소됨 |
| `CDX-W2-003` ACL 증거를 L2로 승격 | SP-08 | RESOLVED | 프로브가 `L1PrimitiveOnly / primitive_only`, `L3PrimitiveOnly`로 분류. `real_agent_l2_l3_overall: Not Verified`. 재실행 JSON이 커밋본과 동일 |
| `CDX-W2-004` 승인 레지스트리에 발급 기록 없음 | SP-08 | RESOLVED | 발급된 적 없는 ID, 다른 actor, 재사용, 레지스트리 재생성 후 재사용 모두 거부 |
| `CDX-W2-005` 경로 검증이 경쟁 안전한 경계가 아님 | SP-08 | **STILL_OPEN** | 상대 경로 고정과 읽기 쪽 핸들 검사는 해소. 검사 후 디렉터리를 junction으로 바꾸면 쓰기가 밖으로 나감(아래 4절) |
| `CLD-W2-001` 경로 가둠 함수가 실제로 뚫림 | SP-08 | **STILL_OPEN** | 시크릿 이름 4종과 읽기 쪽 하드링크는 해소. 하드링크 덮어쓰기·dangling 심볼릭 링크·교체 후 쓰기는 Round 1과 동일하게 재현(아래 4절) |
| `CLD-W2-002` 같은 사용자 ACL을 L2로 표기, 실제 CLI 미실행 | SP-08 | RESOLVED | 위 `CDX-W2-003`과 같음. 무인 `Custom`·`Autonomous`가 L0/L1에서 모두 거부됨 |
| `CDX-W2-008` Dockview/네이티브 뷰 성공 플래그 과장 | SP-09 | RESOLVED | 패널별 카운터, 구조 비교, 보이는 fallback 창의 close 결과 전파(`src/App.tsx:5,77`, `src-tauri/src/lib.rs:141`). 프로브 3회 재실행이 커밋본과 동일 |
| `CLD-W2-006` 비활성 탭 증거가 비활성 패널을 분리 못함 | SP-09 | RESOLVED | `hidden-git` 단독 카운터가 비활성 상태에서 6→10 (3회 모두). report·ADR-007이 IPC 범위로 축소, macOS는 `Blocked` 유지 |
| `CDX-W2-006` Git 히스토리 비교가 동등하지 않음 | SP-10 | RESOLVED | 정렬을 맞춘 쌍으로 비교. 제 독립 픽스처에서도 일치 쌍은 500개·전체 모두 순서까지 동일 |
| `CDX-W2-007` `force=false`인데 `--force` 전달 | SP-10 | RESOLVED | `--force`는 `force=true`일 때만 추가(`src/lib.rs:44`). 깨끗한 워크트리는 force 없이 삭제, dirty는 거부 |
| `CLD-W2-003` 핵심 비교가 서로 다른 쿼리 | SP-10 | RESOLVED | 12.7배 문구가 사라지고 report·ADR-008 수치가 일치 쌍 기준. 비율이 제 재실행과 같은 경향 |
| `CDX-W2-009` 성공 JSON이 "No tests found" | SP-11 | RESOLVED | 커밋본과 재실행 모두 `expected: 3, unexpected: 0`. 정직 실패 실행 뒤에도 본 보고서 해시 불변 |
| `CDX-W2-010` 번들 제외를 번들 없이 단언 | SP-11 | RESOLVED | 실제 직렬화 번들을 검사. 제 스캔에서 토큰(평문·base64·hex) 0건, 원본 PNG 없음 |
| `CLD-W2-005` `secretValueExcludedFromBundle` 하드코딩 | SP-11 | RESOLVED | 변이 4종(토큰 유출, 1픽셀 미마스킹, 마지막 행 미마스킹, 원본 포함)을 넣으면 모두 실패함 |

표 밖 ID 상태:

| ID | 상태 |
|---|---|
| `CLD-W2-007` Job 할당 전 손자 탈출 | SP-08은 `CREATE_SUSPENDED`로 해소, WMI 탈출은 report §4-3에 한계로 명시. SP-04는 여전히 생성 후 할당 |
| `CLD-W2-008` 승인 위조·재사용 | 해소(위 `CDX-W2-004`) |
| `CLD-W2-009` 프로브의 고정 문자열 | 판정은 함수 호출로 계산됨. `verified_os_level`만 여전히 리터럴 |
| `CLD-W2-014` 없는 macOS 문서 인용 | 해소. `docs/verification/macos-platform-repro.md` 존재 |
| `CLD-W2-019` 영역 캡처·주석 분리·연결 | 스파이크 수준으로 추가됨 |
| `CDX-W2-011` 통합·내구 범위 | 각 report 한계 절에 M1/M4/M6로 기록됨 |

## 3. Round 2 Independent Execution Matrix

| Spike | 명령 | 관측 |
|---|---|---|
| SP-04 | `cargo test --manifest-path .\spikes\m0\SP-04\pty-host\Cargo.toml` | exit 0, 5/5 통과, 1.96s |
| SP-08 | `cargo test --manifest-path .\spikes\m0\SP-08\Cargo.toml` | exit 0, 3/3 통과, 1.21s |
| SP-08 | `cargo run --release … -- --probe-os-isolation <스크래치>\sp08-probe.json` | exit 0, 커밋본과 diff 없음. Docker `ROOTFS_BLOCKED \| NET_BLOCKED` |
| SP-09 | `cargo check --manifest-path .\spikes\m0\SP-09\src-tauri\Cargo.toml` | exit 0, 119.7s, 추적 트리 변경 없음 |
| SP-09 | 스크래치 복사본에서 `pnpm build` → 릴리스 빌드 → `--sp09-probe` 3회 | 3회 모두 exit 0 (2.2~3.2s), 값이 커밋본과 동일 |
| SP-10 | `cargo run --release … -- --run-sp10 <스크래치>\sp10-raw <스크래치>\sp10-tmp` | exit 0, 131s, parity 4개 모두 `true` |
| SP-11 | `pnpm install --frozen-lockfile` → `pnpm test` | 3 passed (6.0s), `expected: 3, unexpected: 0` |
| SP-11 | `npx playwright test -c honest-failure-test/playwright.honest.mjs` | exit 1, `expected: 0, unexpected: 1`, `status: failed` |

- **SP-04 테스트 이름**: `incremental_utf8_stream_decoder_preserves_split_korean_bytes`, `conpty_kill_pane_terminates_grandchild_and_natural_exit_updates_state`, `conpty_dynamic_resize_detach_reattach_and_remote_lease_revoke`, `ring_buffer_scrollback_bounds_memory_and_reports_truncation`, `multi_pane_concurrent_conpty_korean_utf8_and_ansi_sgr`. 지시문의 `revoke_control_lease`, `truncated`, `raw_bytes`는 테스트 이름이 아니라 세 번째·네 번째 테스트가 검사하는 대상입니다.
- **SP-09 `cargo check`**: 지시대로 `--features custom-protocol` 없이 돌렸습니다. Round 1의 exit 101은 그 플래그를 붙인 경우였으므로 `CLD-W2-013`의 해소 근거는 아닙니다.

SP-10 수치(ms). "cold"는 프로세스 안 첫 반복이라는 뜻입니다.

| 측정 | 커밋 증거 | 재실행 |
|---|---|---|
| 첫 500, `Sort::NONE` vs `rev-list`: git2 / CLI (warm p50) | 7.53 / 61.09 (8.1배) | 6.88 / 56.51 (8.2배) |
| 첫 500, `TOPOLOGICAL\|TIME` vs `--date-order`: git2 / CLI | 885.85 / 510.49 | 703.95 / 373.61 |
| 위와 같음, commit-graph 사용 CLI | 77.31 (git2 대비 11.5배) | 51.43 (13.7배) |
| skewed 첫 500: git2 / CLI | 40.50 / 88.04 | 31.24 / 63.56 |
| 전체 100k: git2 / CLI / CLI+cg | 967.52 / 518.75 / 130.59 | 696.22 / 397.31 / 91.76 |
| 50개 저장소 상태 스캔: git2 / CLI | 236.97 / 3238.77 (13.7배) | 169.20 / 2561.90 (15.1배) |
| fetch 50개 (최대 2) | 4944, peak 2 | 4226, peak 2, 50 성공 0 실패 |

- **parity 단언**: 선형 2개는 `assert_eq!`, skewed는 집합 동등만 assert하고 순서 동등은 기록값입니다.
- **독립 parity 확인**: 브랜치 2개에 과거·미래 타임스탬프를 섞은 3,251커밋(머지 500) 픽스처를 따로 만들었습니다. `NONE`=기본, `TOPOLOGICAL|TIME`=`--date-order`, `TOPOLOGICAL`=`--topo-order`가 500개·전체 모두 순서까지 같았습니다. 대조군(`TOPOLOGICAL|TIME` vs 기본)은 10번째에서 갈렸습니다.
- **워크트리**: 깨끗하면 force 없이 `Deleted`, 미추적·수정 파일이 있으면 `RefusedDirty`, 무시 파일만 있으면 `Deleted`.
- **fetch 실패**: 없는 `file://` 원격과 없는 원격 이름 모두 exit 128로 약 100ms에 `Err`. 인증 실패는 실행하지 않았습니다.

SP-11 관측:

| 항목 | 값 |
|---|---|
| DPR=2 clip | CSS `220x90` → `440x180`, 커밋 SHA와 동일. 제 확인에서 같은 영역의 full-page 픽셀과 차이 0 |
| 마스킹 | `20,350 / 20,350`, `nonMaskedPixels: 0`. 이미지 전체에 시크릿 필드 배경색·글자색 픽셀 0 |
| 번들 | 76,224바이트, 커밋본과 해시 동일. 큰 문자열 필드는 `redactedPngBase64` 하나, 그 SHA가 `redactedArtifactSha256`과 일치 |
| 나머지 raw | `coord-redaction-proof.json`, `region-capture-proof.json`, `responsive-metrics.json` 모두 커밋본과 동일 |

## 4. New / Remaining Findings

**`CLD-W2-001` / `CDX-W2-005` [BLOCKING] SP-08 경로 가둠의 쓰기 경로가 Round 1과 똑같이 뚫림** — `spikes/m0/SP-08/src/lib.rs:126` (`resolve_confined_worktree_path`, 경로 문자열을 돌려주는 검증 함수)

스파이크 라이브러리를 그대로 호출한 관측입니다.
```
[P6] resolve -> Ok(..innocent.txt) ; read via returned path = Some("KEY")
[P6] open_confined_readonly_file -> Err(hardlink_escape_blocked)
[P7] resolve -> Ok(..notes.txt) ; outside file now = Some("OVERWRITTEN_VIA_HARDLINK")
[P8] dangling symlink resolve -> Ok(..newfile.txt) ; write=Some(true) ; outside target exists=true
[P10] resolve=Ok(..new.txt) swapped=true write=Some(true) outside\new.txt exists=true
```
- 읽기는 새 함수 `open_confined_readonly_file`(`lib.rs:167`)이 막습니다. 쓰기용 대응 함수는 없습니다.
- report Verdict는 "L1 path containment verified"라고 적었고, §4-2는 남은 위험을 외부 CLI에만 돌립니다. 호스트 쓰기가 범위 밖이라는 문장은 report와 ADR-006 어디에도 없습니다.
- 함수 주석은 "밖을 가리키는 심볼릭 링크를 막는다"고 하지만 P8이 반례입니다.
- 닫는 방법은 둘 중 하나입니다: 쓰기용 핸들 기반 열기를 추가하거나, report·ADR-006·함수 주석에 "이 함수는 정적 검증이며 쓰기 경로는 가두지 못한다"를 명시.

| ID | 구분 | 내용 | 위치 |
|---|---|---|---|
| `CLD-W2-021` | [NON-BLOCKING] | 부모가 스스로 끝난 뒤 남은 손자는 `kill_pane`(오류 반환)과 `remove_pane` 어느 쪽으로도 죽지 않음. CLI 프로브는 `pane_already_exited`를 `process_tree_kill_ok: true`로 기록 | `SP-04/pty-host/src/lib.rs:424`, `src/main.rs:63` |
| `CLD-W2-022` | [NON-BLOCKING] | SP-04는 Job을 생성 후에 할당하고 실패를 `.ok()`로 버림. 문자열 `host-admin`을 넘기면 누구나 lease 회수 가능(실행 확인). `text_tail`은 스냅샷 경계에서 미완성 바이트를 U+FFFD로 바꿈(코드 검토만, 이번 실행에서는 1,190개 청크 중 분할 0건) | `lib.rs:201,326,373` |
| `CLD-W2-023` | [NON-BLOCKING] | 시크릿 거부 목록에 `.npmrc`, `credentials`, `id_ecdsa`, `.p12`, `.git-credentials` 없음. 워크트리 안 하드링크 쌍(pnpm 방식)도 읽기 거부. 승인 ID가 레지스트리 재생성 후 `apr-000001`부터 다시 시작, 만료 시각은 호출자가 넘기는 값. L2 enum을 넘기면 무인 실행 허용 | `SP-08/src/lib.rs:71,208,268,307`, `src/main.rs:186` |
| `CLD-W2-024` | [NON-BLOCKING] | 스파이크의 skewed 픽스처를 복제해 보니 첫 500개에서 CLI 기본 순서와 `--date-order`가 같아, Round 1의 불일치 쌍을 가려내지 못함. 무시 파일만 있는 워크트리 삭제(`CLD-W2-011`)는 그대로. 소스에 로컬 경로 하드코딩. ADR-008 Context의 "auth failure"는 없는 원격만 검증 | `SP-10/src/main.rs:115,363,475` |
| `CLD-W2-025` | [NON-BLOCKING] | `childWebviewMoveOk`는 IPC 결과 전에 센 횟수이고 오류는 `catch`로 버림(실제 성공은 Rust 로그가 확인). "continuous"는 이동 1회 기준. 자식 WebView IPC 격리 주장(ADR-007 결정 2)은 여전히 프로브 없음 | `SP-09/src/App.tsx:119-126,215` |
| `CLD-W2-026` | [NON-BLOCKING] | 커밋된 Playwright JSON에 로컬 워크트리 절대 경로가 들어 있음(사용자 프로필 경로는 0건). clip 테스트는 크기만 단언 | `SP-11/raw/playwright-report.json`, `raw/honest-failure-report.json`, `tests/visual-review.spec.mjs:70` |

위생: OS 사용자명 0건, 이메일은 합성 주소 1개뿐, `raw/`에 합성 토큰 0건, ADR-005~009 모두 `Proposed`, 루트에 `apps/`·`crates/`·`packages/` 없음, 추적된 `node_modules`/`target`/`dist` 0건.

## 5. Independent Gate Verdict

**`FAIL_BLOCKING_FOUND`**

| Spike / ADR | 결과 | 남은 조치 |
|---|---|---|
| SP-04 / ADR-005 | 통과(제약 있음) | 없음 (`CLD-W2-021`, `022`는 M1 추적) |
| SP-08 / ADR-006 | **차단** | `CLD-W2-001` / `CDX-W2-005`: 쓰기용 핸들 기반 열기 추가, 또는 report·ADR-006·함수 주석에 쓰기 경로 제외 명시 |
| SP-09 / ADR-007 | 통과(제약 있음), macOS `Blocked` | 없음 |
| SP-10 / ADR-008 | 통과(제약 있음) | 없음 (`CLD-W2-024` 픽스처 보강 권장) |
| SP-11 / ADR-009 | 통과(제약 있음) | 없음 |