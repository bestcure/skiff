#!/usr/bin/env bash
set -euo pipefail

# Skiff M0 Wave 4 — Automated MacBook Verification Script
# Supports: --all (default), --spike <list>, --failed-only, --live-probe-only, --prereqs-only
# Uses shared CARGO_TARGET_DIR for incremental builds and non-overwriting timestamped output folders.
# Outputs stay OUTSIDE the repository by default; NEVER hardcodes personal hosts/IPs/codes.

MODE="all"
SPIKE_FILTERS=()
FROM_DIR=""
PREREQS_ONLY=0
DRY_RUN=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --prereqs-only)
      PREREQS_ONLY=1
      MODE="prereqs"
      shift
      ;;
    --all)
      MODE="all"
      shift
      ;;
    --spike)
      MODE="spike"
      if [ "$#" -lt 2 ]; then
        echo "ERROR: --spike requires a comma-separated list (e.g. --spike sp01,sp04,sp12)" >&2
        exit 2
      fi
      IFS=',' read -r -a _parts <<< "$2"
      for _p in ${_parts[@]+"${_parts[@]}"}; do
        [ -n "$_p" ] && SPIKE_FILTERS+=("$_p")
      done
      if [ "${#SPIKE_FILTERS[@]}" -eq 0 ]; then
        echo "ERROR: --spike requires at least one non-empty spike identifier" >&2
        exit 2
      fi
      shift 2
      ;;
    --failed-only)
      MODE="failed_only"
      shift
      ;;
    --from-dir)
      if [ "$#" -lt 2 ]; then
        echo "ERROR: --from-dir requires a path" >&2
        exit 2
      fi
      FROM_DIR="$2"
      shift 2
      ;;
    --live-probe-only)
      MODE="live_probe_only"
      shift
      ;;
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    -h|--help)
      cat <<'HELP'
Usage: run-macbook-wave4.sh [options]
  --all                 Run prerequisites check, all macOS spikes, and optional SP-14 live probe (default)
  --spike <list>        Run only specified spikes (comma-separated: sp01,sp02,sp04,sp05,sp08,sp09,sp12,sp13)
  --failed-only         Re-run only steps that failed in the latest previous run (or --from-dir <path>)
  --from-dir <path>     Previous output directory to read failed steps from when using --failed-only
  --live-probe-only     Run only the SP-14 pinned HTTPS cross-device probe against Windows Host
  --prereqs-only        Run only read-only tool/arch/environment checks
  --dry-run             Print selected steps without running builds/tests (no overwrite)
HELP
      exit 0
      ;;
    *)
      echo "ERROR: unknown option: $1 (use --help)" >&2
      exit 2
      ;;
  esac
done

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
OUT_BASE="$(to_host_path "${OUT_BASE:-${TMPDIR:-/tmp}/skiff-wave4-macbook-results}")"
RUN_ID="$(date -u +%Y%m%dT%H%M%SZ)-$$"
EXPLICIT_OUT_DIR=0
if [ -n "${OUT_DIR:-}" ]; then
  EXPLICIT_OUT_DIR=1
  OUT_DIR="$(to_host_path "$OUT_DIR")"
  if [ -d "$OUT_DIR" ] && [ -n "$(ls -A "$OUT_DIR" 2>/dev/null || true)" ]; then
    OUT_DIR="$OUT_DIR/run-$RUN_ID"
  fi
else
  OUT_DIR="$OUT_BASE/run-$RUN_ID"
fi
TEMP_STAGE="$(to_host_path "${TMPDIR:-/tmp}/skiff-wave4-run-$$")"
SHARED_CARGO_TARGET="$(to_host_path "${SKIFF_CARGO_TARGET_DIR:-${CARGO_TARGET_DIR:-${TMPDIR:-/tmp}/skiff-mac-cargo-target}}")"
export CARGO_TARGET_DIR="$SHARED_CARGO_TARGET"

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

mkdir -p "$OUT_BASE" "$OUT_DIR" "$TEMP_STAGE" "$CARGO_TARGET_DIR"
if [ "$EXPLICIT_OUT_DIR" -eq 0 ] && [ "$PREREQS_ONLY" -eq 0 ] && [ "$DRY_RUN" -eq 0 ] && [ "$MODE" != "live_probe_only" ]; then
  printf '%s\n' "$OUT_DIR" > "$OUT_BASE/latest.txt"
