#!/usr/bin/env bash
# Cross-compile FRISTY OS for Windows 11 x64 from Linux and build the NSIS installer.
# Requirements: rustup target x86_64-pc-windows-gnu, mingw-w64, nsis, node 20+.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET=x86_64-pc-windows-gnu
cd "$ROOT"
cargo build --release -p fristy-watchdog --target $TARGET
cp "target/$TARGET/release/FristyWatchdog.exe" "apps/desktop/src-tauri/binaries/FristyWatchdog-$TARGET.exe"
cd apps/desktop
npm ci --no-audit --no-fund
npx tauri build --target $TARGET
ls -la "$ROOT/target/$TARGET/release/bundle/nsis/"
