#!/usr/bin/env bash
set -euo pipefail

# Regression tests for Skiff Wave 4 MacBook log sanitizer & script error handling (`CDX-W4R3-001` / `CLD-W4R3-001`)
export MSYS_NO_PATHCONV=1
export MSYS2_ARG_CONV_EXCL="*"

to_host_path() {
  if command -v cygpath >/dev/null 2>&1; then
    cygpath -m "$1"
  else
    printf '%s' "$1"
  fi
}

SCRIPT_DIR="$(to_host_path "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)")"
SANITIZER="$SCRIPT_DIR/sanitize_log.py"
RUN_SCRIPT="$SCRIPT_DIR/run-macbook-wave4.sh"
TMP_TEST_DIR="$(to_host_path "$(mktemp -d)")"

cleanup() {
  rm -rf "$TMP_TEST_DIR"
}
trap cleanup EXIT

echo "1. Checking bash syntax..."
bash -n "$RUN_SCRIPT"

echo "2. Testing piped multi-line + Korean/UTF-8 + longest-first/IPv4/IPv6 redaction..."
OUT_TXT="$({
  printf 'Line1 home: /Users/alice/dev and neighbor /Users/alice2/other\n'
  printf 'Line2 repo: /Users/alice/work/skiff/spikes/m0/SP-14\n'
  printf 'Line3 net: host my-mac.ts.net tail=100.64.5.6 non_tail=100.128.0.1 lan1=172.16.5.4 lan2=192.168.1.9 keep1=110.2.3.4 keep2=1.10.2.3.4\n'
  printf 'Line4 v6: ula1=fc00::1 ula2=fd7a:115c:a1e0::1 ll=fe80::1 tmp=/private/var/folders/xx/yy/z\n'
  printf 'Line5 utf8: 한국어 로그 테스트 성공 — 호스트=alicehost\n'
} | python3 "$SANITIZER" --home "/Users/alice" --repo-root "/Users/alice/work/skiff" --user "alice" --host "alicehost" --fail-on-empty)"

test -n "$OUT_TXT"
echo "$OUT_TXT" | grep -q '<MAC_USER_HOME>/dev and neighbor /Users/alice2/other'
echo "$OUT_TXT" | grep -q '<REPO_ROOT>/spikes/m0/SP-14'
echo "$OUT_TXT" | grep -q 'host <TAILNET_HOST> tail=<TAILNET_IP> non_tail=100.128.0.1 lan1=<LAN_IP> lan2=<LAN_IP> keep1=110.2.3.4 keep2=1.10.2.3.4'
echo "$OUT_TXT" | grep -q 'ula1=<IPV6_PRIVATE> ula2=<IPV6_PRIVATE> ll=<IPV6_PRIVATE> tmp=<MAC_TMP_PATH>'
echo "$OUT_TXT" | grep -q '한국어 로그 테스트 성공 — 호스트=<MAC_HOSTNAME>'

echo "3. Testing --fail-on-empty returns non-zero exit code (2)..."
set +e
printf '   \n' | python3 "$SANITIZER" --fail-on-empty >/dev/null 2>"$TMP_TEST_DIR/empty.err"
EMPTY_RC=$?
set -e
test "$EMPTY_RC" -eq 2
grep -q 'empty log stream' "$TMP_TEST_DIR/empty.err"

echo "4. Testing run-macbook-wave4.sh Section 1 prerequisite & JSON output + exit code preservation..."
export OUT_DIR="$TMP_TEST_DIR/kit-out"
mkdir -p "$OUT_DIR"
bash "$RUN_SCRIPT" --prereqs-only >"$TMP_TEST_DIR/run.stdout"
test -s "$OUT_DIR/00-prereqs.txt"
test -s "$OUT_DIR/00-summary.json"
grep -q 'arch=' "$OUT_DIR/00-prereqs.txt"
python3 -c '
import json, sys
raw = open(sys.argv[1], encoding="utf-8").read()
expected = [line.split("=", 1)[1].strip() for line in raw.splitlines() if line.startswith("MISSING_TOOL=")]
d = json.load(open(sys.argv[2], encoding="utf-8"))
assert d["prereqs_collected"] and d["arch"]
assert d["missing_tools"] == expected, (d.get("missing_tools"), expected)
' "$OUT_DIR/00-prereqs.txt" "$OUT_DIR/00-summary.json"

