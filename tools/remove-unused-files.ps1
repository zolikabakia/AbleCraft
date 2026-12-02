# Removes the files AbleCraft's build no longer uses (docs/CRAFT-LIBS-REFACTOR.md, Phase 7):
#  - every folder in vendor/crates whose crate (name and version) is not in Cargo.lock, and
#  - soundcraft-dsp's five modules that nothing compiles any more.
# Run without -Apply it only lists them. With -Apply it asks once, then deletes them.
#   powershell -ExecutionPolicy Bypass -File tools\remove-unused-files.ps1 [-Apply]
param([switch]$Apply)
$ErrorActionPreference = 'Stop'
$app = Split-Path -Parent $PSScriptRoot
Set-Location $app

# name@version of every package Cargo.lock builds (for every system)
$locked = @{}
$name = $null
foreach ($line in Get-Content 'Cargo.lock') {
    if ($line -match '^name = "(.+)"$') { $name = $Matches[1] }
    elseif ($line -match '^version = "(.+)"$' -and $name) { $locked["$name@$($Matches[1])"] = $true; $name = $null }
}
if ($locked.Count -lt 300) { throw "Cargo.lock lists only $($locked.Count) packages; stopping to be safe." }

$unused = @()
foreach ($dir in Get-ChildItem 'vendor/crates' -Directory) {
    $toml = Join-Path $dir.FullName 'Cargo.toml'
    if (-not (Test-Path $toml)) { continue }
    $inPackage = $false; $n = $null; $v = $null
    foreach ($line in Get-Content $toml) {
        if ($line -match '^\[package\]') { $inPackage = $true; continue }
        if ($line -match '^\[') { if ($inPackage) { break } else { continue } }
        if ($inPackage -and -not $n -and $line -match '^name = "(.+)"') { $n = $Matches[1] }
        if ($inPackage -and -not $v -and $line -match '^version = "(.+)"') { $v = $Matches[1] }
    }
    if ($n -and $v -and -not $locked.ContainsKey("$n@$v")) { $unused += $dir.FullName }
}

$dsp = 'vendor/soundcraft-dsp/src'
$lib = Get-Content (Join-Path $dsp 'lib.rs') -Raw
foreach ($m in 'meter', 'offline', 'pan', 'pitch_detect', 'spectrum') {
    $f = Join-Path $dsp "$m.rs"
    # only when lib.rs really doesn't build it
    if ((Test-Path $f) -and ($lib -notmatch "(?m)^\s*(pub\s+)?mod\s+$m\s*;")) { $unused += (Resolve-Path $f).Path }
}

if ($unused.Count -eq 0) { Write-Host 'Nothing to remove: every vendored file is used.'; exit 0 }
Write-Host "Not used by the build ($($unused.Count)):"
$unused | ForEach-Object { Write-Host "  $($_.Substring($app.Length + 1))" }
if (-not $Apply) { Write-Host "`nNothing was deleted. Run again with -Apply to delete these."; exit 0 }
$answer = Read-Host "`nDelete these $($unused.Count)? Type yes"
if ($answer -ne 'yes') { Write-Host 'Nothing was deleted.'; exit 0 }
$unused | ForEach-Object { Remove-Item -LiteralPath $_ -Recurse -Force }
Write-Host "Deleted. Check the build: cargo build --release --offline --locked; cargo test --offline --locked"
