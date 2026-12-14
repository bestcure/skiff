#!/usr/bin/env bash
set -euo pipefail

# Skiff M0 Wave 4 — Automated MacBook Verification Script
# Collects sanitized macOS spike results + pinned SP-14 live cross-device probe.
# Outputs stay OUTSIDE the repository by default; NEVER hardcodes personal hosts/IPs.

PREREQS_ONLY=0
if [ "${1:-}" = "--prereqs-only" ]; then
  PREREQS_ONLY=1
fi

to_host_path() {
  if command -v cygpath >/dev/null 2>&1; then
    cygpath -m "$1"
  else
    printf '%s' "$1"
  fi
}

KIT_DIR="$(to_host_path "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)")"
REPO_ROOT="$(to_host_path "$(cd "$KIT_DIR/../../../.." && pwd)")"
SANITIZER="$KIT_DIR/sanitize_log.py"
OUT_DIR="$(to_host_path "${OUT_DIR:-${TMPDIR:-/tmp}/skiff-wave4-macbook-results}")"
TEMP_STAGE="$(to_host_path "${TMPDIR:-/tmp}/skiff-wave4-run-$$")"
HOST_URL="${SKIFF_HOST_URL:-}"
PAIR_CODE="${SKIFF_PAIRING_CODE:-}"
CERT_SHA256="${SKIFF_CERT_SHA256:-}"
HOST_NAME_RAW="$(hostname -s 2>/dev/null || hostname 2>/dev/null || echo mac-host)"
USER_RAW="${USER:-macuser}"

WT_W1=""
WT_W2=""
WT_W3=""

cleanup() {
  if [ -n "$WT_W1" ] && [ -d "$WT_W1" ]; then
    git -C "$REPO_ROOT" worktree remove --force "$WT_W1" >/dev/null 2>&1 || rm -rf "$WT_W1"
  fi
  if [ -n "$WT_W2" ] && [ -d "$WT_W2" ]; then
    git -C "$REPO_ROOT" worktree remove --force "$WT_W2" >/dev/null 2>&1 || rm -rf "$WT_W2"
  fi
  if [ -n "$WT_W3" ] && [ -d "$WT_W3" ]; then
    git -C "$REPO_ROOT" worktree remove --force "$WT_W3" >/dev/null 2>&1 || rm -rf "$WT_W3"
  fi
  rm -rf "$TEMP_STAGE"
}
trap cleanup EXIT

mkdir -p "$OUT_DIR" "$TEMP_STAGE"

if ! command -v python3 >/dev/null 2>&1; then
  echo "ERROR: python3 is required for standalone UTF-8 log sanitization and JSON reporting." >&2
  exit 1
fi
if [ ! -f "$SANITIZER" ]; then
  echo "ERROR: missing sanitizer script at $SANITIZER" >&2
  exit 1
fi

sanitize_stream() {
  MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL="*" python3 "$SANITIZER" \
    --home "${HOME:-}" \
    --repo-root "${REPO_ROOT:-}" \
    --user "${USER_RAW:-}" \
    --host "${HOST_NAME_RAW:-}" \
    "$@"
}

run_logged() {
  local name="$1"
  local wd="$2"
  shift 2
  echo "--- Running $name ---"
  set +e
  (cd "$wd" && "$@") >"$TEMP_STAGE/${name}.raw.log" 2>&1
  local cmd_rc=$?
  set -e

  if ! sanitize_stream --fail-on-empty < "$TEMP_STAGE/${name}.raw.log" > "$OUT_DIR/${name}.log"; then
    echo "ERROR: log collection failed or produced empty output for $name (cmd_rc=$cmd_rc)" >&2
    echo "RESULT=$name LOG_COLLECTION_FAILED exit=$cmd_rc" >> "$OUT_DIR/02-matrix.txt"
    return 1
  fi

  if [ "$cmd_rc" -eq 0 ]; then
    echo "RESULT=$name PASS" >> "$OUT_DIR/02-matrix.txt"
  else
    echo "RESULT=$name FAIL exit=$cmd_rc" >> "$OUT_DIR/02-matrix.txt"
  fi
  return "$cmd_rc"
}

echo "=== 1. Prerequisite & Tool Version Check (Read-Only) ==="
RAW_ARCH="$(uname -m 2>/dev/null || echo unknown)"
case "$RAW_ARCH" in
  arm64|aarch64) ARCH_CLASS="Apple Silicon ($RAW_ARCH)" ;;
  x86_64|amd64) ARCH_CLASS="Intel ($RAW_ARCH)" ;;
  *) ARCH_CLASS="Other ($RAW_ARCH)" ;;
