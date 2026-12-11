## 1. Verification Header

| 항목 | 결과 |
|---|---|
| `git rev-parse HEAD` | `ea1c7b1f814615f7aee38b1622bfd01ebf68693d` (요구값과 일치) |
| 워크트리 | `<WORKTREE_ROOT>` |
| 시작 시 `git status --short` | 0줄 (clean) |
| `git diff main -- SKIFF_FINAL_DESIGN` | 0줄 (변경 없음) |
| 범위 | SP-01, SP-02, Wave 0 스크립트는 실행하지 않음 |

추적 파일은 수정하지 않았습니다. 변이본·보조 스크립트·벤치마크 출력은 모두 `$env:TEMP` 아래에만 만들었습니다.

## 2. Track A Verification Matrix

| 대상 | 판정 | 근거 |
|---|---|---|
| **`CDX-021`** (동시 백업 실패가 다른 백업의 blob을 지우는 문제) | **Passed with Constraints** | 게시와 실패 정리가 `BackupStoreLock` 안에서 직렬화됩니다(`spikes/m0/SP-05/src/lib.rs:1290-1295`). 잠금을 무력화한 변이본에서 결정적 테스트가 실패했습니다. 다만 "기존 백업 0 보호" 단언은 결함을 잡지 못합니다(CLD-024). |
| ├ 결정적 동시 게시 실패 테스트 | 있음 | `Notify` 훅 2개로 순서를 고정합니다. 타이밍에 기대는 곳은 "Backup 2가 150ms 안에 끝나지 않음" 한 군데입니다(`tests/persistence_tests.rs:1013-1016`). |
| ├ 동시 백업 2 보호 | 확인 | DB SHA-256, blob SHA-256, `verify_backup_readonly`를 모두 단언합니다(`:1025-1030`). |
| ├ 기존 백업 0 보호 | 코드는 정상, 테스트는 판별 불가 | 재사용 blob은 삭제 대상에 등록되지 않습니다(`lib.rs:1301-1313`). 제가 TEMP 복사본에 추가한 테스트로 실제 코드가 blob A를 보존함을 확인했습니다. |
| └ 프로세스 간 잠금·별칭·크래시 복구 | 확인 (Windows 한정) | 실제 `mklink /J` 정션으로 자식 프로세스가 잠금을 잡고, 부모가 직접 경로와 `..` 경로에서 `is_err()`를 확인합니다. 자식 `abort()` 뒤 직접 경로로 즉시 재획득하고 백업도 성공합니다(`:1087-1139`). 차단 단언은 `cfg(windows)`뿐이고 비Windows는 프로세스 내 스텁입니다. |
| **`CDX-024`** (크래시 테스트가 의도한 지점에 도달하지 않아도 통과하던 문제) | **Passed** | 스테이징 완료 뒤·게시 전에 체크포인트를 `sync_all`하고 `abort()`합니다(`lib.rs:1277-1288`). 조기 반환이면 `exit(42)`입니다(`src/main.rs:57-58`). 테스트는 체크포인트 내용, 종료 코드 ≠ 42, 음성 경로의 42와 체크포인트 부재를 단언합니다(`:845-890`). 변이본 2개 모두 테스트가 실패했습니다. |
| **`CDX-006`** (분류기가 실패·미완 증거를 `supported`로 올리던 문제) | **Passed with Constraints** | 지적된 세 반례(Codex MCP 오류 문자열, Cancel exit 0, AGY `result` 뒤 ACTIVE 단계)는 모두 `error`/`incomplete`로 분류됩니다. 합성 입력으로 추가 반례를 넣어 보니 잔여 격차가 있습니다(CLD-025). |
| **`CDX-014`** (정확한 실행 명령 기록이 불완전한 문제) | **Passed with Constraints** | 한계가 `provenance-manifest.json`과 `SP-03/report.md` §4-4에 명시됐습니다. `...` 헤더 14개는 모두 목록(19개)에 들어 있습니다. 잔여 사항은 CLD-027입니다. |
| **`CLD-021`** (Claude 원시 로그에 개인 환경 목록이 남은 문제) | **Passed with Constraints** | HEAD의 `raw/`에는 금지 키도, 정리 전 로그의 식별력 있는 값도 0건입니다. 커밋된 로그 16개는 `sanitizeShareableLogContent(4a2e999 원본)`과 바이트 단위로 같습니다. 잔여 사항은 CLD-026입니다. |
| **SP-05 Suite + Release Benchmark** | **Passed** | `cargo test` 12 passed, 0 failed, 0 ignored, 0 filtered이고 지정된 세 테스트가 모두 `ok`입니다. 릴리스 벤치마크는 exit 0에 `SP-05 BENCHMARKS AND BACKUP/PRUNING VERIFIED`를 출력했습니다. |
| **SP-03 Classifier + Hygiene** | **Passed with Constraints** | `test-classifier.mjs`가 exit 0으로 통과했습니다. 매트릭스 1:1 일치(74행), LF/CRLF 일치(92-93행), CDX-006 음성 3종(200-267행), CLD-021 검사(286-325행)가 소스에 있습니다. |
| **Provenance Manifest Verify** | **Passed with Constraints** | `PROVENANCE VERIFIED OK (50 sources, 54 raw files, tree=b0d3abad…f14c98)`. 해시만 계산하며 다른 스파이크를 재실행하지 않습니다. 라벨 4개가 실제 변경과 어긋납니다(CLD-027). |

