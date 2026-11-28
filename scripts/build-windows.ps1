<#
  Build FRISTY OS on Windows 11 x64 (official build: MSVC toolchain, NSIS installer
  with the offline WebView2 runtime embedded, so the installer needs no internet).

  Prerequisites (one time):
    winget install Rustlang.Rustup
    winget install OpenJS.NodeJS.LTS
    winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
  Usage:  powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1
#>
$ErrorActionPreference = "Stop"
$Root = Resolve-Path "$PSScriptRoot\.."
$Target = "x86_64-pc-windows-msvc"
Set-Location $Root

foreach ($tool in "cargo", "rustup", "node", "npm") {
  if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { throw "$tool not found - see prerequisites at the top of this script" }
}
rustup target add $Target | Out-Null

Write-Host "==> Unit tests (core logic)" -ForegroundColor Cyan
cargo test -p fristy-core
Write-Host "==> Windows integration tests (read-only)" -ForegroundColor Cyan
cargo test -p fristy-win --target $Target

Write-Host "==> Watchdog" -ForegroundColor Cyan
cargo build --release -p fristy-watchdog --target $Target
New-Item -ItemType Directory -Force "apps\desktop\src-tauri\binaries" | Out-Null
Copy-Item "target\$Target\release\FristyWatchdog.exe" "apps\desktop\src-tauri\binaries\FristyWatchdog-$Target.exe" -Force

Write-Host "==> Frontend + app + installer" -ForegroundColor Cyan
Set-Location "apps\desktop"
npm ci --no-audit --no-fund
npm test
npx tauri build --target $Target
Set-Location $Root
$out = Get-ChildItem "target\$Target\release\bundle\nsis\*.exe" | Select-Object -First 1
Write-Host "Installer: $($out.FullName)" -ForegroundColor Green
Get-FileHash $out.FullName -Algorithm SHA256
