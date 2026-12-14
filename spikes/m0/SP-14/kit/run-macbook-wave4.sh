#!/usr/bin/env bash
set -euo pipefail

# Skiff M0 Wave 4 — Automated MacBook Verification Script
# Collects sanitized macOS spike results + pinned SP-14 live cross-device probe.
# Outputs stay OUTSIDE the repository by default; NEVER hardcodes personal hosts/IPs.

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
OUT_DIR="${OUT_DIR:-${TMPDIR:-/tmp}/skiff-wave4-macbook-results}"
TEMP_STAGE="${TMPDIR:-/tmp}/skiff-wave4-run-$$"
HOST_URL="${SKIFF_HOST_URL:-}"
PAIR_CODE="${SKIFF_PAIRING_CODE:-}"
CERT_SHA256="${SKIFF_CERT_SHA256:-}"
HOST_NAME_RAW="$(hostname -s 2>/dev/null || hostname 2>/dev/null || echo mac-host)"
USER_RAW="${USER:-macuser}"

WT_W1=""
WT_W2=""

cleanup() {
  if [ -n "$WT_W1" ] && [ -d "$WT_W1" ]; then
    git -C "$REPO_ROOT" worktree remove --force "$WT_W1" >/dev/null 2>&1 || rm -rf "$WT_W1"
  fi
  if [ -n "$WT_W2" ] && [ -d "$WT_W2" ]; then
    git -C "$REPO_ROOT" worktree remove --force "$WT_W2" >/dev/null 2>&1 || rm -rf "$WT_W2"
  fi
  rm -rf "$TEMP_STAGE"
}
trap cleanup EXIT

mkdir -p "$OUT_DIR" "$TEMP_STAGE"

sanitize_stream() {
  if command -v python3 >/dev/null 2>&1; then
    python3 - "$HOME" "$REPO_ROOT" "$USER_RAW" "$HOST_NAME_RAW" <<'PY'
import re, sys

home_dir, repo_root, user_name, host_name = sys.argv[1:5]
data = sys.stdin.read()

# Ordered longest-first literal substitutions (`re.escape` avoids regex metacharacter issues)
literal_pairs = [
    (repo_root, "<REPO_ROOT>"),
    (home_dir, "<MAC_USER_HOME>"),
]
for val, repl in sorted(literal_pairs, key=lambda x: len(x[0]), reverse=True):
    if val:
        data = re.sub(re.escape(val), repl, data)

for val, repl in [(host_name, "<MAC_HOSTNAME>"), (user_name, "<MAC_USER>")]:
    if val and len(val) >= 3:
        data = re.sub(r"\b" + re.escape(val) + r"\b", repl, data)

# Tailnet hostnames, IPv4 LAN/CGNAT (with word boundaries), and IPv6 ULA/Tailnet/link-local
data = re.sub(r"\b[A-Za-z0-9.-]+\.ts\.net\b", "<TAILNET_HOST>", data)
data = re.sub(r"\b100\.(?:6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.\d{1,3}\.\d{1,3}\b", "<TAILNET_IP>", data)
data = re.sub(r"\b192\.168\.\d{1,3}\.\d{1,3}\b", "<LAN_IP>", data)
data = re.sub(r"\b10\.\d{1,3}\.\d{1,3}\.\d{1,3}\b", "<LAN_IP>", data)
data = re.sub(r"\b172\.(?:1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3}\b", "<LAN_IP>", data)
data = re.sub(r"(?i)\b(?:fd[0-9a-f]{2}|fe80):[0-9a-f:]{2,}\b", "<IPV6_PRIVATE>", data)
data = re.sub(r"(?:/private)?/var/folders/[^\s\"']+|<MAC_USER_HOME>/Library/[^\s\"']+", "<MAC_TMP_PATH>", data)

sys.stdout.write(data)
PY
  else
    sed -E \
      -e "s#$REPO_ROOT#<REPO_ROOT>#g" \
      -e "s#$HOME#<MAC_USER_HOME>#g" \
      -e 's#100\.[0-9]+\.[0-9]+\.[0-9]+#<TAILNET_IP>#g' \
      -e 's#192\.168\.[0-9]+\.[0-9]+#<LAN_IP>#g' \
      -e 's#172\.(1[6-9]|2[0-9]|3[0-1])\.[0-9]+\.[0-9]+#<LAN_IP>#g'
  fi
}

echo "=== 1. Prerequisite & Tool Version Check (Read-Only) ==="
{
  echo "timestamp_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "sw_vers=$(sw_vers -productVersion 2>/dev/null || echo unknown)"
  echo "arch=$(uname -m)"
  for tool in xcode-select rustc cargo node pnpm git tailscale; do
    if command -v "$tool" >/dev/null 2>&1; then
      case "$tool" in
        rustc|cargo) echo "$tool=$($tool --version)" ;;
        node) echo "node=$($tool --version)" ;;
        pnpm) echo "pnpm=$($tool --version)" ;;
        git) echo "git=$($tool --version)" ;;
        xcode-select) echo "xcode_select=$($tool -p 2>/dev/null || echo installed)" ;;
        tailscale) echo "tailscale=installed" ;;
      esac
    else
      echo "MISSING_TOOL=$tool"
    fi
  done
} | sanitize_stream | tee "$OUT_DIR/00-prereqs.txt"

echo "=== 2. Read-Only Tailscale Topology Check (Redacted) ==="
if command -v tailscale >/dev/null 2>&1; then
  tailscale status --json > "$TEMP_STAGE/ts-raw.json" 2>/dev/null || true
  if [ -s "$TEMP_STAGE/ts-raw.json" ] && command -v python3 >/dev/null 2>&1; then
    python3 - "$TEMP_STAGE/ts-raw.json" > "$OUT_DIR/01-tailscale-mode.json" <<'PY'