echo "4b. Testing missing_tools population with restricted PATH lacking cargo/tailscale/xcode-select..."
OUT_RESTRICTED="$TMP_TEST_DIR/kit-restricted"
PY_SHIM_DIR="$TMP_TEST_DIR/pyshim"
mkdir -p "$OUT_RESTRICTED" "$PY_SHIM_DIR"
PY_EXE="$(python3 -c 'import sys; print(sys.executable)')"
if command -v cygpath >/dev/null 2>&1; then
  PY_EXE="$(cygpath -u "$PY_EXE")"
fi
cat > "$PY_SHIM_DIR/python3" <<SHIM
#!/usr/bin/env bash
exec "$PY_EXE" "\$@"
SHIM
chmod +x "$PY_SHIM_DIR/python3"
PY_SHIM_POSIX="$PY_SHIM_DIR"
if command -v cygpath >/dev/null 2>&1; then
  PY_SHIM_POSIX="$(cygpath -u "$PY_SHIM_DIR")"
fi
OUT_DIR="$OUT_RESTRICTED" PATH="$PY_SHIM_POSIX:/usr/bin:/bin" bash "$RUN_SCRIPT" --prereqs-only >"$TMP_TEST_DIR/run_restricted.stdout"
test -s "$OUT_RESTRICTED/00-summary.json"
python3 -c '
import json, sys
raw = open(sys.argv[1], encoding="utf-8").read()
expected = [line.split("=", 1)[1].strip() for line in raw.splitlines() if line.startswith("MISSING_TOOL=")]
d = json.load(open(sys.argv[2], encoding="utf-8"))
assert len(expected) >= 1, "expected at least one missing tool in restricted PATH check"
assert d["missing_tools"] == expected, (d.get("missing_tools"), expected)
' "$OUT_RESTRICTED/00-prereqs.txt" "$OUT_RESTRICTED/00-summary.json"

echo "5. Testing failing command preserves non-zero exit code (42) and still captures UTF-8 log..."
cat > "$TMP_TEST_DIR/run_fail_probe.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
RUN_SCRIPT="$1"
OUT_DIR="$2"
REPO_ROOT="$3"
KIT_DIR="$(dirname "$RUN_SCRIPT")"
SANITIZER="$KIT_DIR/sanitize_log.py"
TEMP_STAGE="$OUT_DIR/stage"
mkdir -p "$TEMP_STAGE"
USER_RAW="u"
HOST_NAME_RAW="h"
source <(sed -n '/^sanitize_stream()/,/^}/p; /^run_logged()/,/^}/p' "$RUN_SCRIPT")
run_logged fail_probe "$REPO_ROOT" bash -c 'echo 실패_한국어_로그; exit 42'
EOF
set +e
bash "$TMP_TEST_DIR/run_fail_probe.sh" "$RUN_SCRIPT" "$OUT_DIR" "$SCRIPT_DIR"
RC_FAIL=$?
set -e
test "$RC_FAIL" -eq 42
grep -q 'RESULT=fail_probe FAIL exit=42' "$OUT_DIR/02-matrix.txt"
grep -q 'failure_kind=TEST_FAIL' "$OUT_DIR/02-matrix.txt"
grep -q '실패_한국어_로그' "$OUT_DIR/fail_probe.log"