fi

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
  local was_errexit=0
  case $- in *e*) was_errexit=1 ;; esac
  set +e
  (cd "$wd" && "$@") >"$TEMP_STAGE/${name}.raw.log" 2>&1
  local cmd_rc=$?
  [ "$was_errexit" -eq 1 ] && set -e

  if ! sanitize_stream --fail-on-empty < "$TEMP_STAGE/${name}.raw.log" > "$OUT_DIR/${name}.log"; then
    echo "ERROR: log collection failed or produced empty output for $name (cmd_rc=$cmd_rc)" >&2
    echo "RESULT=$name LOG_COLLECTION_FAILED failure_kind=ENV_FAIL exit=$cmd_rc" >> "$OUT_DIR/02-matrix.txt"
    return 1
  fi

  local metrics
  metrics="$(python3 - "$OUT_DIR/${name}.log" "$cmd_rc" <<'PY'
import re, sys
text = open(sys.argv[1], encoding="utf-8", errors="replace").read()
rc = int(sys.argv[2])
passed = sum(int(m) for m in re.findall(r"(\d+)\s+passed;", text))
failed = sum(int(m) for m in re.findall(r"(\d+)\s+failed;", text))
ignored = sum(int(m) for m in re.findall(r"(\d+)\s+ignored;", text))
if rc == 0:
    kind = "NONE"
elif any(tok in text for tok in ["ERR_PNPM_IGNORED_BUILDS", "MISSING_TOOL=", "command not found", "No such file or directory", "ERR_PNPM_FETCH"]):
    kind = "ENV_FAIL"
elif "Running " in text or "test result: FAILED" in text or "panicked at" in text:
    kind = "TEST_FAIL"
elif any(tok in text for tok in ["error[E", "could not compile", "error TS", "Build failed", "linker `cc` failed", "unresolved import"]):
    kind = "COMPILE_FAIL"
else:
    kind = "TEST_FAIL"
print(f"passed={passed} failed={failed} skipped={ignored} failure_kind={kind}")
PY
)"

  if [ "$cmd_rc" -eq 0 ]; then
    echo "RESULT=$name PASS $metrics" >> "$OUT_DIR/02-matrix.txt"
  else
    echo "RESULT=$name FAIL exit=$cmd_rc $metrics" >> "$OUT_DIR/02-matrix.txt"
  fi
  return "$cmd_rc"
}

echo "=== 1. Prerequisite, Architecture & Candidate SHA Check (Read-Only) ==="
RAW_ARCH="$(uname -m 2>/dev/null || echo unknown)"
case "$RAW_ARCH" in
  arm64|aarch64) ARCH_CLASS="Apple Silicon ($RAW_ARCH)" ;;
  x86_64|amd64) ARCH_CLASS="Intel ($RAW_ARCH)" ;;
  *) ARCH_CLASS="Other ($RAW_ARCH)" ;;
esac

resolve_branch_sha() {
  local branch="$1"
  local local_sha=""
  local remote_sha=""
  if git -C "$REPO_ROOT" rev-parse --verify "refs/heads/$branch" >/dev/null 2>&1; then
    local_sha="$(git -C "$REPO_ROOT" rev-parse "refs/heads/$branch")"
  fi
  if git -C "$REPO_ROOT" rev-parse --verify "refs/remotes/origin/$branch" >/dev/null 2>&1; then
    remote_sha="$(git -C "$REPO_ROOT" rev-parse "refs/remotes/origin/$branch")"
  fi
  if [ -n "$local_sha" ] && [ -n "$remote_sha" ]; then
    if [ "$local_sha" != "$remote_sha" ] && git -C "$REPO_ROOT" merge-base --is-ancestor "$local_sha" "$remote_sha" >/dev/null 2>&1; then
      echo "$remote_sha"
    else
      echo "$local_sha"
    fi
  elif [ -n "$remote_sha" ]; then
    echo "$remote_sha"
  elif [ -n "$local_sha" ]; then
    echo "$local_sha"
  else
    echo "MISSING"
  fi
}

