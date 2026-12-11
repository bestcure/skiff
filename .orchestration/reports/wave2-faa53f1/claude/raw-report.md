# M0 Wave 2 Round 3(최종) 독립 검증 결과

## 1. Verification Header

| 항목 | 결과 |
|---|---|
| 검증 SHA | `faa53f10b0cab8456c61a618a8ec89f9b5b141aa` (일치) |
| 워크트리 상태 | 시작·종료 모두 `git status --short --ignored` 출력 없음, 추적 파일 diff 0 |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 (0줄) |
| diff 범위 | `4d44a80..faa53f1`, 16개 파일 (+595 / −183) |
| 변경 범위 | `SP-04`, `SP-08`, `SP-10`과 `ADR-005/006/008`만 변경. `SP-09`, `SP-11`, Wave 1은 변경 없고 재실행하지 않음 |
| 빌드 산출물 | `CARGO_TARGET_DIR`을 스크래치 폴더로 지정해 워크트리에 `target/`이 생기지 않음. `Cargo.lock` 변경 없음 |

## 2. Disposition Table

| ID | Spike | Status | Verified Evidence |
|---|---|---|---|
| `CLD-W2-001` | SP-08 | RESOLVED | 쓰기 경로 `open_confined_write_file`(`spikes/m0/SP-08/src/lib.rs:247`)을 저장소 밖 스크래치 바이너리로 공격: P7/P8/P10/정상 쓰기 핵심 검사 실패 0건. 바깥 파일의 내용·길이·mtime 불변 |
| `CDX-W2-005` | SP-08 | RESOLVED | `resolve_confined_worktree_path` 문서 주석(`lib.rs:128-134`), `SP-08/report.md:34`, `ADR-006:12`가 모두 정적 경로 해석은 비격리 사전 점검일 뿐이며 `open_confined_readonly_file` / `open_confined_write_file` 사용이 필수라고 명시. 실제 에이전트 `L2`/`L3`는 `Not Verified` 유지(`report.md:6,8`, `ADR-006:14`) |
| `CDX-W2-011` | SP-04 | RESOLVED | `job_fail_closed_exited_parent_grandchild_cleanup_and_natural_exit` 통과. 부모가 먼저 종료한 뒤 `kill_pane`이 Job 핸들을 닫아 손자 프로세스를 종료(`pty-host/src/lib.rs:497-522`), 잘못된 PID(`u32::MAX`)는 Job 할당 실패 |
| `CDX-W2-012` | SP-04 | RESOLVED | `consecutive_snapshots_preserve_split_hangul_and_oversized_chunk_truncates` 통과. `ED 95` / `9C`로 쪼갠 "한"이 연속 스냅샷 두 번에 걸쳐 `\u{FFFD}` 없이 복원(수신 시점 1회 디코딩, `lib.rs:170`) |
| `CDX-W2-014` | SP-04 | RESOLVED | 같은 테스트에서 4096바이트 단일 청크를 2048 버퍼에 넣으면 `buffered_bytes=2048`, `dropped_bytes=2048`, `truncated=true` |
| `CDX-W2-013` | SP-10 | RESOLVED | 내 실행 결과 JSON의 `parity_assertions` 5개 모두 `true`. 치우친 시계 병합 그래프(4,201 커밋)에서 기본 순서와 `--date-order`가 갈리는 것과 git2 `TOPOLOGICAL\|TIME` 500-OID 순서 일치를 모두 확인 |
| `CDX-W2-015` | SP-10 | RESOLVED | JSON 키가 전부 `*_first_iter`이고 `measurement_note` 존재. `*_cold` 키 없음(내부 변수명에만 남음, 아래 CLD-W2-027) |
| `CLD-W2-024` | SP-10 | RESOLVED | `SP-10/src/main.rs`, `src/lib.rs`, `ADR-008`에 `vakha` 문자열 0건. 누락 원격 경로는 `tmp_dir` 인자에서 만듦(`main.rs:487-494`) |

## 3. Round 3 Execution Matrix