echo "6. Testing failure_kind classification (COMPILE_FAIL vs TEST_FAIL vs ENV_FAIL) and non-overwriting --failed-only / --live-probe-only..."
cat > "$TMP_TEST_DIR/run_classify_probe.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
RUN_SCRIPT="$1"
OUT_DIR="$2"
REPO_ROOT="$3"
KIT_DIR="$(dirname "$RUN_SCRIPT")"
SANITIZER="$KIT_DIR/sanitize_log.py"
TEMP_STAGE="$OUT_DIR/stage"
mkdir -p "$TEMP_STAGE"
USER_RAW="u"
HOST_NAME_RAW="h"
source <(sed -n '/^sanitize_stream()/,/^}/p; /^run_logged()/,/^}/p' "$RUN_SCRIPT")
set +e
run_logged compile_probe "$REPO_ROOT" bash -c 'echo "error[E0425]: cannot find function"; exit 101'
run_logged env_probe "$REPO_ROOT" bash -c 'echo "[ERR_PNPM_IGNORED_BUILDS] esbuild"; exit 1'
run_logged pass_probe "$REPO_ROOT" bash -c 'echo "test result: ok. 5 passed; 0 failed; 1 ignored; finished"'
set -e
EOF
bash "$TMP_TEST_DIR/run_classify_probe.sh" "$RUN_SCRIPT" "$OUT_DIR" "$SCRIPT_DIR"
grep -q 'RESULT=compile_probe FAIL exit=101 .*failure_kind=COMPILE_FAIL' "$OUT_DIR/02-matrix.txt"
grep -q 'RESULT=env_probe FAIL exit=1 .*failure_kind=ENV_FAIL' "$OUT_DIR/02-matrix.txt"
grep -q 'RESULT=pass_probe PASS passed=5 failed=0 skipped=1 failure_kind=NONE' "$OUT_DIR/02-matrix.txt"

# Verify --help exits 0 and documents selective flags
bash "$RUN_SCRIPT" --help | grep -q -- '--failed-only'
bash "$RUN_SCRIPT" --help | grep -q -- '--spike'
bash "$RUN_SCRIPT" --help | grep -q -- '--live-probe-only'

# Verify --live-probe-only skips cleanly without live env vars and does not overwrite prior OUT_DIR
LIVE_OUT="$TMP_TEST_DIR/live-only-out"
mkdir -p "$LIVE_OUT"
OUT_DIR="$LIVE_OUT" SKIFF_HOST_URL="" SKIFF_PAIRING_CODE="" SKIFF_CERT_SHA256="" \
  bash "$RUN_SCRIPT" --live-probe-only >"$TMP_TEST_DIR/live_only.stdout"
grep -q 'SKIPPED_LIVE_HOST' "$LIVE_OUT/03-sp14-cross-device.txt"

# Verify --failed-only discovers failing steps from --from-dir WITHOUT modifying --from-dir
SEED_DIR="$TMP_TEST_DIR/seed-prev-run"
mkdir -p "$SEED_DIR"
cat > "$SEED_DIR/02-matrix.txt" <<'EOF'
RESULT=sp01-posix PASS passed=8 failed=0 skipped=0 failure_kind=NONE
RESULT=sp08-security-posix FAIL exit=101 passed=2 failed=0 skipped=0 failure_kind=NONE
EOF
SEED_HASH_BEFORE="$(python3 -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$SEED_DIR/02-matrix.txt")"
RERUN_BASE="$TMP_TEST_DIR/rerun-base"
mkdir -p "$RERUN_BASE"
# Verify canonical step mapping rejects unknown spike names cleanly
set +e
OUT_BASE="$RERUN_BASE" bash "$RUN_SCRIPT" --spike bogus_spike >/dev/null 2>"$TMP_TEST_DIR/bad_spike.err"
BAD_SPIKE_RC=$?
set -e
test "$BAD_SPIKE_RC" -eq 2
grep -q 'unknown spike identifier' "$TMP_TEST_DIR/bad_spike.err"

