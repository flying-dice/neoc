# Checks scripts/lute.ps1's completion check on a stand-in Lute (scripts/lute.check.sh's counterpart for Windows PowerShell):
#   pwsh -NoProfile -File scripts/lute.check.ps1        (or powershell -NoProfile -ExecutionPolicy Bypass -File ...)
# A run cut short with status 0 does not pass, a floor is enforced from the `Passing: P / T` line, a usage refusal passes
# through, and the gate is applied to exactly the arguments that name a gate script. Nothing is fetched or installed.
$ErrorActionPreference = 'Stop'
$env:LUTE_PS1_FUNCTIONS_ONLY = '1'
. (Join-Path $PSScriptRoot 'lute.ps1')
$env:LUTE_PS1_FUNCTIONS_ONLY = $null

$work = Join-Path ([System.IO.Path]::GetTempPath()) ("lute-check-ps1-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
# the stand-in: what it prints and exits with is its mode (a PowerShell script, run by `&` like an executable)
$standin = Join-Path $work 'standin.ps1'
Set-Content -LiteralPath $standin -Value @'
$nonce = $args[$args.Count - 1]
switch ($env:STANDIN_MODE) {
    'complete' { 'PASS  std/a.test.luau'; 'Passing: 3 / 3'; "lute-gate: done $nonce"; exit 0 }
    'cut'      { 'PASS  std/a.test.luau'; 'Passing: 3 / 3'; exit 0 }
    'wrong'    { 'PASS  std/a.test.luau'; "lute-gate: done not-$nonce"; exit 0 }
    'failing'  { 'FAIL  std/a.test.luau'; "lute-gate: done $nonce"; exit 1 }
    'nopassing' { 'PASS  std/a.test.luau'; "lute-gate: done $nonce"; exit 0 }
    'usage'    { 'usage: ...'; exit 2 }
}
'@

$failures = 0
function Check([string]$Name, [bool]$Ok) {
    if ($Ok) { Write-Output "ok    $Name" } else { Write-Output "FAIL  $Name"; $script:failures++ }
}
function Gated([string]$Mode, [string[]]$Words) {
    $env:STANDIN_MODE = $Mode
    $captured = @(Invoke-GatedLute $standin $Words 6>&1 5>&1)
    # the function's last output is its status; everything before it is what it printed
    [pscustomobject]@{ Status = $captured[-1]; Printed = @($captured | Select-Object -SkipLast 1 | ForEach-Object { "$_" }) }
}

try {
    $r = Gated 'complete' @('run', 'scripts/lute-tests.luau')
    Check 'a completed run exits with its own status' ($r.Status -eq 0)
    Check 'the completion record is stripped from what is printed' (($r.Printed -join '|') -eq 'PASS  std/a.test.luau|Passing: 3 / 3')

    $r = Gated 'cut' @('run', 'scripts/lute-tests.luau')
    Check 'a run cut short with status 0 fails' ($r.Status -eq 1)
    Check 'a cut-short run prints what it printed' ($r.Printed -contains 'Passing: 3 / 3')

    $r = Gated 'wrong' @('run', 'scripts/lute-paired.luau')
    Check 'another run''s record is no record' ($r.Status -eq 1)

    $r = Gated 'failing' @('run', 'scripts/lute-paired.luau')
    Check 'a completed failing run exits 1' ($r.Status -eq 1)

    $r = Gated 'complete' @('run', 'scripts/lute-tests.luau', '--at-least', '3')
    Check 'a floor that is met passes' ($r.Status -eq 0)
    $r = Gated 'complete' @('run', 'scripts/lute-tests.luau', '--at-least', '4')
    Check 'a floor that is missed fails' ($r.Status -eq 1)
    $r = Gated 'nopassing' @('run', 'scripts/lute-tests.luau', '--at-least', '1')
    Check 'a floor with no Passing line fails' ($r.Status -eq 1)

    $r = Gated 'usage' @('run', 'scripts/lute-paired.luau', '--bogus')
    Check 'a usage refusal (status 2) passes through' ($r.Status -eq 2)

    foreach ($yes in @(
            @('run', 'scripts/lute-tests.luau'), @('run', '.\scripts\lute-tests.check.luau'), @('run', 'lute-tests.luau', '--neoc', 'x'),
            @('scripts/lute-paired.luau'), @('run', '--profile', 'scripts/lute-tests.luau'), @('run', 'scripts/lute-tests'),
            @('run', 'scripts/lute-paired.luau/'), @('run', 'scripts/lute-tests.luau', '--json', '-h'), @('pkg', 'run', 'scripts/lute-paired.luau'),
            @('run', 'scripts\lute-paired.luau'))) {
        Check "gated: $($yes -join ' ')" (Test-LuteGate $yes)
    }
    foreach ($no in @(
            @('run', 'some.luau'), @('--version'), @('run', 'scripts/lute-tests.luau.bak'), @('run', '--help', 'scripts/lute-tests.luau'),
            @('lint', 'scripts/lute-tests.luau'), @('check', 'scripts/lute-paired.luau'), @('run', 'scripts/lute-paired.test.luau'),
            @('pkg', 'install', 'scripts/lute-tests.luau'), @())) {
        Check "not gated: $($no -join ' ')" (-not (Test-LuteGate $no))
    }
} finally {
    Remove-Item -Recurse -Force -LiteralPath $work -ErrorAction SilentlyContinue
}
if ($failures -gt 0) { Write-Output "$failures check(s) failed"; exit 1 }
Write-Output 'all checks pass'
