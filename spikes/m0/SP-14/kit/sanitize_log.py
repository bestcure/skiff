#!/usr/bin/env python3
"""Standalone UTF-8 log sanitizer for Skiff Wave 4 MacBook collector.

Reads log text exclusively from stdin (never colliding with heredoc script sources),
applies boundary-safe longest-first literal path and sensitive network redactions,
and fails closed if --fail-on-empty receives empty/whitespace-only input.
"""

import argparse
import re
import sys


def sanitize_text(data: str, home_dir: str = "", repo_root: str = "", user_name: str = "", host_name: str = "") -> str:
    literal_pairs = [
        (repo_root, "<REPO_ROOT>"),
        (home_dir, "<MAC_USER_HOME>"),
    ]
    for val, repl in sorted(literal_pairs, key=lambda x: len(x[0]), reverse=True):
        if val:
            pattern = re.escape(val) + r"(?=$|[/\\:\s\"',;)\]}])"
            data = re.sub(pattern, repl, data)

    for val, repl in [(host_name, "<MAC_HOSTNAME>"), (user_name, "<MAC_USER>")]:
        if val and len(val) >= 3:
            data = re.sub(r"\b" + re.escape(val) + r"\b", repl, data)

    # Tailnet hostnames, CGNAT 100.64.0.0/10, RFC1918 LAN IPv4 (digit-boundary safe), full ULA fc00::/7 + link-local fe80::
    data = re.sub(r"\b[A-Za-z0-9.-]+\.ts\.net\b", "<TAILNET_HOST>", data)
    data = re.sub(r"(?<![\d.])100\.(?:6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.\d{1,3}\.\d{1,3}(?![\d.])", "<TAILNET_IP>", data)
    data = re.sub(r"(?<![\d.])192\.168\.\d{1,3}\.\d{1,3}(?![\d.])", "<LAN_IP>", data)
    data = re.sub(r"(?<![\d.])10\.\d{1,3}\.\d{1,3}\.\d{1,3}(?![\d.])", "<LAN_IP>", data)
    data = re.sub(r"(?<![\d.])172\.(?:1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3}(?![\d.])", "<LAN_IP>", data)
    data = re.sub(r"(?i)(?<![0-9a-f:])(?:f[cd][0-9a-f]{2}|fe80):[0-9a-f:]{2,}(?![0-9a-f:])", "<IPV6_PRIVATE>", data)
    data = re.sub(r"(?:/private)?/var/folders/[^\s\"']+|<MAC_USER_HOME>/Library/[^\s\"']+", "<MAC_TMP_PATH>", data)
    return data


def main() -> int:
    if hasattr(sys.stdin, "reconfigure"):
        sys.stdin.reconfigure(encoding="utf-8", errors="replace")
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")

    parser = argparse.ArgumentParser()
    parser.add_argument("--home", default="")
    parser.add_argument("--repo-root", default="")
    parser.add_argument("--user", default="")
    parser.add_argument("--host", default="")
    parser.add_argument("--fail-on-empty", action="store_true")
    args = parser.parse_args()

    raw = sys.stdin.read()
    if args.fail_on_empty and not raw.strip():
        sys.stderr.write("ERROR: sanitize_log received empty log stream\n")
        return 2

    sys.stdout.write(sanitize_text(raw, args.home, args.repo_root, args.user, args.host))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
