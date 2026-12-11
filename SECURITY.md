# Security Policy

## Project Stage & Current Support Status
Skiff is currently in **M0 Technical Validation (Pre-alpha / Research & Development)**. No production releases (`v0.x` / `v1.x`) have been shipped yet, and technical spike crates under `spikes/m0/` are **experimental proof-of-concept prototypes**, not hardened production runtimes.

| Version / Branch | Supported for Security Fixes |
|---|---|
| `M0` Spikes (`main`, `develop`, `spike/*`) | Best-effort fix during M0 validation |
| Future `0.x` Alpha/Beta/Stable | Will be tracked upon release |

## Reporting a Vulnerability
**Do NOT report security vulnerabilities through public GitHub Issues, Discussions, or Pull Requests.**

- **Preferred Channel**: Submit a private vulnerability report using **GitHub Security Advisories** (**Security -> Report a vulnerability** in this repository once public). *(No personal or corporate email address is published during M0.)*
- **What to Include**:
  - Affected component/spike path and commit SHA
  - Clear reproduction steps using **disposable synthetic fixtures**
  - Observed security boundary bypass or impact

## Prohibited Submissions (Privacy & Credential Hygiene)
When filing any issue, PR, or security report, **NEVER** include:
- Real API keys, OAuth tokens, SSH private keys, or session files
- Personal/corporate email addresses, OS usernames, or Tailnet hostnames/IPs
- Unsanitized CLI debug logs containing personal MCP servers, skills, plugins, or local filesystem paths

## Known M0 Security Limitations
- CLI adapter sandboxes (`SP-03`) are not uniform across vendors; unattended `Autonomous` execution must remain restricted unless wrapped in verified `L2`/`L3` OS isolation (`SP-08`).
- POSIX (`macOS`/`Linux`) runtime & persistence file locks (`SP-01`/`SP-05`) and `WKWebView`/Seatbelt checks remain unverified (`Blocked`) on non-Windows hosts during Windows-focused M0 spikes.