# Verify --failed-only reads SEED_DIR and leaves SEED_DIR completely untouched (uses empty env OUT_DIR so timestamped run-* folder is created)
unset OUT_DIR
OUT_BASE="$RERUN_BASE" bash "$RUN_SCRIPT" --dry-run --failed-only --from-dir "$SEED_DIR" >"$TMP_TEST_DIR/failed_only.stdout"
SEED_HASH_AFTER="$(python3 -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$SEED_DIR/02-matrix.txt")"
test "$SEED_HASH_BEFORE" = "$SEED_HASH_AFTER"
# CLD-MAC-004: --dry-run must NOT overwrite/create OUT_BASE/latest.txt
test ! -e "$RERUN_BASE/latest.txt"
LATEST_RUN_DIR="$(find "$RERUN_BASE" -maxdepth 1 -type d -name 'run-*' | head -n 1)"
test -n "$LATEST_RUN_DIR"
test -f "$LATEST_RUN_DIR/02-matrix.txt"
grep -q 'Running sp08-security-posix' "$TMP_TEST_DIR/failed_only.stdout"
! grep -q 'Running sp01-posix' "$TMP_TEST_DIR/failed_only.stdout"

echo "7. Testing CDX-MAC-005 (--dry-run live-probe guard), CDX-MAC-006 (ENV_FAIL rerun), CDX-MAC-008 (populated OUT_DIR), CLD-MAC-003 (SHA bind), and CLD-MAC-005 (empty --spike)..."
# 7a. CDX-MAC-005: --dry-run --live-probe-only must NOT make network calls even with SKIFF_* env vars set (point at blackhole closed port; network attempt would fail)
DRY_LIVE_OUT="$TMP_TEST_DIR/dry-live-out"
mkdir -p "$DRY_LIVE_OUT"
OUT_DIR="$DRY_LIVE_OUT" SKIFF_HOST_URL="https://127.0.0.1:1" SKIFF_PAIRING_CODE="dummy-code" SKIFF_CERT_SHA256="0000000000000000000000000000000000000000000000000000000000000000" \
  bash "$RUN_SCRIPT" --dry-run --live-probe-only >"$TMP_TEST_DIR/dry_live.stdout"
grep -q 'DRY_RUN_SKIPPED_LIVE_PROBE' "$DRY_LIVE_OUT/03-sp14-cross-device.txt"
test ! -f "$DRY_LIVE_OUT/03-sp14-cross-device.json"

# 7b. CDX-MAC-006: --failed-only must pick SKIPPED failure_kind=ENV_FAIL rows too
ENV_SEED_DIR="$TMP_TEST_DIR/seed-env-fail"
mkdir -p "$ENV_SEED_DIR"
cat > "$ENV_SEED_DIR/02-matrix.txt" <<'EOF'
RESULT=sp01-posix PASS passed=8 failed=0 skipped=0 failure_kind=NONE
RESULT=sp12-perf-bench SKIPPED failure_kind=ENV_FAIL reason=MISSING_BRANCH_WORKTREE:spike/m0-wave3
EOF
ENV_RERUN_BASE="$TMP_TEST_DIR/env-rerun-base"
mkdir -p "$ENV_RERUN_BASE"
OUT_BASE="$ENV_RERUN_BASE" bash "$RUN_SCRIPT" --dry-run --failed-only --from-dir "$ENV_SEED_DIR" >"$TMP_TEST_DIR/env_failed_only.stdout"
grep -q 'Running sp12-perf-bench' "$TMP_TEST_DIR/env_failed_only.stdout"
! grep -q 'Running sp01-posix' "$TMP_TEST_DIR/env_failed_only.stdout"

