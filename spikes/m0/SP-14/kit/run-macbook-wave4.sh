#!/usr/bin/env bash
set -euo pipefail

# Skiff M0 Wave 4 — Automated MacBook Verification Script
# Collects sanitized macOS spike results + SP-14 live cross-device check.
# NEVER hardcodes personal hostnames/Tailscale IPs or mutates system defaults.

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
OUT_DIR="${OUT_DIR:-$REPO_ROOT/wave4-macbook-results}"
TEMP_STAGE="${TMPDIR:-/tmp}/skiff-wave4-run-$$"
HOST_URL="${SKIFF_HOST_URL:-}"
PAIR_CODE="${SKIFF_PAIRING_CODE:-}"
CERT_SHA256="${SKIFF_CERT_SHA256:-}"

cleanup() {
  rm -rf "$TEMP_STAGE"
}
trap cleanup EXIT

mkdir -p "$OUT_DIR" "$TEMP_STAGE"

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
} | tee "$OUT_DIR/00-prereqs.txt"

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

run_logged() {
  local name="$1"
  shift
  echo "--- Running $name ---"
  if "$@" >"$TEMP_STAGE/${name}.raw.log" 2>&1; then
    echo "RESULT=$name PASS" >> "$OUT_DIR/02-matrix.txt"
  else
    echo "RESULT=$name FAIL" >> "$OUT_DIR/02-matrix.txt"
  fi
  sed -E "s|$HOME|<MAC_USER_HOME>|g; s|100\.[0-9]+\.[0-9]+\.[0-9]+|<TAILNET_IP>|g" "$TEMP_STAGE/${name}.raw.log" > "$OUT_DIR/${name}.log"
}

echo "=== 3. Sequential macOS Spike Tests ==="
run_logged "sp01-posix" cargo test --release --manifest-path "$REPO_ROOT/spikes/m0/SP-01/Cargo.toml"
run_logged "sp02-tauri-bench" cargo run --release --manifest-path "$REPO_ROOT/spikes/m0/SP-02/src-tauri/Cargo.toml" -- --bench-only || true
run_logged "sp04-pty-posix" cargo test --release --manifest-path "$REPO_ROOT/spikes/m0/SP-04/pty-host/Cargo.toml"
run_logged "sp05-sqlite-posix" cargo test --release --manifest-path "$REPO_ROOT/spikes/m0/SP-05/Cargo.toml"
run_logged "sp08-security-posix" cargo test --release --manifest-path "$REPO_ROOT/spikes/m0/SP-08/Cargo.toml"
run_logged "sp09-webview-build" cargo build --release --manifest-path "$REPO_ROOT/spikes/m0/SP-09/src-tauri/Cargo.toml"
run_logged "sp12-perf-bench" cargo run --release --manifest-path "$REPO_ROOT/spikes/m0/SP-12/Cargo.toml" -- --soak-secs 10
echo "RESULT=sp13-recovery-posix SKIPPED (BLOCKED: SP-13 REWORK_REQUIRED — CLD-W3R4-001 & CLD-W3R4-002 macOS __errno_location)" | tee -a "$OUT_DIR/02-matrix.txt"

echo "=== 4. Optional Live SP-14 Client Probe Against Windows Host ==="
if [ -n "$HOST_URL" ] && [ -n "$PAIR_CODE" ] && [ -n "$CERT_SHA256" ]; then
  python3 - "$HOST_URL" "$PAIR_CODE" "$CERT_SHA256" > "$OUT_DIR/03-sp14-cross-device.json" <<'PY'
import hashlib, json, socket, ssl, sys, time, urllib.parse, urllib.request
host_url, code, expected_sha = sys.argv[1].rstrip("/"), sys.argv[2], sys.argv[3].lower()
parsed = urllib.parse.urlparse(host_url)
host, port = parsed.hostname, parsed.port or 443

# Verify pinned TLS certificate SHA-256 before sending pairing secrets
raw_ctx = ssl._create_unverified_context()
with socket.create_connection((host, port), timeout=10) as sock:
    with raw_ctx.wrap_socket(sock, server_hostname=host) as ssock:
        der = ssock.getpeercert(binary_form=True)
actual_sha = hashlib.sha256(der).hexdigest().lower()
if actual_sha != expected_sha:
    raise SystemExit(f"Pinned TLS cert mismatch: expected {expected_sha}, got {actual_sha}")

ctx = ssl._create_unverified_context()
req = urllib.request.Request(
    f"{host_url}/api/pair/complete",
    data=json.dumps({"pairing_code": code, "device_name": "MacBook-Automated"}).encode(),
    headers={"content-type": "application/json"},
    method="POST",
)
with urllib.request.urlopen(req, context=ctx, timeout=10) as r:
    pair = json.loads(r.read().decode())
tok = pair["token"]
t0 = time.perf_counter()
lat_req = urllib.request.Request(f"{host_url}/api/latency", headers={"authorization": f"Bearer {tok}"})
with urllib.request.urlopen(lat_req, context=ctx, timeout=10) as r:
    lat = json.loads(r.read().decode())
rtt_ms = (time.perf_counter() - t0) * 1000.0
cmd_req = urllib.request.Request(
    f"{host_url}/api/commands",
    data=json.dumps({"command_id": f"mac-{int(time.time()*1000)}", "kind": "send_message", "payload": "MacBook automated verification ping"}).encode(),
    headers={"authorization": f"Bearer {tok}", "content-type": "application/json"},
    method="POST",
)
with urllib.request.urlopen(cmd_req, context=ctx, timeout=10) as r:
    cmd = json.loads(r.read().decode())
print(json.dumps({"tls_pin_verified": True, "paired_device_id": pair["device_id"], "rtt_ms": round(rtt_ms, 3), "ade_proc_us": lat["ade_proc_us"], "command_receipt": cmd}, indent=2))
PY
else
  echo "SKIPPED_LIVE_HOST (pass SKIFF_HOST_URL=https://<IP>:8443 SKIFF_PAIRING_CODE=<code> SKIFF_CERT_SHA256=<pin>)" | tee "$OUT_DIR/03-sp14-cross-device.txt"
fi

echo "=== Done! Sanitized outputs collected in $OUT_DIR ==="
