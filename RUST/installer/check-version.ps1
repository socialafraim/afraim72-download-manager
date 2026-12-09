# One product, one version number.
#
# The binaries are stamped with `RUST/Cargo.toml` -> `[workspace.package] version`. The setup's
# AppVersion is passed by CI as `/DAppVersion` read from that same line, and the .iss keeps a
# fallback define for a local build. This check fails when the fallback and the workspace
# disagree, and when the setup hardcodes a version instead of using the define: that shape let
# one release carry 2.19.0 binaries inside a 0.1.0 setup, with the window title, the file name
# and the shortcuts all reading the setup's number.
#
# Runs anywhere pwsh runs, so linux-ci gates it on every push and the two Windows installer jobs
# run it immediately before iscc.
$ErrorActionPreference = 'Stop'

$rust = Split-Path -Parent $PSScriptRoot
$cargo = Join-Path $rust 'Cargo.toml'
$iss = Join-Path $rust 'installer/AFRAIM72-Setup.iss'
foreach ($f in @($cargo, $iss)) {
    if (-not (Test-Path -LiteralPath $f)) { throw "check-version: missing $f" }
}

$lines = Get-Content -LiteralPath $cargo
$start = ($lines | Select-String -Pattern '^\[workspace\.package\]' | Select-Object -First 1).LineNumber
if (-not $start) { throw "check-version: RUST/Cargo.toml has no [workspace.package] section" }
$workspace = $null
for ($i = $start; $i -lt $lines.Count; $i++) {
    if ($lines[$i] -match '^\[') { break }
    if ($lines[$i] -match '^version\s*=\s*"(.+?)"') { $workspace = $Matches[1]; break }
}
if (-not $workspace) { throw "check-version: RUST/Cargo.toml has no version under [workspace.package]" }

$issText = Get-Content -LiteralPath $iss -Raw
$fb = [regex]::Match($issText, '(?m)^[ \t]*#define[ \t]+AppVersion[ \t]+"([^"]+)"')
if (-not $fb.Success) {
    throw "check-version: installer/AFRAIM72-Setup.iss has no '#define AppVersion `"x.y.z`"' fallback, so a local build would carry no version"
}
$fallback = $fb.Groups[1].Value

if ($issText -match '(?m)^AppVersion\s*=\s*(?!\{#)') {
    throw "check-version: installer/AFRAIM72-Setup.iss hardcodes AppVersion; it must be AppVersion={#AppVersion}"
}
if ($issText -notmatch '(?m)^AppVersion\s*=\s*\{#AppVersion\}') {
    throw "check-version: installer/AFRAIM72-Setup.iss does not set AppVersion={#AppVersion}"
}

if ($fallback -ne $workspace) {
    throw "check-version: two versions in one product - RUST/Cargo.toml [workspace.package] says $workspace, installer/AFRAIM72-Setup.iss fallback says $fallback"
}

Write-Host "version: workspace $workspace = installer $fallback - one number"