SHA_W1="$(resolve_branch_sha "spike/m0-wave1")"
SHA_W2="$(resolve_branch_sha "spike/m0-wave2")"
SHA_W3="$(resolve_branch_sha "spike/m0-wave3")"
SHA_W4="$(git -C "$REPO_ROOT" rev-parse HEAD 2>/dev/null || echo UNKNOWN)"

MISSING_TOOLS=()
: > "$TEMP_STAGE/00-prereqs.raw"
{
  echo "timestamp_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "sw_vers=$(sw_vers -productVersion 2>/dev/null || echo non-macos)"
  echo "arch=$RAW_ARCH"
  echo "arch_class=$ARCH_CLASS"
  echo "mode=$MODE"
  echo "candidate_sha_wave1=$SHA_W1"
  echo "candidate_sha_wave2=$SHA_W2"
  echo "candidate_sha_wave3=$SHA_W3"
  echo "candidate_sha_wave4=$SHA_W4"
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

python3 - "$OUT_DIR/00-summary.json" "$RAW_ARCH" "$ARCH_CLASS" "${MISSING_TOOLS[*]:-}" "$MODE" "$SHA_W1" "$SHA_W2" "$SHA_W3" "$SHA_W4" <<'PY'
import json, sys
out_path, arch, arch_class, missing_str, mode, sha1, sha2, sha3, sha4 = sys.argv[1:10]
data = {
    "prereqs_collected": True,
    "mode": mode,
    "arch": arch,
    "arch_class": arch_class,
    "missing_tools": [x for x in missing_str.split(" ") if x],
    "candidate_shas": {
        "spike/m0-wave1": sha1,
        "spike/m0-wave2": sha2,
        "spike/m0-wave3": sha3,
        "spike/m0-wave4": sha4,
    },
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

canonical_step_name() {
  local raw
  raw="$(printf '%s' "$1" | tr '[:upper:]' '[:lower:]')"
  case "$raw" in
    sp01|sp-01|sp01-posix) echo "sp01-posix" ;;
    sp02|sp-02|sp02-tauri-build) echo "sp02-tauri-build" ;;
    sp04|sp-04|sp04-pty-posix) echo "sp04-pty-posix" ;;
    sp05|sp-05|sp05-sqlite-posix) echo "sp05-sqlite-posix" ;;
    sp08|sp-08|sp08-security-posix) echo "sp08-security-posix" ;;
    sp09|sp-09|sp09-webview-build) echo "sp09-webview-build" ;;
    sp12|sp-12|sp12-perf-bench) echo "sp12-perf-bench" ;;
    sp13|sp-13|sp13-recovery-posix) echo "sp13-recovery-posix" ;;
    *)
      echo "ERROR: unknown spike identifier '$1' (expected sp01,sp02,sp04,sp05,sp08,sp09,sp12,sp13)" >&2
      return 2
      ;;
  esac
}

SELECTED_STEPS=()
if [ "$MODE" = "spike" ]; then
  for item in ${SPIKE_FILTERS[@]+"${SPIKE_FILTERS[@]}"}; do
    norm="$(canonical_step_name "$item")" || exit $?
    SELECTED_STEPS+=("$norm")
  done
elif [ "$MODE" = "failed_only" ]; then
  PREV_DIR="$FROM_DIR"
  if [ -z "$PREV_DIR" ] && [ -f "$OUT_BASE/latest.txt" ]; then
    # Note: we just wrote OUT_DIR into latest.txt above only for *new* runs unless we look for previous non-empty matrix!
    PREV_DIR=""
  fi
  PREV_MATRIX="$(python3 - "$OUT_BASE" "$OUT_DIR" "$FROM_DIR" <<'PY'
import glob, os, sys
base, cur, explicit = sys.argv[1:4]
if explicit:
    p = os.path.join(explicit, "02-matrix.txt")
    print(p if os.path.isfile(p) else "")
    sys.exit(0)
candidates = sorted(
    glob.glob(os.path.join(base, "run-*", "02-matrix.txt")) + [os.path.join(base, "02-matrix.txt")],
    key=lambda x: os.path.getmtime(x) if os.path.exists(x) else 0,
    reverse=True,
)
for c in candidates:
    if os.path.abspath(os.path.dirname(c)) != os.path.abspath(cur) and os.path.getsize(c) > 0:
        print(c)
        sys.exit(0)
