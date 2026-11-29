# Builds the release program and the installer: installer\Flash Video Setup <version>.exe
# Needs NSIS (makensis.exe). It is found in the usual places, or pass -Makensis "C:\path\makensis.exe".
param([string]$Makensis = "")

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $Makensis) {
    $candidates = @(
        "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe",
        "$env:ProgramFiles\NSIS\makensis.exe",
        "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
    )
    $Makensis = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $Makensis) { $Makensis = (Get-Command makensis -ErrorAction SilentlyContinue).Source }
}
if (-not $Makensis) { throw "makensis.exe was not found. Install NSIS (https://nsis.sourceforge.io) or pass -Makensis." }

$version = (Select-String -Path "Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
cargo build --release -p fv-app
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$out = Join-Path $PSScriptRoot "Flash Video Setup $version.exe"
& $Makensis "/DVERSION=$version" "/DEXE=$root\target\release\flash-video.exe" "/DOUT=$out" (Join-Path $PSScriptRoot "flash-video.nsi")
if ($LASTEXITCODE -ne 0) { throw "makensis failed" }
Write-Host "Made $out"
