# M0 Wave 4 독립 검증 결과 — `SP-14` (Windows 하네스, MacBook/iPhone kit, `ADR-014`)

판정은 **`FAIL_BLOCKING_FOUND`** 입니다. 빌드와 테스트는 통과했고 호스트의 보안 동작도 실시간 프로브로 대부분 확인됐지만, 차단 항목이 3건 있습니다: 임시 폴더 누수, MacBook 스크립트의 인증서 핀 미결합, MacBook 스크립트가 없는 경로를 참조하는 문제.

## 1. 검증 헤더

| 항목 | 결과 |
|---|---|
| `HEAD` | `10aa3af4ff64abc22c1a2c3f5fe69e91d420b6d1` 일치 |
| `git status --short` / `--ignored` | 검증 전후 모두 비어 있음 |
| `git diff main -- SKIFF_FINAL_DESIGN` | 비어 있음 |
| M1 디렉터리 (`apps/`, `crates/`, `packages/`) | 없음 |
| 추적 파일 수정 | 없음 |

## 2. Wave 4 실행 매트릭스

| 항목 | 결과 |
|---|---|
| `sp14_host` 릴리스 빌드 | 성공, 경고 0 |
| 릴리스 테스트 | 2/2 통과, 경고 0 |
| 임시 폴더 정리 | **실패** — 제 실행 후 `skiff-sp14-e2e-<pid>` 폴더가 SQLite 파일과 함께 남음 |
| 잔존 프로세스 | 없음 |

- 제 실행 전에도 같은 형태의 폴더 3개가 이미 있었습니다(오늘 12:36~12:38 생성, 각각 `sp14_host.sqlite` 1개).
- 제 실행이 만든 폴더 1개는 직접 지웠고, 기존 3개는 제 것이 아니라 그대로 두었습니다.

## 3. 감사 결과

### 실시간 프로브로 확인된 동작

`sp14_host` 바이너리를 루프백에 띄우고 핀 검증 클라이언트로 직접 호출했습니다.

| 요구 사항 | 결과 |
|---|---|
| 루프백 기본 바인드 | `127.0.0.1` 확인 |
| `0.0.0.0`, `::`, 공인 IPv4/IPv6, IPv4-mapped 공인 주소 바인드 | 모두 시작 거부 |
| Funnel 헤더(`tailscale-funnel-ingress`) | `/`, 페어링, 인증된 API, WSS 모두 `403` |
| 1회용 페어링, `Tailnet != Auth` | 무인증·위조 토큰 `401`, 코드 재사용 `401` |
| 즉시 해지 | 열린 WSS 2개가 약 7ms 뒤 close 프레임 수신, 이후 HTTP·WSS `401` |
| 재시작 후 지속성 (프로세스 강제 종료 후 같은 데이터 폴더) | 해지 유지 `401`, 이벤트 14건·dedup 영수증·아티팩트 SHA-256 보존 |
| `command_id` dedup | 재전송 시 `duplicate=true`, 같은 `seq` |
| PTY와 `Controller Lease` | 리스 없으면 `403`, 보유자만 `200`, 실제 `cmd.exe` 출력이 WSS로 전달됨 |
| 아티팩트 SHA-256 | 업로드·다운로드 바이트와 해시 일치, 경로 조작 ID `404` |
| 승인 동기화 | 요청 → 다른 기기 승인 → 상대 기기에서 `approval_resolved` 조회 |
| RTT와 `ade_proc_us` 분리 | 별도 값으로 보고됨 |
| `SP-13` 비의존 | `Cargo.toml`과 소스에 `SP-13`·복원 경로 참조 없음 |
| `SnapshotRequired` | 커밋된 테스트에서만 확인. 보존 하한이 테스트 전용 함수로만 바뀌어 외부 프로브는 불가 |

### 문서·kit 확인

- **`ADR-014`**: `Proposed` 유지 (`docs/adr/ADR-014-cross-device-integration.md:3`).
- **목표치**: `50MB`/`200MB`/`1.5s`/`500ms`와 `24h`/`72h` soak가 `report.md:8`, ADR 15행에 그대로 있습니다. `HEAD` 커밋은 이 두 문서와 `SP-14` 외에는 건드리지 않습니다.
- **Blocked 표기**: 실물 MacBook, iPhone, Tailscale Direct/DERP, 재부팅이 `report.md:6`, ADR 19행에 명시돼 있습니다.
- **kit 하드코딩**: Tailscale IP·호스트명, OS 경로, 비밀값 0건입니다.
- **`SP-13`**: `run-macbook-wave4.sh:88`에서 `SKIPPED (BLOCKED)`로 기록됩니다.

### BLOCKING

**CLD-W4-001 — 테스트가 임시 폴더를 남김** (`spikes/m0/SP-14/tests/cross_device_tests.rs:33-37`)
- 지정된 게이트 항목("`skiff-sp14-*` 잔존 없음")이 재현 가능하게 실패합니다. 확인된 4회 실행 모두 폴더가 남았습니다.
- 원인은 코드 읽기에 따른 추정입니다. `TempDirGuard`의 삭제 실패가 `let _ =`로 무시되는데, 그 시점에 중단된 호스트 태스크가 SQLite 연결을 아직 쥐고 있어 Windows에서 삭제가 막히는 것으로 보입니다.