print("")
PY
)"
  if [ -z "$PREV_MATRIX" ]; then
    echo "ERROR: --failed-only found no previous 02-matrix.txt. Pass --from-dir <prev-out-dir> or run --spike sp01,sp02,sp04,sp05,sp09,sp12,sp13." >&2
    exit 2
  fi
  echo "Reading failed steps from: $PREV_MATRIX"
  while IFS= read -r line; do
    case "$line" in
      RESULT=*\ FAIL\ *|RESULT=*\ LOG_COLLECTION_FAILED*|RESULT=*\ SKIPPED\ *failure_kind=ENV_FAIL*)
        step_tok="${line#RESULT=}"
        step_tok="${step_tok%% *}"
        SELECTED_STEPS+=("$step_tok")
        ;;
    esac
  done < "$PREV_MATRIX"
  if [ "${#SELECTED_STEPS[@]}" -eq 0 ]; then
    echo "=== --failed-only: 0 failed steps found in previous run; nothing to rerun ==="
    echo "NO_FAILED_STEPS_IN_PREVIOUS_RUN" > "$OUT_DIR/02-matrix.txt"
    exit 0
  fi
elif [ "$MODE" = "all" ]; then
  SELECTED_STEPS=("sp01-posix" "sp02-tauri-build" "sp04-pty-posix" "sp05-sqlite-posix" "sp08-security-posix" "sp09-webview-build" "sp12-perf-bench" "sp13-recovery-posix")
fi

should_run_step() {
  local target="$1"
  local s
  for s in ${SELECTED_STEPS[@]+"${SELECTED_STEPS[@]}"}; do
    if [ "$s" = "$target" ]; then
      return 0
    fi
  done
  return 1
}

resolve_sha_tree() {
  local sha="$1"
  local dest="$2"
  if [ -n "$sha" ] && [ "$sha" != "MISSING" ]; then
    if git -C "$REPO_ROOT" worktree add --detach "$dest" "$sha" >/dev/null 2>&1; then
      local actual
      actual="$(git -C "$dest" rev-parse HEAD 2>/dev/null || echo "")"
      if [ "$actual" = "$sha" ]; then
        echo "$dest"
        return 0
      fi
    fi
  fi
  echo ""
}

: > "$OUT_DIR/02-matrix.txt"
STEP_FAILS=0

if [ "$MODE" != "live_probe_only" ] && [ "$DRY_RUN" -eq 0 ]; then
  if should_run_step "sp01-posix" || should_run_step "sp02-tauri-build" || should_run_step "sp05-sqlite-posix"; then
    WT_W1="$(resolve_sha_tree "$SHA_W1" "$TEMP_STAGE/wt-wave1")"
  fi
  if should_run_step "sp04-pty-posix" || should_run_step "sp08-security-posix" || should_run_step "sp09-webview-build"; then
    WT_W2="$(resolve_sha_tree "$SHA_W2" "$TEMP_STAGE/wt-wave2")"
  fi
  if should_run_step "sp12-perf-bench" || should_run_step "sp13-recovery-posix"; then
    WT_W3="$(resolve_sha_tree "$SHA_W3" "$TEMP_STAGE/wt-wave3")"
  fi
fi

run_spike_step() {
  local name="$1"
  local wd="$2"
  shift 2
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "--- Running $name (dry-run) ---"
    echo "RESULT=$name DRY_RUN" >> "$OUT_DIR/02-matrix.txt"
    return 0
  fi
  if ! run_logged "$name" "$wd" "$@"; then
    STEP_FAILS=$((STEP_FAILS + 1))
  fi
}

echo "=== 3. Sequential macOS Spike Tests (CARGO_TARGET_DIR=$CARGO_TARGET_DIR) ==="
if should_run_step "sp01-posix"; then
  if [ "$DRY_RUN" -eq 1 ] || { [ -n "$WT_W1" ] && [ -f "$WT_W1/spikes/m0/SP-01/Cargo.toml" ]; }; then
    run_spike_step "sp01-posix" "${WT_W1:-$REPO_ROOT}" cargo test --release --manifest-path "spikes/m0/SP-01/Cargo.toml"
  else
    echo "RESULT=sp01-posix SKIPPED failure_kind=ENV_FAIL reason=MISSING_BRANCH_WORKTREE:spike/m0-wave1" >> "$OUT_DIR/02-matrix.txt"
    STEP_FAILS=$((STEP_FAILS + 1))
  fi