| Spike | 명령 | 관측값 |
|---|---|---|
| SP-04 | `cargo test --manifest-path .\spikes\m0\SP-04\pty-host\Cargo.toml` | `5 passed; 0 failed`, 2.04초, 1회 실행에 통과. 빈 `tmp/`가 남아 삭제함 |
| SP-08 | `cargo test --manifest-path .\spikes\m0\SP-08\Cargo.toml` | `3 passed; 0 failed`, 1.00초. 빈 `tmp/`가 남아 삭제함 |
| SP-08 | 스크래치 공격 바이너리 (`sp08-os-isolation` path 의존) | 핵심 검사 실패 0건, 종료 코드 0. 세부는 아래 표 |
| SP-10 | `cargo run --release ... -- --run-sp10 <sp10-raw> <sp10-tmp>` | `SP-10 NATIVE GIT BENCHMARKS VERIFIED`, 종료 코드 0, `sp10-tmp` 자동 삭제됨 |

**SP-08 스크래치 공격 세부** (이 PC에서 심볼릭 링크 생성이 가능해 P8은 실제 실행으로 검증)

| 벡터 | 시도 | 결과 |
|---|---|---|
| P7 하드링크 | 덮어쓰기(`create_new=false`) | `hardlink_escape_blocked`, 바깥 파일 불변 |
| P7 하드링크 | `create_new=true`, 읽기 | 둘 다 거부 |
| P8 끊어진 파일 심볼릭 링크 | 쓰기 두 모드 | `reparse_point_blocked`, 바깥 대상 생성 안 됨 |
| P8 살아 있는 심볼릭 링크, 디렉터리 심볼릭 링크 | 쓰기 | `path_escape_blocked`, 바깥 불변 |
| P8 끊어진 정션 | 하위 파일 / 정션 자체 쓰기 | 둘 다 거부, 대상 생성 안 됨 |
| P10 기존 정션 부모 | 새 파일 / 바깥 기존 파일 덮어쓰기 | `path_escape_blocked`, 바깥 불변 |
| P10 고정 원리 | 핸들 보유 중 부모 이름 변경 / 조상 이름 변경 / 부모 삭제 | 오류 32 / 오류 5 / 실패 (모두 차단) |
| P10 경합: 부모 교체 | 10초간 33,628회 시도, 교체 3,386회 | 성공 65, 거부 33,563. 바깥 생성·변경 0 |
| P10 경합: 조상 교체 | 10초간 25,927회 시도, 교체 3,183회 | 성공 927, 거부 25,000. 바깥 생성·변경 0 |
| 정상 쓰기 | 생성 → 짧은 내용으로 덮어쓰기 → 읽기 | `"OK"`로 정확히 잘림. `..`, 절대 경로, `.env` 쓰기는 거부 |

**SP-10 내 실행 수치(ms)**

| 측정 | git2 first_iter / warm p50 | CLI first_iter / warm p50 |
|---|---|---|
| 100k `Sort::NONE` 첫 500 | 41.22 / 7.611 | 55.587 / 60.21 |
| 100k 정렬 DAG 첫 500 (commit-graph 없음) | 691.819 / 896.821 | 386.551 / 385.776 |
| 100k 정렬 DAG 첫 500 (commit-graph 있음) | — | 49.737 / 52.736 |
| 100k 전체 카운트 | 773.259 / 776.826 | 354.927 / 363.336 (cg 있음: 91.374 / 91.415) |
| 치우친 병합 그래프 첫 500 | 45.307 / 27.316 | 63.288 / 65.481 |
| 50개 저장소 상태 스캔 (dirty 10) | 1428.606 / 159.759 | 2671.189 / 2651.0 |

- commit-graph 쓰기 517.497, 100k 픽스처 생성 1813.102.
- 50개 저장소 fetch: 성공 50, 실패 0, 최대 동시성 2, 총 4740.054.
- `parity_assertions`: `linear_100k_sort_none_500_oid_exact_eq`, `linear_100k_topo_time_vs_date_order_500_oid_exact_eq`, `skewed_merge_default_vs_date_order_diverges`, `skewed_merge_topo_time_vs_date_order_500_oid_exact_order_eq`, `skewed_merge_topo_time_vs_date_order_500_oid_set_eq` 모두 `true`.