**변이 검증** (TEMP 복사본, 매번 산출물 정리 후 실행)

| 변이 | 내용 | 결과 |
|---|---|---|
| 대조군 | 무수정 복사본 | 12 passed |
| 잠금 무력화 | 잠금 디렉터리를 시도별 스테이징 폴더로 변경 | 결정적 테스트 실패 (`Backup 2 bypassed BackupStoreLock`) |
| 조기 반환 시 `abort()` | 이전 동작 복원 | 실패 (`prior error must exit 42`) |
| 체크포인트 기록 제거 | `write_all` 삭제 | 실패 (체크포인트 내용 단언) |
| 재사용 blob도 삭제 대상에 등록 | 순차형 `CDX-021` 결함 재현 | **12 passed — 테스트가 잡지 못함** |

**벤치마크 대조** (`$env:TEMP\sp05-trackA-claude` 대 커밋된 `raw/`)
- `backup-manifest.json`: 키 구조와 불변 필드가 같습니다(`watermark=10`, `pruned=0`, `copied=1`, `verified=1`, 고정 blob 해시). `db_sha256`만 다르며 UUID·타임스탬프 때문에 정상입니다.
- `fts5-korean-benchmark.json`: 5,000문서, 15쿼리 × 10회입니다. 쿼리별 적중 수가 커밋본과 같고 trigram은 전부 LIKE와 일치합니다. 짧은 쿼리 3종도 같습니다(`에러=625`, `AI=0`, `DB=35`).
- 지연 시간은 같은 자릿수입니다(trigram p50 0.48ms, p95 5.34ms).

## 3. Cross-Check & Hygiene Audit

대상은 `spikes/`와 `docs/`의 추적 파일 113개(텍스트 106개, 바이너리 7개 제외)입니다.

| 검사 | 건수 | 비고 |
|---|---|---|
| OS 사용자 이름 리터럴 | **0** | |
| 가려지지 않은 `X:\Users\…`, `/Users/…`, `/home/…` | **0** | |
| 비밀 토큰(`sk-`, `Bearer`, JWT, `gh*_`, `AKIA`, `xox*`, 개인 키) | **0** | |
| 이메일 형태 | 2 (누출 0) | 픽스처 주소 1건, 아이콘 파일명 오탐 1건 |
| `raw/`의 JSON 키 `mcp_servers`·`skills`·`plugins`·`slash_commands`·`agents`·`memory_paths` | **0** | |
| `raw/`의 `powershell_path`·`messaging_socket_path` | **0** | |
| `raw/`의 `server_name="github"\|"figma"` 및 기타 비픽스처 서버명 | **0** | |
| 정리 전 로그의 실제 값(7자 이상)이 `raw/`·`docs/`에 남은 경우 | **0** | 짧은 값 적중은 모두 일반 단어 |
| 같은 값이 `test-classifier.mjs`에 남은 경우 | 2종 4회 | CLD-026 |
| 금지 키 이름이 소스·보고서에 나오는 경우 | 있음 (누출 아님) | 정리기 코드, 테스트 픽스처, 보고서 설명, Codex 픽스처 플래그 `-c mcp_servers.sp03…` |

- 정리 전 로컬 백업 `tmp/local-raw-backup/`은 추적 파일 0개이고 `.gitignore:23`으로 무시됩니다.
- 검사 단계마다, 그리고 마지막에 확인한 `git status --short`는 모두 0줄입니다. HEAD와 설계 폴더 diff도 그대로입니다.

## 4. Structured Findings

차단급 발견은 없습니다. 신규 4건 모두 비차단입니다.

**CLD-024 — `CDX-021` 테스트가 "기존 백업 보호"를 판별하지 못함** (Medium, test-quality)
- 위치: `spikes/m0/SP-05/tests/persistence_tests.rs:1026-1030`
- 실패한 Backup 1이 blob A를 지워도 뒤따르는 Backup 2가 A를 다시 복사합니다. 단언은 `verified_blob_count == 2`뿐이라 통과합니다.
- 실제 코드는 정상입니다. 후속 백업 없이 게시 실패만 일으키는 테스트를 TEMP 복사본에 추가하면 대조군은 통과하고 변이본은 `PREEXISTING_BLOB_A_DELETED`로 실패합니다.

**CLD-025 — 분류기 잔여 반례** (Low, capability-integrity, 모두 합성 입력이며 커밋된 매트릭스에는 영향 없음)
- 위치: `spikes/m0/SP-03/classify-matrix.mjs:95-118`, `:76-93`, `:51-59`, `run-probes.mjs:279`
- 원래 지적과 직접 이어지는 것: 분류기는 `kill_failed=true`를 찾지만 어떤 실행기도 이 값을 남기지 않습니다. `taskkill` 성공 여부가 여전히 kill 시각과 따로 기록되지 않습니다.
- 그 결과 Codex·AGY가 스스로 오류 종료(exit 1, `turn.failed`/`error` 이벤트)했어도 `killedAtMs`만 있으면 `supported`가 됩니다. Claude는 `result` 검사로 막힙니다.
- 추측성 반례: `killedAtMs > ELAPSED_MS`, MCP `status: completed`에 `result.isError: true`, `step_index` 없는 ACTIVE 단계.

