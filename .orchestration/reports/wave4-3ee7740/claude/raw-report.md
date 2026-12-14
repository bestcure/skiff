검증은 끝났고, 결과를 정리합니다.

# M0 Wave 4 Round 3 독립 재검증 결과 (`SP-14` 및 Kit)

**판정은 `FAIL_BLOCKING_FOUND`입니다.** Rust 쪽은 모두 통과했지만, MacBook 수집 스크립트의 sanitizer가 출력 전체를 0바이트로 만들어 Section 1이 동작하지 않습니다.

## 1. 검증 헤더

| 항목 | 결과 |
|---|---|
| `git rev-parse HEAD` | `3ee7740903cc21a3ded53c5f3c43197d063a40d1` 일치 |
| `git status --short` / `--ignored` | 검증 전후 모두 비어 있음 |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 |
| 추적 파일 수정 | 없음 (sanitizer 실험은 저장소 밖 임시 폴더에서 하고 삭제함) |

## 2. 이전 지적 종결 표

| ID | 내용 | 상태 | 근거 |
|---|---|---|---|
| `CLD-W4R2-001`·`002` + `CDX-W4R2-006` | `kit/run-macbook-wave4.sh` sanitizer | **미종결 (BLOCKING)** | 정규식 로직은 고쳐졌으나 함수 배선이 깨져 출력이 0바이트. 아래 `CLD-W4R3-001` |
| `CDX-W4R2-001` | 폐기(revoke) 시 WS 즉시 종료 | 종결 | `biased;` select는 `src/lib.rs:1159`, `1248`. `bounded_close_ws` 50ms/25ms는 `src/lib.rs:1143-1146`. 백로그 버스트 후 폐기 테스트는 `tests/cross_device_tests.rs:636-684` |
| `CDX-W4R2-002` | shutdown 시 열린 WS 정리 | 종결 | `ws_session_dones` drain은 `src/lib.rs:606-610`, `host_shutdown_rx` 분기는 `src/lib.rs:1254`. WS를 열어 둔 채 `host.shutdown().await` 하는 테스트는 `tests/cross_device_tests.rs:753-776` |
| `CDX-W4R2-003` | 구조화 튜플 해시 + `kind` 별도 비교 | 종결 | `src/lib.rs:802`, `815`. `("send_message","x:y")` 대 `("send_message:x","y")` → `409`는 `tests/cross_device_tests.rs:345-377` |
| `CDX-W4R2-004` | `since == 0`도 floor 아래면 snapshot | 종결 | `src/lib.rs:1067`, `1204`. 테스트는 `tests/cross_device_tests.rs:695-719` |
| `CDX-W4R2-005` | 강제 `Lagged` 테스트, 엄격한 `Close`/`None`, 임시 폴더 삭제 단언 | 종결 | 560건 flood는 `tests/cross_device_tests.rs:721-749`, 엄격 단언은 `:671-684`, `assert!(!dir_path.exists())`는 `:860`. 3회 실행 모두 잔여 0 |
| `CLD-W4R2-003` | 컨트롤러 폐기 시 `lease_changed`(`NULL`) 발행·단언 | **부분 종결** | 발행은 됨(`src/lib.rs:445-470`). 테스트는 `controller_device_id`가 비었는지만 확인하고(`tests/cross_device_tests.rs:689`), `lease_changed` 이벤트 자체는 단언하지 않음 |
| `CLD-W4R2-004` | 런북 출력 경로 갱신, 낡은 `sp13` 로그 제거 | **부분 종결** | `kit/MACBOOK_RUNBOOK.md:61-62`는 갱신됨. 4행과 76행에는 예전 표기 `wave4-macbook-results/`가 남아 있음 |
| `CLD-W4R2-005` | `sp14_host.rs`가 `host.shutdown().await` 호출 | 종결 | `src/bin/sp14_host.rs:77` |
| `CLD-W4R2-006` | `pty_pump_task`의 `busy_timeout = 2000` | 종결 | `src/lib.rs:675` |
| `CLD-W4R2-007`·`008` | (정의 없음) | **검증 불가** | 이 HEAD의 트리와 전체 커밋 메시지에 두 ID가 없고, 커밋도 `001..006`만 해결했다고 적혀 있음 |

보고서·ADR 확인 사항은 모두 맞습니다.

- **지표 일치**: `report.md:27`의 `keepalive_rtt_ms = 0.129`, `ade_proc_us = 24`가 `raw/sp14-windows-metrics.json`과 같습니다.
- **`ADR-014`**: 상태는 `Proposed` 그대로입니다 (`docs/adr/ADR-014-cross-device-integration.md:1`, `3`).
- **성능 목표**: `50MB`/`200MB`/`1.5s`/`500ms`와 `24h`/`72h`는 변경 없습니다 (ADR 15행, `report.md:8`).
- **`SP-13` 제외**: `REWORK_REQUIRED`로 제외돼 있습니다 (`report.md:7`, 스크립트 193행).
- **물리 기기 범위**: MacBook/iPhone/Direct-DERP/재부팅은 `Blocked` 그대로입니다 (`report.md:6`, ADR 19행).

## 3. Round 3 실행 매트릭스

