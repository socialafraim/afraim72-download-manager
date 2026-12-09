# BUILD-ON-WINDOWS.ps1 — hardened v3 (R5-WI-1, 2026-12-05) — owner directive 15-д applied on top of R4 hardened v2 (owner order 11)
# Every line that can fail prints a CLEAR message and is recorded in WINDOWS-RUN-REPORT.txt.
# Nothing stops silently. Run: powershell -ExecutionPolicy Bypass -File BUILD-ON-WINDOWS.ps1
# Expected environment (owner-stated): Windows 10/11 · Rust 1.100.0 · VS2022 Build Tools (C++)
# · Inno Setup 6.7.3 (iscc on PATH) · WebView2 runtime pv>=90.
# Expected unit tests: 790 was the count at commit 2415a47, which was the 2.19.0 workspace.
# This tree is 0.1.0: read the count from this run's own report, never from this line.
#      measured by the windows-build job, run 48210703353:
#      754 afraim72-core lib + 5 repo_hygiene + 2 web_theme_contrast + 27 afraim72-webui
#      + 2 afraim72-cli = 790 passed / 0 failed / 2 ignored, EXIT=0.
#      The two ignored are the live-FTP tests against test.rebex.net: environmental, not failures.
# The count moves with the tree. This line is the last run somebody read, never a target, and
# the report records the number THIS machine measured — read that, not this comment.
# v3 changes (owner directive 15-д, R5-WI-1 — all four landed):
#   1) the two R3 quality gates are BACK, placed after the build step and before the test step:
#      STEP 3 cargo fmt --check (diff recorded verbatim, offending files named, NO auto-fix)
#      STEP 4 cargo clippy --workspace -- -D warnings (exact failing lint recorded).
#      They were announced in R3 and dropped from the R4 hardened v2.
#   2) STEP 7 (NEW): the portable zip is actually BUILT here — stage installer\portable\
#      AFRAIM72-portable-v2.15-win64\ (afraim72-cli.exe + afraim72-webui.exe + afraim72.exe
#      + installer\bin\web\ kit + extension\2.6.0 + README-FIRST.txt + LICENSE) then Compress-Archive to
#      AFRAIM72-portable-v2.15-win64.zip (package line moved v2.14 -> v2.15). The old v2 STEP 5
#      only searched for portable zips that nothing ever built — that orphan check is gone;
#      STEP 8 now hashes the zip this script itself produced.
#   3) STEP 8: SHA256SUMS.txt is SELF-VERIFIED — the file is re-read after writing, every line
#      is recomputed from disk with Get-FileHash and compared; OK/FAIL is logged per line; any
#      mismatch, missing file or malformed line fails the step (sha256sum -c semantics).
# Step order (v3): 0 tool gates -> 1 package sha256 -> 2 cargo build --release --workspace ->
#   3 cargo fmt --check -> 4 cargo clippy -D warnings -> 5 cargo test -> 6 iscc (skips with an
#   explicit line when iscc is absent) -> 7 build portable zip -> 8 SHA256SUMS.txt + self-verify.

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$reportPath = Join-Path $PSScriptRoot 'WINDOWS-RUN-REPORT.txt'
function Log([string]$level, [string]$msg) {
    $line = "[{0:HH:mm:ss}] [{1}] {2}" -f (Get-Date), $level, $msg
    Write-Host $line
    Add-Content -Path $reportPath -Value $line -Encoding UTF8
}
function Step([int]$n, [string]$name, [scriptblock]$body) {
    Log 'STEP' ("=== STEP {0}: {1} — START ===" -f $n, $name)
    try { & $body; Log 'OK'   ("=== STEP {0}: {1} — PASS ===" -f $n, $name); return $true }
    catch {
        Log 'FAIL' ("=== STEP {0}: {1} — FAIL: {2} ===" -f $n, $name, $_.Exception.Message)
        Log 'FAIL' ("  at: {0}" -f $_.InvocationInfo.PositionMessage.Trim())
        Log 'FAIL' "STOP: fix the failure above, then re-run. The report is $reportPath"
        return $false
    }
}
Set-Content -Path $reportPath -Value ("AFRAIM72 WINDOWS-RUN-REPORT — started {0} on {1} (PS {2})" -f (Get-Date), $env:COMPUTERNAME, $PSVersionTable.PSVersion) -Encoding UTF8
Log 'INFO' "Owner directive 15-д (R5-WI-1, R6 refresh): fmt/clippy gates restored after build, portable zip actually built (its version read from Cargo.toml), SHA256SUMS self-verify — no silent failures; every step prints and lands in this report."