esac

MISSING_TOOLS=()
: > "$TEMP_STAGE/00-prereqs.raw"
{
  echo "timestamp_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "sw_vers=$(sw_vers -productVersion 2>/dev/null || echo non-macos)"
  echo "arch=$RAW_ARCH"
  echo "arch_class=$ARCH_CLASS"
} >> "$TEMP_STAGE/00-prereqs.raw"
for tool in xcode-select rustc cargo node pnpm python3 git tailscale; do
  if command -v "$tool" >/dev/null 2>&1; then
    case "$tool" in
      rustc|cargo) echo "$tool=$($tool --version)" ;;
      node) echo "node=$($tool --version)" ;;
      pnpm) echo "pnpm=$($tool --version)" ;;
      python3) echo "python3=$($tool --version 2>&1)" ;;
      git) echo "git=$($tool --version)" ;;
      xcode-select) echo "xcode_select=$($tool -p 2>/dev/null || echo installed)" ;;
      tailscale) echo "tailscale=installed" ;;
    esac >> "$TEMP_STAGE/00-prereqs.raw"
  else
    echo "MISSING_TOOL=$tool" >> "$TEMP_STAGE/00-prereqs.raw"
    MISSING_TOOLS+=("$tool")
  fi
done
sanitize_stream --fail-on-empty < "$TEMP_STAGE/00-prereqs.raw" > "$OUT_DIR/00-prereqs.txt"
cat "$OUT_DIR/00-prereqs.txt"

python3 - "$OUT_DIR/00-summary.json" "$RAW_ARCH" "$ARCH_CLASS" "${MISSING_TOOLS[*]:-}" <<'PY'
import json, sys
out_path, arch, arch_class, missing_str = sys.argv[1:5]
data = {
    "prereqs_collected": True,
    "arch": arch,
    "arch_class": arch_class,
    "missing_tools": [x for x in missing_str.split(" ") if x],
}
with open(out_path, "w", encoding="utf-8") as f:
    json.dump(data, f, indent=2)
PY

if [ "$PREREQS_ONLY" -eq 1 ]; then
  echo "=== Prereqs-only mode complete: $OUT_DIR ==="
  exit 0
fi

if [ "$(uname -s 2>/dev/null || echo unknown)" = "Darwin" ]; then
  for req in rustc cargo node pnpm git; do
    if ! command -v "$req" >/dev/null 2>&1; then
      echo "MISSING REQUIRED TOOL: $req (install without overwriting already-present tools; see MACBOOK_RUNBOOK.md)" >&2
    fi
  done
fi

echo "=== 2. Read-Only Tailscale Topology Check (Redacted) ==="
if command -v tailscale >/dev/null 2>&1; then
  tailscale status --json > "$TEMP_STAGE/ts-raw.json" 2>/dev/null || true
  if [ -s "$TEMP_STAGE/ts-raw.json" ]; then
    python3 - "$TEMP_STAGE/ts-raw.json" > "$OUT_DIR/01-tailscale-mode.json" <<'PY'
import json, sys
try:
    d = json.load(open(sys.argv[1], encoding="utf-8"))
    peers = d.get("Peer", {}) or {}
    summary = []
    for idx, p in enumerate(peers.values(), 1):
        summary.append({
            "peer_index": idx,
            "online": bool(p.get("Online", False)),
            "cur_addr_present": bool(p.get("CurAddr", "")),
            "relay": bool(p.get("Relay", "")),
            "mode_guess": "Direct" if p.get("CurAddr") else ("DERP" if p.get("Relay") else "Idle")
        })
    print(json.dumps({"self_online": bool(d.get("Self", {}).get("Online", False)), "peers": summary}, indent=2))
except Exception as exc:
    print(json.dumps({"error": str(exc)}))
PY
  fi
fi

resolve_branch_tree() {
  local branch="$1"
  local dest="$2"
  local ref=""
  if git -C "$REPO_ROOT" rev-parse --verify "refs/heads/$branch" >/dev/null 2>&1; then
    ref="refs/heads/$branch"
  elif git -C "$REPO_ROOT" rev-parse --verify "refs/remotes/origin/$branch" >/dev/null 2>&1; then
    ref="refs/remotes/origin/$branch"
  fi
  if [ -n "$ref" ]; then
    git -C "$REPO_ROOT" worktree add --detach "$dest" "$ref" >/dev/null 2>&1 && echo "$dest" && return 0
  fi
  echo ""
}

