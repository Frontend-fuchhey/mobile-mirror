# Code Signing Policy

This policy describes how Mobile Mirror's Windows installer is built, signed, and released.

**Current status:** Releases are not yet signed with a certificate that Windows trusts. The project is applying to the SignPath Foundation free code-signing program for open-source projects. Until that application is approved and set up, the Windows installer is unsigned, and Windows may show a SmartScreen warning.

## Project

- Name: Mobile Mirror
- Source: https://github.com/Frontend-fuchhey/mobile-mirror
- License: GPL-3.0-or-later ([LICENSE](LICENSE)). Bundled third-party components are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- Privacy: [PRIVACY.md](PRIVACY.md)
- Security reports: [SECURITY.md](SECURITY.md)

## Team and roles

- The team that signs releases is the team that maintains this repository, its source code, and its build scripts.
- **Maintainers:** [FILL IN: names and GitHub usernames of each maintainer]
- Every maintainer with release access must use multi-factor authentication on GitHub and on SignPath.
- Changes from people who are not maintainers are reviewed by a maintainer before they are merged (see [CONTRIBUTING.md](CONTRIBUTING.md)).

## What is signed

- Only `MobileMirror-Setup.exe`, the Windows installer that GitHub Actions builds from this repository's source code for a version tag (`v*`). The build is defined in [.github/workflows/release.yml](.github/workflows/release.yml).
- Bundled third-party files are included as they are and are not signed separately by this project. They are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Release process

1. A maintainer creates a version tag (`v*`) on the main branch.
2. GitHub Actions builds the installer from source. No pre-built binaries are submitted.
3. The unsigned installer is sent to SignPath from the release workflow.
4. A maintainer approves the signing request in SignPath. Every release needs this approval.
5. The signed installer, `SHA256SUMS.txt`, and the release notes are published on the GitHub release page.

## Credit

When signing is active, the home page and the release pages carry this line: "Free code signing provided by SignPath.io, certificate by SignPath Foundation". The release workflow adds it to the release notes when the SignPath secrets are set.

## Reporting

If you believe a signed file is malicious or was signed incorrectly, follow [SECURITY.md](SECURITY.md).