# ---- layout detection (v3): works in-tree (script inside RUST\installer) and in package staging (script next to RUST\) ----
$script:LastNative = @()
$script:CargoToml = Join-Path $script:WsRoot 'Cargo.toml'
$script:VersionMatch = Select-String -LiteralPath $script:CargoToml -Pattern '^\s*version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"' | Select-Object -First 1
if (-not $script:VersionMatch) {
    throw ("could not read the package version from '{0}' — the portable zip would be named after a guess, so the run stops here." -f $script:CargoToml)
}
$script:PortableVersion = $script:VersionMatch.Matches[0].Groups[1].Value
Log 'INFO' ("package version read from Cargo.toml: {0}" -f $script:PortableVersion)

$candInTree  = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$candStaging = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\RUST'))
if (Test-Path -LiteralPath (Join-Path $candInTree 'Cargo.toml')) {
    $script:WsRoot = $candInTree.TrimEnd('\')
    $script:InstallerDir = $PSScriptRoot
    Log 'INFO' ("layout: in-tree | workspace root: {0} | installer dir: {1}" -f $script:WsRoot, $script:InstallerDir)
} elseif (Test-Path -LiteralPath (Join-Path $candStaging 'Cargo.toml')) {
    $script:WsRoot = $candStaging.TrimEnd('\')
    $script:InstallerDir = Join-Path $script:WsRoot 'installer'
    Log 'INFO' ("layout: package staging | workspace root: {0} | installer dir: {1}" -f $script:WsRoot, $script:InstallerDir)
} else {
    throw ("workspace root NOT FOUND — expected Cargo.toml at '{0}' (in-tree layout) or at '{1}' (staging layout). Run this script from RUST\installer\ or from the staging folder that sits next to RUST\." -f $candInTree, $candStaging)
}

function Invoke-Native([string]$title, [string]$exe, [string[]]$cmdArgs = @()) {
    # Native runner (v3): Windows PowerShell 5.1 turns redirected native stderr into throwing
    # errors while $ErrorActionPreference='Stop' — EAP is lowered around the call, every output
    # line is logged at OUT, $script:LastNative keeps the lines, and $LASTEXITCODE is left for
    # the caller to check explicitly (no silent failures).
    Log 'CMD' ("run: {0}" -f $title)
    Log 'CMD' ("> {0} {1}" -f $exe, ($cmdArgs -join ' '))
    $prev = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { $out = & $exe @cmdArgs 2>&1 } finally { $ErrorActionPreference = $prev }
    $script:LastNative = @($out | ForEach-Object { $_.ToString() })
    foreach ($l in $script:LastNative) { Log 'OUT' $l }
    Log 'CMD' ("exit code: {0}" -f $LASTEXITCODE)
}

# ---- STEP 0: tool gates (each gate names itself) ----
$ok = Step 0 'tool gates (rustc / cargo / iscc / WebView2)' {
    $rustc = Get-Command rustc -ErrorAction SilentlyContinue
    if (-not $rustc) { throw "rustc NOT FOUND on PATH — install Rust 1.100.0 (rustup) first" }
    Invoke-Native 'rustc --version' $rustc.Source @('--version')
    if ($LASTEXITCODE -ne 0) { throw ("rustc --version exited with {0}" -f $LASTEXITCODE) }
    Log 'OK' ("rustc: {0}" -f ($script:LastNative | Select-Object -First 1))
    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    if (-not $cargo) { throw "cargo NOT FOUND on PATH" }
    $script:CargoExe = $cargo.Source
    Invoke-Native 'cargo --version' $script:CargoExe @('--version')
    if ($LASTEXITCODE -ne 0) { throw ("cargo --version exited with {0}" -f $LASTEXITCODE) }
    Log 'OK' ("cargo: {0}" -f ($script:LastNative | Select-Object -First 1))
    $iscc = Get-Command iscc -ErrorAction SilentlyContinue
    if (-not $iscc) { Log 'WARN' "iscc NOT on PATH — installer step will be SKIPPED with an explicit line (portable zip still builds)"; $script:isccAvailable = $false }
    else {
        $script:isccAvailable = $true
        $script:IsccExe = $iscc.Source
        Invoke-Native 'iscc /?' $script:IsccExe @('/?')
        Log 'OK' ("iscc: {0}" -f ($script:LastNative | Select-Object -First 1))
    }
    # v3 fix: v2 filtered PSChildName -like '*WebView2*' but the real keys are GUIDs — that
    # check could never succeed. The three documented EdgeUpdate client keys are probed now.
    $wvKeys = @(
        'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}',
        'HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}',
        'HKCU:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
    )
    $wvFound = ''
    foreach ($k in $wvKeys) { if (Test-Path -LiteralPath $k) { $wvFound = $k; break } }
    if (-not $wvFound) { Log 'WARN' "WebView2 runtime registry key not found (3 documented EdgeUpdate client keys probed) — WebUI desktop shell needs it; record this line for the owner" }
    else { Log 'OK' ("WebView2 runtime detected at {0}" -f $wvFound) }
}
if (-not $ok) { exit 1 }

# ---- STEP 1: verify package sha256 (owner-supplied expected value) ----
$expectedSha = 'REPLACE_WITH_EXPECTED_ZIP_SHA256_OR_SET_SKIP_SHA=1'
if ($env:SKIP_SHA -eq '1') { Log 'WARN' 'STEP 1 SKIPPED by SKIP_SHA=1 (owner choice) — recorded honestly' }
else {
    $ok = Step 1 'verify source package sha256' {
        $searchDirs = @($PSScriptRoot)
        $up1 = Split-Path -Parent $PSScriptRoot; $up2 = $null; $up3 = $null
        if ($up1) { $searchDirs += $up1; $up2 = Split-Path -Parent $up1 }
        if ($up2) { $searchDirs += $up2; $up3 = Split-Path -Parent $up2 }
        if ($up3) { $searchDirs += $up3 }
        foreach ($d in @($up2, $up3)) { if ($d) { $searchDirs += (Join-Path $d 'WORK') } }
        $zip = $null
        foreach ($d in $searchDirs) {
            $hit = @(Get-ChildItem -Path $d -Filter 'AFRAIM72-ALL-IN-ONE-V2-v*.zip' -ErrorAction SilentlyContinue | Select-Object -First 1)
            if ($hit.Count -gt 0) { $zip = $hit[0]; break }
        }
        if (-not $zip) { throw ("no AFRAIM72-ALL-IN-ONE-V2-v*.zip found near the script (searched: {0}) — place the package there or set SKIP_SHA=1" -f ($searchDirs -join '; ')) }
        $actual = (Get-FileHash -LiteralPath $zip.FullName -Algorithm SHA256).Hash.ToLower()
        Log 'OK' ("zip: {0} ({1} bytes) at {2}" -f $zip.Name, $zip.Length, $zip.FullName)
        Log 'OK' ("sha256 actual:   {0}" -f $actual)
        Log 'OK' ("sha256 expected: {0}" -f $expectedSha)
        if ($actual -ne $expectedSha.ToLower()) { throw 'SHA256 MISMATCH — this is not the package the owner fingerprinted (pin the real hash in $expectedSha, or set SKIP_SHA=1)' }
    }
    if (-not $ok) { exit 1 }
}

# ---- STEP 2: cargo build --release --workspace (quality gates come AFTER build, before tests — directive 15-д) ----
$ok = Step 2 'cargo build --release --workspace' {
    Push-Location $script:WsRoot
    try {
        Invoke-Native 'cargo build --release --workspace' $script:CargoExe @('build', '--release', '--workspace')
        if ($LASTEXITCODE -ne 0) { throw ("cargo build --release --workspace exited with {0} — see OUT lines above" -f $LASTEXITCODE) }
        foreach ($bin in @('afraim72-cli.exe', 'afraim72-webui.exe', 'afraim72.exe')) {
            $p = Join-Path $script:WsRoot ("target\release\" + $bin)
            if (Test-Path -LiteralPath $p) { Log 'OK' ("built: {0} ({1} bytes)" -f $bin, (Get-Item -LiteralPath $p).Length) }
            else { Log 'WARN' ("expected binary missing after build: {0} — STEP 7 will record this honestly" -f $bin) }
        }
    } finally { Pop-Location }
}
if (-not $ok) { exit 1 }

# ---- STEP 3: cargo fmt --check (quality gate restored — directive 15-д item 1; NO auto-fix) ----
$ok = Step 3 'cargo fmt --check (record the diff, name offending files, do NOT auto-fix)' {
    Push-Location $script:WsRoot
    try {
        Invoke-Native 'cargo fmt --check' $script:CargoExe @('fmt', '--check')
        if ($LASTEXITCODE -ne 0) {
            $diffFiles = @($script:LastNative | Where-Object { $_ -like 'Diff in *' } | ForEach-Object { ($_ -replace '^Diff in\s+', '') -replace '\s+at line \d+:\s*$', '' } | Select-Object -Unique)
            if ($diffFiles.Count -gt 0) {
                throw ("cargo fmt --check FAILED (exit {0}) — the rustfmt diff is recorded verbatim in the OUT lines above; offending file(s): {1} — NOT auto-fixed (owner rule: report only)" -f $LASTEXITCODE, (($diffFiles | Select-Object -First 20) -join ', '))
            }
            throw ("cargo fmt --check FAILED (exit {0}) — full rustfmt diff is in the OUT lines above (no 'Diff in' headers parsed) — NOT auto-fixed" -f $LASTEXITCODE)
        }
        Log 'OK' 'cargo fmt --check: clean.'
    } finally { Pop-Location }
}
if (-not $ok) { exit 1 }

# ---- STEP 4: cargo clippy --workspace -- -D warnings (quality gate restored — directive 15-д item 1) ----
$ok = Step 4 'cargo clippy --workspace -- -D warnings (record the exact failing lint)' {
    Push-Location $script:WsRoot
    try {
        Invoke-Native 'cargo clippy --workspace -- -D warnings' $script:CargoExe @('clippy', '--workspace', '--', '-D', 'warnings')
        if ($LASTEXITCODE -ne 0) {
            $lints = @($script:LastNative | ForEach-Object { [regex]::Matches($_, 'clippy::[A-Za-z0-9_]+') } | ForEach-Object { $_.Value } | Select-Object -Unique)
            $firstErr = (@($script:LastNative | Where-Object { $_ -like 'error*' } | Select-Object -First 3) -join ' | ')
            $lintText = if ($lints.Count -gt 0) { $lints -join ', ' } else { "(no clippy::lint token parsed — the exact diagnostic is in the OUT lines above)" }
            $errText = if ($firstErr) { $firstErr } else { "(no 'error*' lines parsed — see OUT lines above)" }
            throw ("cargo clippy FAILED (exit {0}) — failing lint(s): {1} — first error line(s): {2}" -f $LASTEXITCODE, $lintText, $errText)
        }
        Log 'OK' 'cargo clippy (--workspace, -D warnings): clean.'
    } finally { Pop-Location }
}
if (-not $ok) { exit 1 }

# ---- STEP 5: cargo test (expect green; record REAL numbers, no hardcoded count) ----
$ok = Step 5 'cargo test --workspace (expect: all passed / 0 failed / few ignored)' {
    Push-Location $script:WsRoot
    try {
        Invoke-Native 'cargo test --workspace' $script:CargoExe @('test', '--workspace')
        if ($LASTEXITCODE -ne 0) { throw ("cargo test exited with {0} — see OUT lines above" -f $LASTEXITCODE) }
        $rx = 'test result: (ok|FAILED)\.\s*(\d+) passed;\s*(\d+) failed;\s*(\d+) ignored'
        $resLines = @($script:LastNative | Where-Object { $_ -match $rx })
        if ($resLines.Count -eq 0) { throw 'no "test result:" lines found in cargo test output — cannot verify honestly (see OUT lines above)' }
        $tp = 0; $tf = 0; $ti = 0; $failedSuites = 0
        foreach ($r in $resLines) {
            $null = $r -match $rx
            $tp += [int]$Matches[2]; $tf += [int]$Matches[3]; $ti += [int]$Matches[4]
            if ($Matches[1] -eq 'FAILED') { $failedSuites++ }
        }
        Log 'OK' ("REAL test totals on this machine: {0} passed / {1} failed / {2} ignored across {3} suite line(s) — no hardcoded expectation (honesty pattern)" -f $tp, $tf, $ti, $resLines.Count)
        if ($failedSuites -gt 0 -or $tf -gt 0) { throw ("cargo test reported {0} FAILED suite line(s) and {1} failed test(s) — see OUT lines above" -f $failedSuites, $tf) }
    } finally { Pop-Location }
}
if (-not $ok) { exit 1 }

# ---- STEP 6: Inno installer (skips with an explicit line when iscc is absent) ----
if ($script:isccAvailable) {
    $ok = Step 6 'iscc AFRAIM72-Setup.iss' {
        $iss = Join-Path $script:InstallerDir 'AFRAIM72-Setup.iss'
        if (-not (Test-Path -LiteralPath $iss)) { throw ("AFRAIM72-Setup.iss not found at {0}" -f $iss) }
        Invoke-Native 'iscc AFRAIM72-Setup.iss' $script:IsccExe @($iss)
        if ($LASTEXITCODE -ne 0) { throw ("iscc exited with {0} — see OUT lines above" -f $LASTEXITCODE) }
        $outDir = Join-Path $script:InstallerDir 'Output'
        $built = @(Get-ChildItem -Path $outDir -Filter '*.exe' -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending)
        if ($built.Count -gt 0) { Log 'OK' ("installer output: {0} ({1} bytes)" -f $built[0].FullName, $built[0].Length) }
        else { Log 'WARN' ("no *.exe found in {0} although iscc exited 0 — verify [Setup] OutputDir/OutputBaseFilename by hand" -f $outDir) }
    }
    if (-not $ok) { exit 1 }
} else { Log 'SKIP' 'STEP 6 (iscc) — iscc not on PATH; the portable path still builds; run the installer compile later' }

# ---- STEP 7: build the portable zip (NEW in v3 — directive 15-д item 2; the v2 orphan check is replaced by a real build) ----
$ok = Step 7 ('build portable package AFRAIM72-portable-v{0}-win64.zip' -f $script:PortableVersion) {
    $stageName = 'AFRAIM72-portable-v' + $script:PortableVersion + '-win64'
    $portableDir = Join-Path $script:InstallerDir 'portable'
    $stage = Join-Path $portableDir $stageName
    $zipPath = Join-Path $portableDir ($stageName + '.zip')
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force; Log 'INFO' ("removed old staging folder: {0}" -f $stage) }
    if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force; Log 'INFO' ("removed old zip: {0}" -f $zipPath) }
    New-Item -ItemType Directory -Path (Join-Path $stage 'web') -Force | Out-Null
    $relDir = Join-Path $script:WsRoot 'target\release'
    foreach ($b in @('afraim72-cli.exe', 'afraim72-webui.exe')) {
        $src = Join-Path $relDir $b
        if (-not (Test-Path -LiteralPath $src)) { throw ("required release binary missing: {0} — STEP 2 must pass first" -f $src) }
        Copy-Item -LiteralPath $src -Destination (Join-Path $stage $b) -Force
        Log 'OK' ("staged: {0} ({1} bytes)" -f $b, (Get-Item -LiteralPath (Join-Path $stage $b)).Length)
    }
    # One desktop bin name (v2.18.1): afraim72.exe, required — the crate no longer builds
    # a second `afraim72-ui.exe` from the same source.
    $deskSrc = Join-Path $relDir 'afraim72.exe'
    if (-not (Test-Path -LiteralPath $deskSrc)) { throw ("required release binary missing: {0} — STEP 2 must pass first" -f $deskSrc) }
    Copy-Item -LiteralPath $deskSrc -Destination (Join-Path $stage 'afraim72.exe') -Force
    Log 'OK' ("staged: afraim72.exe ({0} bytes)" -f (Get-Item -LiteralPath (Join-Path $stage 'afraim72.exe')).Length)
    # The 2.6.0 browser package rides along, so <exe dir>\extension\2.6.0 resolves in the zip
    # exactly as it does after an install.
    $extSrc = Join-Path $script:InstallerDir 'extension\2.6.0'
    if (-not (Test-Path -LiteralPath $extSrc)) { throw ("extension package missing: {0}" -f $extSrc) }
    $extDest = Join-Path $stage 'extension\2.6.0'
    New-Item -ItemType Directory -Force -Path $extDest | Out-Null
    Copy-Item -Path (Join-Path $extSrc '*') -Destination $extDest -Recurse -Force
    Log 'OK' 'staged: extension\2.6.0 (browser extension package)'
    $binWeb = Join-Path $script:InstallerDir 'bin\web'
    if (-not (Test-Path -LiteralPath $binWeb)) { throw ("web kit folder missing: {0}" -f $binWeb) }
    $webFiles = @(Get-ChildItem -LiteralPath $binWeb -File)
    foreach ($wf in $webFiles) {
        Copy-Item -LiteralPath $wf.FullName -Destination (Join-Path (Join-Path $stage 'web') $wf.Name) -Force
    }
    $webNames = @($webFiles | ForEach-Object { $_.Name })
    foreach ($req in @('index.html', 'bridge-real.js')) {
        if ($webNames -notcontains $req) { throw ("required web kit file missing in {0}: {1}" -f $binWeb, $req) }
    }
    Log 'OK' ("staged web kit: {0} file(s) copied verbatim from installer\bin\web" -f $webFiles.Count)
    $readmeSrc = Join-Path $script:InstallerDir 'bin\README-first.txt'
    if (-not (Test-Path -LiteralPath $readmeSrc)) { throw ("README source missing: {0}" -f $readmeSrc) }
    Copy-Item -LiteralPath $readmeSrc -Destination (Join-Path $stage 'README-FIRST.txt') -Force
    Log 'OK' 'staged: README-FIRST.txt (from installer\bin\README-first.txt)'
    $licSrc = Join-Path $script:InstallerDir 'license\LICENSE'
    if (Test-Path -LiteralPath $licSrc) { Copy-Item -LiteralPath $licSrc -Destination (Join-Path $stage 'LICENSE') -Force; Log 'OK' 'staged: LICENSE (Apache-2.0)' }
    else { Log 'WARN' ("LICENSE not found at {0} — the zip ships without it (honest line)" -f $licSrc) }
    try { Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zipPath -CompressionLevel Optimal -Force }
    catch { throw ("Compress-Archive FAILED: {0}" -f $_.Exception.Message) }
    if (-not (Test-Path -LiteralPath $zipPath)) { throw ("zip was not created: {0}" -f $zipPath) }
    $zipLen = (Get-Item -LiteralPath $zipPath).Length
    if ($zipLen -le 0) { throw ("zip is zero bytes: {0}" -f $zipPath) }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [System.IO.Compression.ZipFile]::OpenRead($zipPath)
    try {
        $entryNames = @($zip.Entries | ForEach-Object { $_.FullName.Replace('\', '/') })
        $required = @('afraim72-cli.exe', 'afraim72-webui.exe', 'afraim72.exe', 'README-FIRST.txt', 'web/index.html', 'web/bridge-real.js', 'extension/2.6.0/chrome/manifest.json')
        if (Test-Path -LiteralPath $licSrc) { $required += 'LICENSE' }
        foreach ($req in $required) {
            $hit = @($entryNames | Where-Object { $_.EndsWith($req, [System.StringComparison]::OrdinalIgnoreCase) })
            if ($hit.Count -eq 0) { throw ("required file missing inside the zip: {0} — zip contains: {1}" -f $req, ($entryNames -join ', ')) }
        }
        Log 'OK' ("zip self-check: {0} entries — all {1} contract files present" -f $zip.Entries.Count, $required.Count)
    } finally { $zip.Dispose() }
    Log 'OK' ("portable package: {0} ({1} bytes) — staging folder kept at {2}" -f $zipPath, $zipLen, $stage)
}
if (-not $ok) { exit 1 }

# ---- STEP 8: SHA256SUMS.txt write + SELF-VERIFY (NEW semantics in v3 — directive 15-д item 3) ----
$ok = Step 8 'SHA256SUMS.txt for every produced artifact + self-verify (read back, recompute, compare)' {
    $relDir = Join-Path $script:WsRoot 'target\release'
    $artifacts = @(Get-ChildItem -Path (Join-Path $relDir '*.exe') -File -ErrorAction SilentlyContinue)
    $outDir = Join-Path $script:InstallerDir 'Output'
    $artifacts += @(Get-ChildItem -Path (Join-Path $outDir '*.exe') -File -ErrorAction SilentlyContinue)
    $zipPath = Join-Path $script:InstallerDir ('portable\AFRAIM72-portable-v' + $script:PortableVersion + '-win64.zip')
    if (-not (Test-Path -LiteralPath $zipPath)) { throw ("portable zip from STEP 7 is missing: {0} — STEP 8 depends on it" -f $zipPath) }
    $artifacts += (Get-Item -LiteralPath $zipPath)
    if ($artifacts.Count -eq 0) { throw 'no artifacts found to hash — nothing built? (this should be impossible after STEP 2 and STEP 7)' }
    $artifacts = @($artifacts | Sort-Object FullName -Unique)
    $sums = Join-Path $script:WsRoot 'SHA256SUMS.txt'
    $lines = @()
    foreach ($a in $artifacts) {
        $rel = $a.FullName.Substring($script:WsRoot.Length).TrimStart('\')
        $h = (Get-FileHash -LiteralPath $a.FullName -Algorithm SHA256).Hash.ToLower()
        Log 'OK' ("{0}  {1}" -f $h, $rel)
        $lines += ("{0}  {1}" -f $h, $rel)
    }
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllLines($sums, $lines, $utf8NoBom)
    Log 'OK' ("SHA256SUMS.txt written: {0} ({1} artifact lines, UTF-8 no BOM, paths relative to the workspace root)" -f $sums, $lines.Count)
    Log 'INFO' 'self-verify: re-reading SHA256SUMS.txt and recomputing every line from disk with Get-FileHash (reverse read + compare)...'
    $back = @([System.IO.File]::ReadAllLines($sums) | Where-Object { $_.Trim() -ne '' -and -not $_.Trim().StartsWith('#') })
    if ($back.Count -eq 0) { throw ("SHA256SUMS.txt has no valid lines after write: {0}" -f $sums) }
    $okCount = 0
    $problems = @()
    foreach ($raw in $back) {
        $t = $raw.Trim()
        if ($t -match '^([0-9A-Fa-f]{64})\s+\*?(.+?)\s*$') {
            $expectedHash = $Matches[1].ToLower()
            $rel = $Matches[2]
            $target = Join-Path $script:WsRoot ($rel.Replace('/', '\'))
            if (-not (Test-Path -LiteralPath $target)) {
                Log 'FAIL' ("self-verify FAIL (missing file): {0} -> {1}" -f $rel, $target)
                $problems += ("missing: {0}" -f $rel)
                continue
            }
            $actual = (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash.ToLower()
            if ($actual -eq $expectedHash) { Log 'OK' ("self-verify OK: {0}" -f $rel); $okCount++ }
            else {
                Log 'FAIL' ("self-verify FAIL (hash mismatch): {0} expected={1} actual={2}" -f $rel, $expectedHash, $actual)
                $problems += ("mismatch: {0}" -f $rel)
            }
        } else {
            Log 'FAIL' ("self-verify FAIL (malformed line): {0}" -f $t)
            $problems += ("malformed: {0}" -f $t)
        }
    }
    if ($problems.Count -gt 0) { throw ("SHA256SUMS.txt self-verify FAILED with {0} problem(s): {1}" -f $problems.Count, ($problems -join ' | ')) }
    Log 'OK' ("self-verify PASSED: {0}/{1} lines recomputed from disk and matched" -f $okCount, $back.Count)
}
if (-not $ok) { exit 1 }

if (-not $script:isccAvailable) { Log 'INFO' 'honesty line: the installer *.exe was NOT built in this run (iscc absent — the STEP 6 SKIP line above is the record); everything else completed.' }
$sw.Stop()
Log 'DONE' ("ALL STEPS COMPLETED in {0:mm\:ss} — key artifacts: target\release\afraim72-*.exe · installer\portable\AFRAIM72-portable-v{1}-win64.zip · {2} (self-verified) — WINDOWS-RUN-REPORT.txt is at {3}. Send this file as-is to the owner." -f $sw.Elapsed, $script:PortableVersion, (Join-Path $script:WsRoot 'SHA256SUMS.txt'), $reportPath)