**CLD-026 — `CLD-021` 잔여 위생** (Low, privacy-hygiene)
- 위치: `spikes/m0/SP-03/test-classifier.mjs:290-307`, `lib-probes.mjs:58-101`
- 테스트 픽스처에 실제 환경의 커넥터 이름 1종(1회)과 스킬 이름 1종(3회)이 들어 있습니다.
- 정리기는 `init` 이벤트만 허용 목록 방식이고 나머지는 그대로 통과시킵니다. 잘린 `init` 줄, 접두어가 붙은 줄, `init`이 아닌 이벤트의 서버 목록, 따옴표 형식이 다른 `server_name`, JSON `server` 필드가 통과합니다(합성 입력 6종).
- `4a2e999` 이전 커밋에는 정리 전 로그 3개가 남아 있습니다. 원격 push 전 이력 정리가 필요하며, 기존 이월 항목 `CLD-015`(이력 정리)와 같은 작업입니다.

**CLD-027 — `CDX-014` 잔여 provenance 정밀도** (Low, provenance)
- 위치: `spikes/m0/SP-03/run-probes.mjs:103-106`, `spikes/m0/generate-provenance.mjs:37-74, 155-160`
- `formatCmd`가 빈 문자열 인자를 빈칸으로 출력합니다. 새로 실행해도 `--tools ""`가 `--tools `로 찍힙니다. 이 실행기 수정은 실행된 적이 없고, 커밋된 `claude/09-live-input.log`에는 `stdin_payload_sha256`이 없습니다.
- `pty` 로그 3개의 헤더는 설명문(`(no -p, piped stdio)` 형태)인데 한계 목록에 없습니다. 세 항목 모두 상태가 `unknown`이라 `supported` 근거는 아닙니다.
- 라벨 불일치 4건: `capability-matrix.json`은 `fresh_trackA_remediation`인데 이번 커밋에서 바뀌지 않았습니다. `codex/01-auth`, `09-live-input`, `12-pty`는 `…sanitized_trackA`인데 바이트가 그대로입니다.
- `--verify`는 라벨을 같은 규칙으로 다시 계산하므로 라벨 오류를 잡지 못합니다. `historical_evidence_limitations`와 `environment` 블록도 비교하지 않습니다.
- 이번 커밋에서 `SP-05/raw/test-output.log`, `crash-recovery.log`, `SP-03/raw/classifier-tests.log`의 `COMMAND:`/`EXIT_CODE:` 줄이 빠졌습니다. 명령은 각 `report.md` §2에만 있습니다.

**처리 선택지** (패치 루프 요청이 아니라 게이트 결정용입니다)

| 발견 | A안 | B안 | 권장 |
|---|---|---|---|
| CLD-024 | 제약으로 수용하고 M1 백업 구현 때 "후속 백업 없는 게시 실패" 테스트와 `copied_blob_count` 단언을 넣음 | 지금 테스트 1개 추가 | **A** (코드는 정상) |
| CLD-025 | 실행기가 `taskkill` 종료 코드를 `kill_exit=`로 남기고 분류기가 그것을 요구하도록 SP-04/SP-08 재프로브 때 반영 | cancel을 `unknown`으로 내림 | **A** |
| CLD-026 | 원격 push 전 한 번에 처리: 픽스처를 합성 이름으로 교체, 이력 정리를 `CLD-015`와 묶음 | 정리기를 전면 허용 목록으로 재작성 | **A** (B는 M1 어댑터 로그 설계로 넘김) |
| CLD-027 | 보고서 문구를 "빈 인자는 빈칸으로 표기"로 좁히고 라벨 4건은 다음 provenance 재생성 때 정정 | `formatCmd`와 라벨 규칙 즉시 수정 | **A** |

## 5. Independent Targeted Gate Verdict

**`PASS_WITH_CONSTRAINTS`**

- Track A 다섯 항목이 원래 지적한 결함은 모두 닫혔습니다. `CDX-021`의 잠금 직렬화와 `CDX-024`의 체크포인트는 변이 검증으로 테스트의 판별력까지 확인했습니다.
- 제약은 CLD-024~027 네 건과 기존 제약인 비Windows 잠금 스텁(macOS 미검증)입니다. `CLD-021`은 HEAD 기준으로 닫혔지만 이력 정리 전에는 원격 push를 하면 안 됩니다.

범위 밖 메모: `$env:TEMP`에 `sp05-trackA-claude`, `sp05-mut-claude`, `trackA-claude-scripts` 폴더가 남아 있습니다. 공유 cargo 타깃 폴더에서 `sp05-sqlite-persistence` 산출물은 지웠으므로 다음 빌드는 이 크레이트를 다시 컴파일합니다.