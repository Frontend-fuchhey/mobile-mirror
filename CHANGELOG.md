# Changelog

All notable changes to Mobile Mirror. Dates come from the release tags.

## Unreleased

- Fixed: the Windows app reported version 1.1.0 and the MIT License in its file properties.

## 1.1.3

- Fixed: crash on startup on Ubuntu 22.04 (FFmpeg 4.4) without an NVIDIA driver.
- Fixed: recordings on macOS and Linux are named with the date and time.

## 1.1.2

- Fixed: on macOS older than 26 the app did nothing when opened, because the bundled SDL3 and FFmpeg required macOS 26. Both are now built for macOS 11 and newer.
- Added: a DMG for Intel Macs.
- Fixed: the Linux packages required a very new glibc. They are now built on Ubuntu 22.04. The .deb also installs a USB rule for iPhone and a fallback font.
- Fixed: mirroring that froze until you disconnected and reconnected. The server now sends a heartbeat, the client detects a dead stream within about 5 seconds and reconnects by itself (with a Cancel button, giving up after 15 seconds), and a stuck decoder is restarted. Display changes that only switch the layer stack, or make the display briefly unavailable, are handled.
- Fixed: iOS USB and AirPlay sessions could hang on Stop or quit.
- Fixed: Android audio never played through the computer speakers; queued audio is now capped so it cannot drift.
- Changed: without NVIDIA decoding, the Auto preset uses up to 1920px at 12 Mbps (a bitrate you picked yourself is kept).
- UI: stalled-stream notice and real FPS, toasts in the mirroring toolbar, delete confirmation, recordings paging by wheel and keys, pointer cursor, faster Recordings tab.
- Shortcuts: `Esc` no longer quits and bare `Q` was removed; use `Ctrl+Q`/`Cmd+Q` (`Cmd+W` and `Ctrl+Cmd+F` on macOS).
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