WT_W1="$(resolve_branch_tree "spike/m0-wave1" "$TEMP_STAGE/wt-wave1")"
WT_W2="$(resolve_branch_tree "spike/m0-wave2" "$TEMP_STAGE/wt-wave2")"
WT_W3="$(resolve_branch_tree "spike/m0-wave3" "$TEMP_STAGE/wt-wave3")"

: > "$OUT_DIR/02-matrix.txt"
STEP_FAILS=0

run_spike_step() {
  local name="$1"
  local wd="$2"
  shift 2
  if ! run_logged "$name" "$wd" "$@"; then
    STEP_FAILS=$((STEP_FAILS + 1))
  fi
}

echo "=== 3. Sequential macOS Spike Tests ==="
if [ -n "$WT_W1" ] && [ -f "$WT_W1/spikes/m0/SP-01/Cargo.toml" ]; then
  run_spike_step "sp01-posix" "$WT_W1" cargo test --release --manifest-path "spikes/m0/SP-01/Cargo.toml"
else
  echo "RESULT=sp01-posix SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave1)" >> "$OUT_DIR/02-matrix.txt"
fi

if [ -n "$WT_W1" ] && [ -f "$WT_W1/spikes/m0/SP-02/src-tauri/Cargo.toml" ]; then
  run_spike_step "sp02-tauri-build" "$WT_W1" bash -c 'pnpm --dir spikes/m0/SP-02 install --frozen-lockfile && pnpm --dir spikes/m0/SP-02 build && cargo build --release --locked --features custom-protocol --manifest-path spikes/m0/SP-02/src-tauri/Cargo.toml'
else
  echo "RESULT=sp02-tauri-build SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave1)" >> "$OUT_DIR/02-matrix.txt"
fi

if [ -n "$WT_W2" ] && [ -f "$WT_W2/spikes/m0/SP-04/pty-host/Cargo.toml" ]; then
  run_spike_step "sp04-pty-posix" "$WT_W2" cargo test --release --manifest-path "spikes/m0/SP-04/pty-host/Cargo.toml"
else
  echo "RESULT=sp04-pty-posix SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave2)" >> "$OUT_DIR/02-matrix.txt"
fi

if [ -n "$WT_W1" ] && [ -f "$WT_W1/spikes/m0/SP-05/Cargo.toml" ]; then
  run_spike_step "sp05-sqlite-posix" "$WT_W1" cargo test --release --manifest-path "spikes/m0/SP-05/Cargo.toml"
else
  echo "RESULT=sp05-sqlite-posix SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave1)" >> "$OUT_DIR/02-matrix.txt"
fi

if [ -n "$WT_W2" ] && [ -f "$WT_W2/spikes/m0/SP-08/Cargo.toml" ]; then
  run_spike_step "sp08-security-posix" "$WT_W2" cargo test --release --manifest-path "spikes/m0/SP-08/Cargo.toml"
else
  echo "RESULT=sp08-security-posix SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave2)" >> "$OUT_DIR/02-matrix.txt"
fi

if [ -n "$WT_W2" ] && [ -f "$WT_W2/spikes/m0/SP-09/src-tauri/Cargo.toml" ]; then
  run_spike_step "sp09-webview-build" "$WT_W2" bash -c 'pnpm --dir spikes/m0/SP-09 install --frozen-lockfile && pnpm --dir spikes/m0/SP-09 build && cargo build --release --features custom-protocol --manifest-path spikes/m0/SP-09/src-tauri/Cargo.toml'
else
  echo "RESULT=sp09-webview-build SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave2)" >> "$OUT_DIR/02-matrix.txt"
fi

if [ -n "$WT_W3" ] && [ -f "$WT_W3/spikes/m0/SP-12/Cargo.toml" ]; then
  run_spike_step "sp12-perf-bench" "$WT_W3" cargo run --release --manifest-path "spikes/m0/SP-12/Cargo.toml" -- --soak-secs 10
elif [ -f "$REPO_ROOT/spikes/m0/SP-12/Cargo.toml" ]; then
  run_spike_step "sp12-perf-bench" "$REPO_ROOT" cargo run --release --manifest-path "spikes/m0/SP-12/Cargo.toml" -- --soak-secs 10