fi

if should_run_step "sp02-tauri-build"; then
  if [ "$DRY_RUN" -eq 1 ] || { [ -n "$WT_W1" ] && [ -f "$WT_W1/spikes/m0/SP-02/src-tauri/Cargo.toml" ]; }; then
    run_spike_step "sp02-tauri-build" "${WT_W1:-$REPO_ROOT}" bash -c 'pnpm --dir spikes/m0/SP-02 install --frozen-lockfile && pnpm --dir spikes/m0/SP-02 build && cargo build --release --locked --features custom-protocol --manifest-path spikes/m0/SP-02/src-tauri/Cargo.toml'
  else
    echo "RESULT=sp02-tauri-build SKIPPED failure_kind=ENV_FAIL reason=MISSING_BRANCH_WORKTREE:spike/m0-wave1" >> "$OUT_DIR/02-matrix.txt"
    STEP_FAILS=$((STEP_FAILS + 1))
  fi
fi

if should_run_step "sp04-pty-posix"; then
  if [ "$DRY_RUN" -eq 1 ] || { [ -n "$WT_W2" ] && [ -f "$WT_W2/spikes/m0/SP-04/pty-host/Cargo.toml" ]; }; then
    run_spike_step "sp04-pty-posix" "${WT_W2:-$REPO_ROOT}" cargo test --release --manifest-path "spikes/m0/SP-04/pty-host/Cargo.toml"
  else
    echo "RESULT=sp04-pty-posix SKIPPED failure_kind=ENV_FAIL reason=MISSING_BRANCH_WORKTREE:spike/m0-wave2" >> "$OUT_DIR/02-matrix.txt"
    STEP_FAILS=$((STEP_FAILS + 1))
  fi
fi

if should_run_step "sp05-sqlite-posix"; then
  if [ "$DRY_RUN" -eq 1 ] || { [ -n "$WT_W1" ] && [ -f "$WT_W1/spikes/m0/SP-05/Cargo.toml" ]; }; then
    run_spike_step "sp05-sqlite-posix" "${WT_W1:-$REPO_ROOT}" cargo test --release --manifest-path "spikes/m0/SP-05/Cargo.toml"
  else
    echo "RESULT=sp05-sqlite-posix SKIPPED failure_kind=ENV_FAIL reason=MISSING_BRANCH_WORKTREE:spike/m0-wave1" >> "$OUT_DIR/02-matrix.txt"
    STEP_FAILS=$((STEP_FAILS + 1))
  fi
fi

if should_run_step "sp08-security-posix"; then
  if [ "$DRY_RUN" -eq 1 ] || { [ -n "$WT_W2" ] && [ -f "$WT_W2/spikes/m0/SP-08/Cargo.toml" ]; }; then
    run_spike_step "sp08-security-posix" "${WT_W2:-$REPO_ROOT}" cargo test --release --manifest-path "spikes/m0/SP-08/Cargo.toml"
  else
    echo "RESULT=sp08-security-posix SKIPPED failure_kind=ENV_FAIL reason=MISSING_BRANCH_WORKTREE:spike/m0-wave2" >> "$OUT_DIR/02-matrix.txt"
    STEP_FAILS=$((STEP_FAILS + 1))
  fi
fi

if should_run_step "sp09-webview-build"; then
  if [ "$DRY_RUN" -eq 1 ] || { [ -n "$WT_W2" ] && [ -f "$WT_W2/spikes/m0/SP-09/src-tauri/Cargo.toml" ]; }; then
    run_spike_step "sp09-webview-build" "${WT_W2:-$REPO_ROOT}" bash -c 'pnpm --dir spikes/m0/SP-09 install --frozen-lockfile && pnpm --dir spikes/m0/SP-09 build && cargo build --release --features custom-protocol --manifest-path spikes/m0/SP-09/src-tauri/Cargo.toml'
  else
    echo "RESULT=sp09-webview-build SKIPPED failure_kind=ENV_FAIL reason=MISSING_BRANCH_WORKTREE:spike/m0-wave2" >> "$OUT_DIR/02-matrix.txt"
    STEP_FAILS=$((STEP_FAILS + 1))
  fi