import json, sys
try:
    d = json.load(open(sys.argv[1]))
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

# Resolve Wave 1 & Wave 2 spike trees via temporary detached worktrees (`CLD-W4-003`)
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

run_logged() {
  local name="$1"
  local wd="$2"
  shift 2
  echo "--- Running $name ---"
  if (cd "$wd" && "$@" >"$TEMP_STAGE/${name}.raw.log" 2>&1); then
    echo "RESULT=$name PASS" >> "$OUT_DIR/02-matrix.txt"
  else
    echo "RESULT=$name FAIL" >> "$OUT_DIR/02-matrix.txt"
  fi
  sanitize_stream < "$TEMP_STAGE/${name}.raw.log" > "$OUT_DIR/${name}.log"
}

: > "$OUT_DIR/02-matrix.txt"
echo "=== 3. Sequential macOS Spike Tests ==="

if [ -n "$WT_W1" ] && [ -f "$WT_W1/spikes/m0/SP-01/Cargo.toml" ]; then
  run_logged "sp01-posix" "$WT_W1" cargo test --release --manifest-path "spikes/m0/SP-01/Cargo.toml"
else
  echo "RESULT=sp01-posix SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave1)" >> "$OUT_DIR/02-matrix.txt"
fi

if [ -n "$WT_W1" ] && [ -f "$WT_W1/spikes/m0/SP-02/src-tauri/Cargo.toml" ]; then
  run_logged "sp02-tauri-build" "$WT_W1" bash -c 'pnpm --dir spikes/m0/SP-02 install --frozen-lockfile && pnpm --dir spikes/m0/SP-02 build && cargo build --release --locked --features custom-protocol --manifest-path spikes/m0/SP-02/src-tauri/Cargo.toml'
else
  echo "RESULT=sp02-tauri-build SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave1)" >> "$OUT_DIR/02-matrix.txt"
fi

if [ -n "$WT_W2" ] && [ -f "$WT_W2/spikes/m0/SP-04/pty-host/Cargo.toml" ]; then
  run_logged "sp04-pty-posix" "$WT_W2" cargo test --release --manifest-path "spikes/m0/SP-04/pty-host/Cargo.toml"
else
  echo "RESULT=sp04-pty-posix SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave2)" >> "$OUT_DIR/02-matrix.txt"
fi

if [ -n "$WT_W1" ] && [ -f "$WT_W1/spikes/m0/SP-05/Cargo.toml" ]; then
  run_logged "sp05-sqlite-posix" "$WT_W1" cargo test --release --manifest-path "spikes/m0/SP-05/Cargo.toml"
else
  echo "RESULT=sp05-sqlite-posix SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave1)" >> "$OUT_DIR/02-matrix.txt"
fi

if [ -n "$WT_W2" ] && [ -f "$WT_W2/spikes/m0/SP-08/Cargo.toml" ]; then
  run_logged "sp08-security-posix" "$WT_W2" cargo test --release --manifest-path "spikes/m0/SP-08/Cargo.toml"
else
  echo "RESULT=sp08-security-posix SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave2)" >> "$OUT_DIR/02-matrix.txt"
fi

if [ -n "$WT_W2" ] && [ -f "$WT_W2/spikes/m0/SP-09/src-tauri/Cargo.toml" ]; then
  run_logged "sp09-webview-build" "$WT_W2" bash -c 'pnpm --dir spikes/m0/SP-09 install --frozen-lockfile && pnpm --dir spikes/m0/SP-09 build && cargo build --release --features custom-protocol --manifest-path spikes/m0/SP-09/src-tauri/Cargo.toml'
else
  echo "RESULT=sp09-webview-build SKIPPED (MISSING_BRANCH_WORKTREE: spike/m0-wave2)" >> "$OUT_DIR/02-matrix.txt"
fi

run_logged "sp12-perf-bench" "$REPO_ROOT" cargo run --release --manifest-path "spikes/m0/SP-12/Cargo.toml" -- --soak-secs 10
echo "RESULT=sp13-recovery-posix SKIPPED (BLOCKED: SP-13 REWORK_REQUIRED — CLD-W3R4-001 & CLD-W3R4-002 macOS __errno_location)" | tee -a "$OUT_DIR/02-matrix.txt"

echo "=== 4. Optional Live SP-14 Client Probe Against Windows Host (Single Pinned HTTPS Keep-Alive Socket) ==="
if [ -n "$HOST_URL" ] && [ -n "$PAIR_CODE" ] && [ -n "$CERT_SHA256" ]; then
  python3 - "$HOST_URL" "$PAIR_CODE" "$CERT_SHA256" > "$OUT_DIR/03-sp14-cross-device.json" <<'PY'
import hashlib, http.client, json, ssl, sys, time, urllib.parse

host_url, code, expected_sha = sys.argv[1].rstrip("/"), sys.argv[2], sys.argv[3].lower()
parsed = urllib.parse.urlparse(host_url)
host, port = parsed.hostname, parsed.port or 443

class PinnedHTTPSConnection(http.client.HTTPSConnection):
    """Custom HTTPSConnection verifying SP-14 leaf certificate SHA-256 inside connect() before ANY bytes transmit."""
    def __init__(self, host, port, expected_pin):
        # TLS transport encrypted without WebPKI CA check; authenticity enforced by SHA-256 pin check right below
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

# Measure warm Keep-Alive HTTP RTT (excludes TLS handshake) vs ADE host processing microseconds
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

echo "=== Done! Sanitized outputs stored outside repo in $OUT_DIR ==="
