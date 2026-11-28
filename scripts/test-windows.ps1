<#
  Test FRISTY OS on this Windows 11 PC.
  1) Read-only self test of the installed (or built) app.
  2) Prints the manual test checklist location.
  Nothing in this script changes Windows settings.
#>
$ErrorActionPreference = "Stop"
$exe = @("$env:LOCALAPPDATA\FRISTY OS\FristyOS.exe", "$PSScriptRoot\..\target\x86_64-pc-windows-msvc\release\FristyOS.exe", "$PSScriptRoot\..\target\x86_64-pc-windows-gnu\release\FristyOS.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $exe) { throw "FristyOS.exe not found. Install FRISTY OS or run scripts\build-windows.ps1 first." }
Write-Host "Running self test: $exe" -ForegroundColor Cyan
$p = Start-Process $exe -ArgumentList "--self-test" -Wait -PassThru
$report = "$env:LOCALAPPDATA\FRISTY\self-test.txt"
Get-Content $report
Write-Host "`nExit code: $($p.ExitCode)  (0 = all checks passed)"
Write-Host "Report saved to $report"
Write-Host "Next: follow docs\MANUAL_TEST_PLAN.md and record results in TEST_RESULTS.md" -ForegroundColor Yellow