fi

if should_run_step "sp12-perf-bench"; then
  if [ "$DRY_RUN" -eq 1 ] || { [ -n "$WT_W3" ] && [ -f "$WT_W3/spikes/m0/SP-12/Cargo.toml" ]; }; then
    run_spike_step "sp12-perf-bench" "${WT_W3:-$REPO_ROOT}" cargo run --release --manifest-path "spikes/m0/SP-12/Cargo.toml" -- --soak-secs 10
  else
    echo "RESULT=sp12-perf-bench SKIPPED failure_kind=ENV_FAIL reason=MISSING_BRANCH_WORKTREE:spike/m0-wave3" >> "$OUT_DIR/02-matrix.txt"
    STEP_FAILS=$((STEP_FAILS + 1))
  fi
fi

if should_run_step "sp13-recovery-posix"; then
  if [ "$DRY_RUN" -eq 1 ] || { [ -n "$WT_W3" ] && [ -f "$WT_W3/spikes/m0/SP-13/Cargo.toml" ]; }; then
    echo "NOTE=sp13-recovery-posix is an independent POSIX compile/test probe only (CLD-W3R6-001 open; SP-13 restore excluded from SP-14 runtime integration)" >> "$OUT_DIR/02-matrix.txt"
    run_spike_step "sp13-recovery-posix" "${WT_W3:-$REPO_ROOT}" cargo test --release --manifest-path "spikes/m0/SP-13/Cargo.toml" -- --nocapture
  else
    echo "RESULT=sp13-recovery-posix SKIPPED failure_kind=ENV_FAIL reason=MISSING_BRANCH_WORKTREE:spike/m0-wave3" >> "$OUT_DIR/02-matrix.txt"
    STEP_FAILS=$((STEP_FAILS + 1))
  fi
fi

python3 - "$OUT_DIR/02-matrix.txt" "$OUT_DIR/02-matrix.json" "$SHA_W1" "$SHA_W2" "$SHA_W3" "$SHA_W4" "$MODE" <<'PY'
import json, sys
matrix_txt, matrix_json, s1, s2, s3, s4, mode = sys.argv[1:8]
rows = []
for line in open(matrix_txt, encoding="utf-8"):
    line = line.strip()
    if not line.startswith("RESULT="):
        continue
    parts = line.split()
    step = parts[0].split("=", 1)[1]
    status = parts[1] if len(parts) > 1 else "UNKNOWN"
    kv = {}
    for p in parts[2:]:
        if "=" in p:
            k, v = p.split("=", 1)
            kv[k] = v
    rows.append({
        "step": step,
        "status": status,
        "passed": int(kv.get("passed", 0)),
        "failed": int(kv.get("failed", 0)),
        "skipped": int(kv.get("skipped", 0)),
        "failure_kind": kv.get("failure_kind", "NONE"),
        "exit": int(kv["exit"]) if "exit" in kv and kv["exit"].isdigit() else None,
    })
with open(matrix_json, "w", encoding="utf-8") as f:
    json.dump({
        "mode": mode,
        "candidate_shas": {"wave1": s1, "wave2": s2, "wave3": s3, "wave4": s4},
        "steps": rows,
    }, f, indent=2)
PY

if [ "$MODE" = "all" ] || [ "$MODE" = "live_probe_only" ]; then
  echo "=== 4. Optional Live SP-14 Client Probe Against Windows Host (Single Pinned HTTPS Keep-Alive Socket) ==="
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "DRY_RUN_SKIPPED_LIVE_PROBE" | tee "$OUT_DIR/03-sp14-cross-device.txt"
  elif [ -n "$HOST_URL" ] && [ -n "$PAIR_CODE" ] && [ -n "$CERT_SHA256" ]; then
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
fi

echo "=== Done! Sanitized outputs stored outside repo in $OUT_DIR (failed_steps=$STEP_FAILS) ==="
if [ "$STEP_FAILS" -gt 0 ]; then
  exit 1
fi
