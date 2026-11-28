#!/usr/bin/env bash
# Cross-compile FRISTY OS for Windows 11 x64 from Linux and build the NSIS installer.
# The cross build uses WebView2 "downloadBootstrapper" (Windows 11 ships WebView2);
# the official Windows build (scripts/build-windows.ps1, CI) embeds the offline runtime.
# Requirements: rustup target x86_64-pc-windows-gnu, mingw-w64, nsis, node 20+.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET=x86_64-pc-windows-gnu
cd "$ROOT"
cargo build --release -p fristy-watchdog --target $TARGET
cp "target/$TARGET/release/FristyWatchdog.exe" "apps/desktop/src-tauri/binaries/FristyWatchdog-$TARGET.exe"
# The GNU target loads WebView2Loader.dll dynamically; ship it next to FristyOS.exe.
DLL=$(find "$HOME/.cargo/registry/src" -path "*webview2-com-sys-*/x64/WebView2Loader.dll" | sort | tail -1)
cp "$DLL" apps/desktop/src-tauri/binaries/WebView2Loader.dll
cd apps/desktop
npm ci --no-audit --no-fund
npx tauri build --target $TARGET --config src-tauri/tauri.cross.conf.json
ls -la "$ROOT/target/$TARGET/release/bundle/nsis/"