# 7c. CDX-MAC-008: Reusing ANY populated explicit OUT_DIR (even with arbitrary file 00-summary.json or custom file) nests into OUT_DIR/run-*
REUSE_OUT="$TMP_TEST_DIR/reuse-out"
mkdir -p "$REUSE_OUT"
printf '{"sentinel":true}\n' > "$REUSE_OUT/00-summary.json"
SUM_HASH_1="$(python3 -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$REUSE_OUT/00-summary.json")"
OUT_DIR="$REUSE_OUT" bash "$RUN_SCRIPT" --prereqs-only >"$TMP_TEST_DIR/reuse1.stdout"
SUM_HASH_2="$(python3 -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$REUSE_OUT/00-summary.json")"
test "$SUM_HASH_1" = "$SUM_HASH_2"
NESTED_COUNT="$(find "$REUSE_OUT" -mindepth 2 -maxdepth 2 -name '00-summary.json' | wc -l | tr -d ' ')"
test "$NESTED_COUNT" -eq 1

# 7d. CLD-MAC-005: Empty --spike "" and --spike "," reject with exit 2 cleanly without set -u unbound crash
for bad_arg in "" ","; do
  set +e
  OUT_BASE="$RERUN_BASE" bash "$RUN_SCRIPT" --spike "$bad_arg" >/dev/null 2>"$TMP_TEST_DIR/empty_spike.err"
  EMPTY_SPIKE_RC=$?
  set -e
  test "$EMPTY_SPIKE_RC" -eq 2
  grep -q 'requires at least one' "$TMP_TEST_DIR/empty_spike.err"
done

# 7e. CLD-MAC-003 (CDX-MAC-007): resolve_branch_sha prefers fetched origin/<branch> ahead of local and resolve_sha_tree binds HEAD strictly to captured SHA
MOCK_REPO="$TMP_TEST_DIR/mock_repo"
mkdir -p "$MOCK_REPO"
git -C "$MOCK_REPO" init -q
git -C "$MOCK_REPO" config user.name "test"
git -C "$MOCK_REPO" config user.email "test@example.com"
printf 'base\n' > "$MOCK_REPO/f.txt"
git -C "$MOCK_REPO" add f.txt
git -C "$MOCK_REPO" commit -q -m "base"
git -C "$MOCK_REPO" branch -M spike/m0-wave1
LOCAL_SHA="$(git -C "$MOCK_REPO" rev-parse HEAD)"
git -C "$MOCK_REPO" checkout -q --detach
printf 'remote_ahead\n' > "$MOCK_REPO/f.txt"
git -C "$MOCK_REPO" commit -q -am "ahead"
REMOTE_SHA="$(git -C "$MOCK_REPO" rev-parse HEAD)"
git -C "$MOCK_REPO" update-ref refs/remotes/origin/spike/m0-wave1 "$REMOTE_SHA"
git -C "$MOCK_REPO" checkout -q spike/m0-wave1

MOCK_WT="$TMP_TEST_DIR/mock_wt"
cat > "$TMP_TEST_DIR/test_sha_bind.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
RUN_SCRIPT="$1"
REPO_ROOT="$2"
DEST_WT="$3"
EXPECTED_SHA="$4"
source <(sed -n '/^resolve_branch_sha()/,/^}/p; /^resolve_sha_tree()/,/^}/p' "$RUN_SCRIPT")
ACTUAL_RESOLVED="$(resolve_branch_sha spike/m0-wave1)"
test "$ACTUAL_RESOLVED" = "$EXPECTED_SHA"
CREATED_WT="$(resolve_sha_tree "$ACTUAL_RESOLVED" "$DEST_WT")"
test "$CREATED_WT" = "$DEST_WT"
WT_HEAD="$(git -C "$CREATED_WT" rev-parse HEAD)"
test "$WT_HEAD" = "$EXPECTED_SHA"
BAD_WT="$(resolve_sha_tree "0000000000000000000000000000000000000000" "${DEST_WT}_bad")"
test -z "$BAD_WT"
EOF
bash "$TMP_TEST_DIR/test_sha_bind.sh" "$RUN_SCRIPT" "$MOCK_REPO" "$MOCK_WT" "$REMOTE_SHA"
git -C "$MOCK_REPO" worktree remove --force "$MOCK_WT" >/dev/null 2>&1 || rm -rf "$MOCK_WT"

echo "SP14_KIT_SANITIZER_ALL_PASS"
