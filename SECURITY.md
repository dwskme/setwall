# Security & Code Signing Policy

## Reporting a Vulnerability

Please report security issues privately via [GitHub Security Advisories](https://github.com/dwskme/setwall/security/advisories/new) instead of opening a public issue.

## Code Signing Policy

- Official release binaries are built exclusively via GitHub Actions (`.github/workflows/release.yml`) from signed/annotated `v*` tags in `dwskme/setwall`.
- Every release artifact includes a `.sha256` checksum file for integrity verification.
- Windows code signing (once approved): Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).
- Team roles: `dwskme` (author, reviewer, and release approver).
- Privacy: Setwall runs 100% locally and makes zero network requests.