**CLD-W4-002 — MacBook 스크립트의 인증서 핀이 실제 연결에 묶여 있지 않음** (`spikes/m0/SP-14/kit/run-macbook-wave4.sh:99-107`)
- 핀은 별도의 1회용 연결에서만 확인합니다.
- 페어링 코드와 토큰은 그 뒤 새로 여는 무검증 연결(`ssl._create_unverified_context()`)로 전송됩니다.
- `SKIFF_CERT_SHA256`가 없으면 프로브를 건너뛰므로 필수 입력이긴 하지만, 비밀값이 오가는 연결은 핀으로 보호되지 않습니다. "핀 강제"라는 요구를 충족하지 못합니다.

**CLD-W4-003 — MacBook 스크립트가 이 브랜치에 없는 스파이크를 참조함** (`run-macbook-wave4.sh:81-87`)
- 참조하는 매니페스트 7개 중 6개(`SP-01`, `SP-02`, `SP-04`, `SP-05`, `SP-08`, `SP-09`)가 `HEAD`에 없습니다. 이들은 `spike/m0-wave1`·`wave2` 브랜치에만 있고, `SP-08`은 여기서 `SP-08-security-probe`라는 다른 이름입니다.
- 런북이 지시하는 브랜치에서 돌리면 macOS 결과 대부분이 원인과 무관하게 `FAIL`로 기록됩니다. `report.md:6`의 "kit ready"와 맞지 않습니다.
- `--bench-only` 플래그도 이 트리에서는 정의를 찾지 못했습니다.

### NON-BLOCKING

**CLD-W4-004 — Funnel 차단이 정적 경로에 빠져 있고 헤더 이름이 미검증** (`src/lib.rs:68-78`, `516-526`)
- Funnel 헤더가 있어도 `/manifest.webmanifest`, `/sw.js`, `/icon.svg`는 `200`입니다.
- `Tailscale-Funnel-Request` 헤더는 `200`으로 통과합니다. 실제 Tailscale이 붙이는 헤더 이름은 웹 접근이 거부돼 확인하지 못했습니다.

**CLD-W4-005 — 리스·해지 권한이 느슨함** (`src/lib.rs:547-583`)
- 리스 보유자가 있어도 다른 기기가 동의 없이 가져갈 수 있습니다.
- 해지된 기기가 `controller_device_id`로 계속 남습니다(입력 자체는 `401`로 막힘).
- 페어링된 기기는 누구든 다른 기기를 해지할 수 있습니다.

**CLD-W4-006 — 재시작마다 인증서 핀이 바뀜** (`src/lib.rs:1035-1037`)
- 인증서를 매번 새로 만들기 때문에 핀 고정 클라이언트와 iPhone 신뢰 설정은 호스트 재시작 때마다 다시 해야 합니다. 런북과 체크리스트에 이 안내가 없습니다.

**CLD-W4-007 — 커밋된 테스트의 검증 공백** (`tests/cross_device_tests.rs:506-507`, `564-577`)
- 해지 시 WSS 종료를 단언하지 않습니다(`let _ = closed_frame`). 이 동작은 제 프로브로만 확인됐습니다.
- 메트릭의 `*_ok` 값은 모두 하드코딩된 `true`입니다.
- 승인 결과가 상대 기기에 보이는지, "Offline Draft"(`report.md:19`)가 동작하는지는 Rust 테스트에 없습니다.

**CLD-W4-008 — dedup이 원자적이지 않음** (`src/lib.rs:592-697`)
- 조회와 기록 사이에 잠금이 풀립니다. 48건 동시 전송으로는 재현되지 않았으므로(1건만 적용) 코드상 가능성으로만 남깁니다.
- 다른 기기가 같은 `command_id`에 다른 내용을 보내도 조용히 중복 처리됩니다.

**CLD-W4-009 — 보고서 수치와 raw 증거 불일치** (`report.md:26`, `raw/sp14-windows-metrics.json`)
- 보고서는 `2.44 ms`/`59 us`, raw 파일은 `2.356`/`51`입니다.
- raw 로그의 실행 파일 경로는 손으로 고친 흔적이 있습니다.

**CLD-W4-010 — MacBook 결과 폴더가 커밋될 수 있음** (`run-macbook-wave4.sh:9`, `77`)
- 기본 출력 위치가 저장소 안인데 `.log`만 gitignore 대상이고 `.txt`·`.json`은 아닙니다.
- 마스킹은 홈 경로와 `100.x` 주소만 처리하고 LAN IP와 호스트명은 남습니다.

**CLD-W4-011 — RTT 측정에 TLS 핸드셰이크가 포함됨** (`tests/cross_device_tests.rs:349-351`, `run-macbook-wave4.sh:117-121`)
- 요청마다 새 연결을 열어 재므로, Tailscale 구간에서는 RTT가 실제보다 크게 나옵니다.

### 확인하지 못한 것
- 2MB 초과 업로드 거부: 3MB 전송 중 연결이 끊겨 상태 코드를 받지 못했습니다.
- 실물 MacBook·iPhone·Tailscale·재부팅은 범위 밖(Blocked)입니다.

## 4. 독립 게이트 판정

**`FAIL_BLOCKING_FOUND`** — CLD-W4-001, 002, 003을 고친 뒤 재검증이 필요합니다. `SP-14` 호스트 자체의 보안 경계는 Windows 루프백 범위에서 요구대로 동작했습니다.