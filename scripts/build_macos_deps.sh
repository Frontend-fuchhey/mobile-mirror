#!/usr/bin/env bash
# Builds SDL3 and FFmpeg (LGPL) for macOS 11+. Homebrew bottles only run on the
# builder's own macOS version, so the app silently failed to open on older Macs.
#
# Usage: build_macos_deps.sh <install-prefix>   (needs cmake; nasm on Intel)
set -euo pipefail

mkdir -p "${1:?usage: build_macos_deps.sh <install-prefix>}"
PREFIX="$(cd "$1" && pwd)"
export MACOSX_DEPLOYMENT_TARGET=11.0
WORK="$(mktemp -d)"
JOBS="$(sysctl -n hw.ncpu)"

git clone --depth 1 --branch release-3.2.8 https://github.com/libsdl-org/SDL.git "$WORK/sdl"
cmake -S "$WORK/sdl" -B "$WORK/sdl-build" \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_OSX_DEPLOYMENT_TARGET=11.0 \
  -DCMAKE_INSTALL_PREFIX="$PREFIX" \
  -DCMAKE_INSTALL_NAME_DIR=@loader_path \
  -DSDL_TEST_LIBRARY=OFF -DSDL_TESTS=OFF -DSDL_EXAMPLES=OFF
cmake --build "$WORK/sdl-build" --parallel "$JOBS"
cmake --install "$WORK/sdl-build"

git clone --depth 1 --branch n7.1.1 https://github.com/FFmpeg/FFmpeg.git "$WORK/ffmpeg"
cd "$WORK/ffmpeg"
./configure \
  --prefix="$PREFIX" --install-name-dir=@loader_path \
  --enable-shared --disable-static --disable-programs --disable-doc \
  --disable-autodetect --enable-videotoolbox \
  --disable-avdevice --disable-avfilter --disable-swscale \
  --extra-cflags=-mmacosx-version-min=11.0 --extra-ldflags=-mmacosx-version-min=11.0
make -j"$JOBS"
make install
