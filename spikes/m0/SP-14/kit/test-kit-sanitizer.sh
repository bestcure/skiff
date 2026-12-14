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
grep -q '실패_한국어_로그' "$OUT_DIR/fail_probe.log"

echo "SP14_KIT_SANITIZER_ALL_PASS"