| 항목 | 결과 |
|---|---|
| `sp14_host` release 빌드 | 종료 코드 0, 경고 0 (두 번째는 증분 빌드에서 센 값) |
| 테스트 스위트 | 3회 실행, 매회 `2/2` 통과, 경고 0 |
| `$env:TEMP`의 `skiff-sp14-*` 폴더 | 실행 전 0, 매회 실행 후 0 |
| `bash -n run-macbook-wave4.sh` | 종료 코드 0 |
| sanitizer 실제 함수 (python3 경로) | **실패**: 종료 코드 0, 출력 0바이트 |
| Section 1 실행 (1–94행 임시 사본) | **실패**: 종료 코드 141, `00-prereqs.txt` 0바이트, `arch=` 줄 없음 |
| 내장 Python 정규식만 따로 (데이터를 stdin으로 정상 공급) | 통과: 아래 표 |
| sed 대체 경로 (python3 숨김, GNU sed) | 종료 코드 0, `172.16.x` 오류 없음. 다만 마스킹 범위가 좁음 (`CLD-W4R3-002`) |

정규식 로직만 따로 돌린 결과입니다.

| 입력 | 출력 |
|---|---|
| `$HOME/...` | `<MAC_USER_HOME>/...` |
| `$REPO_ROOT/x` | `<REPO_ROOT>/x` |
| 짧은 사용자명 단독 | `<MAC_USER>` |
| `*.ts.net` | `<TAILNET_HOST>` |
| `100.64.0.12` | `<TAILNET_IP>` |
| `192.168.1.5`, `172.16.5.4` | `<LAN_IP>` |
| `110.2.3.4` | 그대로 유지 (`1<LAN_IP>` 아님) |
| `fd7a:115c:a1e0::1` | `<IPV6_PRIVATE>` |
| `/var/folders/xx/yy` | `<MAC_TMP_PATH>` |

## 4. 잔여 지적

**`CLD-W4R3-001` — BLOCKING: sanitizer가 모든 출력을 지움** (`kit/run-macbook-wave4.sh:35`)
- **원인**: `python3 - ... <<'PY'`에서 heredoc이 파이프로 들어온 stdin을 대체합니다. Python은 스크립트만 읽고 `sys.stdin.read()`는 빈 문자열을 받습니다.
- **플랫폼 무관**: 셸 리다이렉션 동작입니다. `echo PIPED | cat <<'EOF'`로도 heredoc 내용만 나오는 것을 확인했습니다.
- **영향**: 빈 출력은 항상 재현됩니다. 141 중단은 타이밍에 따라 달라질 수 있습니다. `run_logged`(150행)도 같은 함수를 쓰므로 MacBook에서 모든 `*.log`가 비게 됩니다(이 부분은 실행하지 않고 코드로 판단).
- **성격**: 정보 유출은 없고, 증거가 전혀 수집되지 않는 기능 실패입니다.
- **수정 방향**: 스크립트를 `python3 -c`로 넘기거나 별도 fd로 전달해 stdin을 데이터용으로 남겨 둡니다.

**`CLD-W4R3-002` — NON-BLOCKING: sed 대체 경로의 마스킹이 문서와 다름** (`kit/run-macbook-wave4.sh:66-71`)
- `10.x`, `.ts.net`, IPv6, 사용자명, 호스트명, `/var/folders`가 그대로 남습니다.
- `100.128.0.1` 같은 CGNAT 밖 주소도 `<TAILNET_IP>`로 바뀝니다.
- `MACBOOK_RUNBOOK.md:61`과 `report.md:35`는 전부 마스킹된다고 적고 있습니다.
- macOS BSD sed에서는 실행하지 못했고 GNU sed 결과만 있습니다.

**`CLD-W4R3-003` — NON-BLOCKING: Python 정규식의 가장자리 경우** (`kit/run-macbook-wave4.sh:50-60`)
- 2글자 이하 사용자명은 `$HOME` 밖에서 마스킹되지 않습니다.
- `fc00::1`(ULA의 `fc` 절반)은 마스킹되지 않습니다.
- `1.10.2.3.4`는 `1.<LAN_IP>`가 됩니다.
- 홈 경로가 접두사로 겹치는 이웃 경로는 `<MAC_USER_HOME>2/...`가 됩니다.

**`CLD-W4R3-004` — NON-BLOCKING: `lease_changed`(`NULL`) 이벤트 단언 없음** (`tests/cross_device_tests.rs:686-689`)
- 폐기 후 이벤트 목록에서 해당 이벤트를 확인하는 단언이 없습니다.

**`CLD-W4R3-005` — NON-BLOCKING: 문서 불일치**
- `kit/MACBOOK_RUNBOOK.md:4`, `:76`에 예전 경로 표기가 남아 있습니다.
- `report.md:26`은 재시작 뒤에도 `"x:y"` `409`가 유지된다고 적었지만, 테스트는 재시작 전에만 확인합니다.

**`CLD-W4R3-006` — NON-BLOCKING: 백프레셔 경로는 코드 확인만 됨** (`tests/cross_device_tests.rs:637-653`)
- 작은 명령 8건으로는 소켓 버퍼가 차지 않습니다. 전송이 막힌 상태에서의 bounded close는 테스트로 증명되지 않았습니다.

## 5. 독립 게이트 판정

**`FAIL_BLOCKING_FOUND`**

- `SP-14` Windows 하니스(Rust 코드·테스트)는 이번 라운드 범위에서 통과입니다.
- `CLD-W4R3-001` 때문에 MacBook kit이 Section 1부터 동작하지 않아, `CLD-W4R2-001`·`002`와 `CDX-W4R2-006`은 종결되지 않았습니다.
- `CLD-W4R2-007`·`008`은 정의를 찾을 수 없어 판단하지 않았습니다. 범위를 알려 주시면 다시 확인하겠습니다.