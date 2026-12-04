# Third-Party Notices

Mobile Mirror is licensed under the GNU General Public License v3.0 or later ([LICENSE](LICENSE)). The components below come from other projects and keep their own licenses. Each of these licenses can be combined with GPL-3.0-or-later code in one program. Full license texts are in [LICENSES/](LICENSES/).

## Components

| Component | Used for | License | Upstream |
| --- | --- | --- | --- |
| scrcpy server code (adapted into `server/`) | Android server (`server.jar`) | Apache-2.0 | https://github.com/Genymobile/scrcpy |
| FFmpeg: libavcodec, libavformat, libavutil, libswresample | Video decoding and MP4 writing (shared libraries in `client/lib/` and the installers) | LGPL-2.1-or-later | https://ffmpeg.org |
| SDL3 | Window, rendering, and audio (`SDL3.dll`) | zlib | https://libsdl.org |
| Android platform-tools: `adb`, `AdbWinApi.dll`, `AdbWinUsbApi.dll` | Device connection, bundled in the installers | Apache-2.0 | https://developer.android.com/tools/releases/platform-tools |
| rust-airplay 0.3.2 | AirPlay receiver (`client/src/airplay.rs`) | GPL-3.0-or-later | https://crates.io/crates/rust-airplay |
| nusb 0.2.9 | iPhone and iPad USB access | Apache-2.0 OR MIT | https://crates.io/crates/nusb |
| ab_glyph 0.2.32 | Text rendering | Apache-2.0 | https://crates.io/crates/ab_glyph |
| tokio 1.54.1 | Async runtime | MIT | https://crates.io/crates/tokio |
| rand 0.8.8 | Random numbers | MIT OR Apache-2.0 | https://crates.io/crates/rand |

Only direct Rust dependencies are listed. All dependencies, with exact versions, are in `client/Cargo.lock`.

## Points to confirm

- **scrcpy:** the server's file names and structure match scrcpy's server source, which is Apache-2.0. Maintainers need to confirm which files were adapted from scrcpy and add the notices that Apache-2.0 requires for modified files.
- **FFmpeg DLLs:** the build configuration embedded in the DLLs has no GPL-only options (no `--enable-gpl`, `--enable-nonfree`, or `--enable-version3`), so they appear to be LGPL-2.1-or-later builds. Maintainers should record the exact FFmpeg version and where the prebuilt DLLs came from.

## Earlier releases

Version 1.1.1 was published under the MIT License for Mobile Mirror's own code. That text is kept in [LICENSES/MIT.txt](LICENSES/MIT.txt). Version 1.1.1 also contained rust-airplay, which is GPL-3.0-or-later, so its binaries are subject to GPL-3.0-or-later terms as well.