## 4. Remaining / New Findings

- **`CLD-W2-025` [NON-BLOCKING] SP-10 문구와 코드의 단언 형태 차이**: 치우친 병합 그래프 순서 검사는 `assert_eq!(m_g2_oids, m_cli_oids)`가 아니라 `assert!(m_g2_oids == m_cli_oids)`입니다(`main.rs:371-375`). 강제 효과는 같지만 실패 시 diff가 출력되지 않고, `report.md:27`과 `ADR-008`의 "`assert_eq!` enforced" 표현과 글자 그대로는 다릅니다. 선형 100k 두 쌍은 실제 `assert_eq!`이고 JSON에는 리터럴 `true`로 기록됩니다.
- **`CLD-W2-026` [NON-BLOCKING] SP-10 문서 수치의 실행 간 편차**: git2 `TOPOLOGICAL|TIME` warm p50이 커밋된 증거는 690.04ms, 내 실행은 896.821ms입니다. fetch 총 시간도 `ADR-008`의 4,200ms 대비 4,740ms입니다. "CLI + commit-graph가 훨씬 빠르다"는 결론은 그대로이나 ADR의 배수 표기(13.7x 등)는 단일 실행 값입니다.
- **`CLD-W2-027` [NON-BLOCKING] SP-10 잔여 표기**: 내부 식별자 `measure_cold_and_warm`, `*_cold` 변수명이 남아 있습니다(출력 키는 아님). `report.md:17`의 재현 명령 예시와 `raw/sp10-benchmark.json:10`의 오류 메시지에 로컬 `<TEMP_DIR>` 경로가 증거로 남아 있습니다(소스에는 없음).
- **`CLD-W2-028` [NON-BLOCKING] SP-08 비밀 파일의 이름 있는 스트림**: 후보 `.env:x`가 `resolve_confined_worktree_path`의 비밀 패턴 검사를 통과합니다(읽기는 스트림이 없어 열기 실패, `.env::$DATA`는 읽기·쓰기 모두 차단). `.env:x`로의 쓰기는 시험하지 않았습니다. 본문 내용 유출은 관측되지 않았습니다.
- **`CLD-W2-029` [NON-BLOCKING] SP-08 거부 후 부작용 가능성**: `create_new=false`로 새 파일을 만든 뒤 사후 검사에서 거부되면 빈 파일이 루트 안에 남을 수 있는 구조입니다(코드 검토 기준, 루트 밖 영향 없음).
- **`CLD-W2-030` [NON-BLOCKING] SP-04 fail-closed 범위**: 테스트는 `create_and_assign(u32::MAX)` 실패만 실행하고, `spawn_pane`의 실패 시 종료 분기(`lib.rs:305-317`)는 코드 검토로만 확인했습니다. SP-04는 SP-08과 달리 스폰 후에 Job을 할당하므로 그 사이 짧은 경합 창이 남습니다.
- **`CLD-W2-031` [NON-BLOCKING] 테스트 뒷정리**: SP-04와 SP-08 테스트가 하위 폴더만 지우고 빈 `tmp/`를 남깁니다(gitignore 대상, 이번에 수동 삭제).

BLOCKING 항목은 없습니다.

## 5. Independent Gate Verdict

**`PASS_WITH_CONSTRAINTS`**

제약: 실제 에이전트 CLI의 `L2`/`L3` 격리는 계속 `Not Verified`이며(무인 Autonomous/Custom 거부 유지), 호스트 파일 I/O는 반드시 `open_confined_readonly_file` / `open_confined_write_file`를 거쳐야 합니다. SP-10 성능 수치는 OS 캐시가 데워진 단일 프로세스 측정값입니다.

위생: `<TEMP_DIR>` 삭제 완료, `git status --short --ignored` 출력 없음, HEAD 변동 없음.