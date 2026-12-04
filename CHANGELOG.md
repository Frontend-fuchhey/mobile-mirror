# Changelog

All notable changes to Mobile Mirror. Dates come from the release tags.

## Unreleased

- License: Mobile Mirror is now licensed under GPL-3.0-or-later, because the desktop client includes rust-airplay (GPL-3.0-or-later). Version 1.1.1 was published under the MIT License, and that text is kept in LICENSES/MIT.txt.

- Documentation: README rewrite with architecture, quickstart, and CLI reference; dashboard screenshot and demo video.
- Trust documents: privacy, security, contributing, third-party notices, code signing policy, and this changelog.
- Release workflow: read-only default permissions, release notes with install and checksum steps, and no self-signed fallback (builds are unsigned until SignPath is set up).
- macOS: Apple silicon and Intel DMGs, with plain-text approval steps inside each DMG.

## 1.1.1 (2026-11-26)

- Added the MIT license, the SignPath code-signing pipeline, and cross-platform packaging improvements.
- Added a validated winget-pkgs manifest and an automated winget releaser, and updated the README.

## 1.1.0 (2026-11-25)

- Full iOS AirPlay and USB support, and the Windows, macOS, and Linux release pipeline.
- CI fixes: `gh release` commands, `server.jar` build order, the Linux SDL3 path, and macOS icon sizes.

## 1.0.0 (2026-11-25)

- Windows Inno Setup installer with bundled ADB, and the GitHub Releases workflow.
- Dashboard and mirror UI: F11 fullscreen, a minimize control, higher-contrast labels, and HiDPI text fixes.
- Documentation: setup, keyboard shortcuts, quality presets, audio routing, and ADB troubleshooting.