else
  echo "RESULT=sp12-perf-bench SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave3)" >> "$OUT_DIR/02-matrix.txt"
fi

if [ -n "$WT_W3" ] && [ -f "$WT_W3/spikes/m0/SP-13/Cargo.toml" ]; then
  echo "NOTE=sp13-recovery-posix is an independent POSIX compile/test probe only (SP-13 gate=REWORK_REQUIRED on Windows R5; do not wire into SP-14 runtime integration)" >> "$OUT_DIR/02-matrix.txt"
  run_spike_step "sp13-recovery-posix" "$WT_W3" cargo test --release --manifest-path "spikes/m0/SP-13/Cargo.toml" -- --nocapture
else
  echo "RESULT=sp13-recovery-posix SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave3)" >> "$OUT_DIR/02-matrix.txt"
fi

echo "=== 4. Optional Live SP-14 Client Probe Against Windows Host (Single Pinned HTTPS Keep-Alive Socket) ==="
if [ -n "$HOST_URL" ] && [ -n "$PAIR_CODE" ] && [ -n "$CERT_SHA256" ]; then
  python3 - "$HOST_URL" "$PAIR_CODE" "$CERT_SHA256" > "$OUT_DIR/03-sp14-cross-device.json" <<'PY'
import hashlib, http.client, json, ssl, sys, time, urllib.parse

host_url, code, expected_sha = sys.argv[1].rstrip("/"), sys.argv[2], sys.argv[3].lower()
parsed = urllib.parse.urlparse(host_url)
host, port = parsed.hostname, parsed.port or 443

class PinnedHTTPSConnection(http.client.HTTPSConnection):
    def __init__(self, host, port, expected_pin):
        ctx = ssl._create_unverified_context()
        super().__init__(host, port=port, context=ctx, timeout=10)
        self._expected_pin = expected_pin
        self.pin_verified = False

    def connect(self):
        super().connect()
        der = self.sock.getpeercert(binary_form=True)
        actual = hashlib.sha256(der).hexdigest().lower()
        if actual != self._expected_pin:
            self.close()
            raise ssl.SSLError(f"Pinned TLS cert mismatch: expected {self._expected_pin}, got {actual}")
        self.pin_verified = True

conn = PinnedHTTPSConnection(host, port, expected_sha)
conn.request("POST", "/api/pair/complete", json.dumps({"pairing_code": code, "device_name": "MacBook-Automated"}), {"content-type": "application/json"})
r_pair = conn.getresponse()
pair = json.loads(r_pair.read().decode())
if r_pair.status != 200:
    raise SystemExit(f"Pairing failed HTTP {r_pair.status}")
tok = pair["token"]

conn.request("GET", "/api/latency", headers={"authorization": f"Bearer {tok}"})
_ = conn.getresponse().read()

t0 = time.perf_counter()
conn.request("GET", "/api/latency", headers={"authorization": f"Bearer {tok}"})
r_lat = conn.getresponse()
lat = json.loads(r_lat.read().decode())
rtt_ms = (time.perf_counter() - t0) * 1000.0

conn.request(
    "POST",
    "/api/commands",
    json.dumps({"command_id": f"mac-{int(time.time()*1000)}", "kind": "send_message", "payload": "MacBook automated verification ping"}),
    {"authorization": f"Bearer {tok}", "content-type": "application/json"},
)
r_cmd = conn.getresponse()
cmd = json.loads(r_cmd.read().decode())
conn.close()

print(json.dumps({
    "tls_pin_enforced_per_connection": conn.pin_verified,
    "paired_device_id": pair["device_id"],
    "keepalive_rtt_ms": round(rtt_ms, 3),
    "ade_proc_us": lat["ade_proc_us"],
    "command_receipt": cmd
}, indent=2))
PY
else
  echo "SKIPPED_LIVE_HOST (pass SKIFF_HOST_URL=https://<IP>:8443 SKIFF_PAIRING_CODE=<code> SKIFF_CERT_SHA256=<pin>)" | tee "$OUT_DIR/03-sp14-cross-device.txt"
fi

echo "=== Done! Sanitized outputs stored outside repo in $OUT_DIR (failed_steps=$STEP_FAILS) ==="
if [ "$STEP_FAILS" -gt 0 ]; then
  exit 1
fi
