# The pinned Lute for Windows PowerShell: scripts/lute.sh's counterpart (same version, digests, cache and rules).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/lute.ps1 --path            print the binary's path
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/lute.ps1 <lute args...>    run it
#
# $env:LUTE_ARCHIVE = 'C:\path\to\lute-windows-x86_64.zip' makes an install read the zip from that path instead of
# downloading it (checked against the same pinned digests, as scripts/lute.sh's LUTE_ARCHIVE is); a path that is not a
# file stops the run.
# Nothing but the pinned asset is fetched; a digest mismatch refuses to run, and only `lute.exe` is taken from the
# archive, which is unpacked into a fresh, empty folder. Every run checks the cached binary, in
# .tools/lute-1.0.0-windows-x86_64, against the pinned digest of the binary itself, so a binary that changed, or one
# cached for another pin, is a miss and is fetched again, and the modified one is never run. There is no lock: each
# installer downloads, unpacks and verifies in a unique folder of its own inside .tools, then puts the binary in place
# with one rename over the final path. Concurrent installers all verify the same pinned digest, so they put
# byte-identical files there and whichever rename lands last is still correct. A file system error (an unwritable
# .tools, a full disk) stops the run at once with PowerShell's own message, which names the path.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

# --- the completion check (scripts/lute.sh's lute_gate_applies and lute_gated_run, for PowerShell) ---
# Lute v1.0.0 has been shown to end a run early with status 0 (.issues/lute/a-child-vm-call-can-end-the-run-early.md), so a
# gate script (the scoreboard, its self-check, the paired gate) is run with `--nonce <token>` last and trusted only when its
# output ends with `lute-gate: done <token>`, whatever the exit status was; with `--at-least N` it also needs a
# `Passing: P / T` line with P >= N. The record is stripped from what is printed. A usage refusal (status 2) passes
# through. scripts/lute.check.ps1 proves it on a stand-in Lute; LUTE_PS1_FUNCTIONS_ONLY=1 stops this file after the
# functions (it runs nothing and fetches nothing).
$GateScripts = @('lute-tests', 'lute-tests.check', 'lute-paired')

# Whether the arguments run a gate script: some argument's last path component, less trailing slashes and a `.luau`
# extension, names one, unless the first argument is another Lute command or `--help`, `-h` or `--version` comes first.
function Test-LuteGate([string[]]$Words) {
    if ($Words.Count -eq 0) { return $false }
    $first = $Words[0]
    if ($first -eq 'pkg') {
        if ($Words.Count -lt 2 -or $Words[1] -ne 'run') { return $false }
    } elseif (-not ($first -eq 'run' -or $first -match '[\\/]' -or $first -like '*.luau' -or $first.StartsWith('-') -or $GateScripts -contains $first)) {
        return $false
    }
    $hit = $false
    foreach ($word in $Words) {
        if (-not $hit -and @('--help', '-h', '--version') -contains $word) { return $false }
        $leaf = ($word.TrimEnd('/', '\') -split '[\\/]')[-1]
        if ($leaf.EndsWith('.luau')) { $leaf = $leaf.Substring(0, $leaf.Length - 5) }
        if ($GateScripts -contains $leaf) { $hit = $true }
    }
    return $hit
}

# Runs `$Lute @Words --nonce <token>` and returns the status the launcher exits with.
function Invoke-GatedLute([string]$Lute, [string[]]$Words) {
    $nonce = -join (1..8 | ForEach-Object { '{0:x2}' -f (Get-Random -Maximum 256) })
    $floor = $null
    for ($i = 0; $i -lt $Words.Count - 1; $i++) { if ($Words[$i] -eq '--at-least') { $floor = $Words[$i + 1] } }
    $encoding = [Console]::OutputEncoding
    [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
    try {
        $lines = @(& $Lute @Words '--nonce' $nonce)
        $status = $LASTEXITCODE
    } finally {
        [Console]::OutputEncoding = $encoding
    }
    if ($status -eq 2) { foreach ($line in $lines) { Write-Host $line }; return 2 }
    $why = $null
    $complete = $lines.Count -gt 0 -and $lines[-1] -eq "lute-gate: done $nonce"
    if (-not $complete) {
        $why = "the run did not end with its completion record 'lute-gate: done $nonce' (exit status $status): it was cut short"
    } elseif ($null -ne $floor) {
        $passing = $null
        foreach ($line in $lines) { if ($line -match '^Passing: (\d+) / \d+$') { $passing = [int]$Matches[1] } }
        if ($null -eq $passing) { $why = "no 'Passing: N / M' line in the run's output" }
        elseif ($passing -lt [int]$floor) { $why = "$passing pass, fewer than the floor of $floor" }
    }
    $shown = if ($complete) { @($lines | Select-Object -First ($lines.Count - 1)) } else { $lines }
    foreach ($line in $shown) { Write-Host $line }
    if ($why) {
        [Console]::Error.WriteLine("scripts/lute.ps1: FAILED: $why")
        return 1
    }
    return $status
}

if ($env:LUTE_PS1_FUNCTIONS_ONLY) { return }

$Version = '1.0.0'
$Base = "https://github.com/luau-lang/lute/releases/download/v$Version"
$Platform = 'windows-x86_64'
$Asset = "lute-$Platform.zip"
# The release's own digest of its one Windows asset (its metadata), then the digest of lute.exe inside it.
$Sha = '4f5de7cb1844d0df4e5796ad08d485ce7b6c35f7ba8d54046c7e7a12e7c28d92'
$BinSha = 'f770f4e595872edbf393158f9e5b94c3d2ae03e0a86ae09a4ed65fc60d976709'

$onWindows = ($PSVersionTable.PSEdition -eq 'Desktop') -or $IsWindows
$arch = $env:PROCESSOR_ARCHITECTURE
if (-not $onWindows -or $arch -ne 'AMD64') {
    [Console]::Error.WriteLine("scripts/lute.ps1: Lute v$Version has no Windows release binary for this host ($arch); it is published for Windows x86_64 (use scripts/lute.sh on Linux and macOS)")
    exit 2
}

$repo = Split-Path -Parent $PSScriptRoot
$tools = Join-Path $repo '.tools'
$dir = Join-Path $tools "lute-$Version-$Platform"
$bin = Join-Path $dir 'lute.exe'

function Get-Digest([string]$Path) { (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant() }

# Whether the cached binary is the one pinned for this host.
function Test-Cached { (Test-Path -LiteralPath $bin -PathType Leaf) -and ((Get-Digest $bin) -eq $BinSha) }

# Fetches, checks and installs the binary, in a folder of this run's own.
function Install-Lute {
    New-Item -ItemType Directory -Force -Path $tools | Out-Null
    $work = Join-Path $tools (".lute-$Version-$Platform." + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $work | Out-Null
    try {
        $zip = Join-Path $work $Asset
        if ($env:LUTE_ARCHIVE) {
            $source = $env:LUTE_ARCHIVE
            if (-not (Test-Path -LiteralPath $source -PathType Leaf)) {
                [Console]::Error.WriteLine("scripts/lute.ps1: LUTE_ARCHIVE is $source, which is not a file")
                exit 1
            }
            [Console]::Error.WriteLine("scripts/lute.ps1: unpacking Lute v$Version ($Asset) from $source")
            # Hash and unpack one private copy, never the path the caller gave: that file can change between the check
            # and the unpack, and what is checked must be what is unpacked.
            Copy-Item -LiteralPath $source -Destination $zip
        } else {
            [Console]::Error.WriteLine("scripts/lute.ps1: fetching Lute v$Version ($Asset)")
            try {
                Invoke-WebRequest -UseBasicParsing -Uri "$Base/$Asset" -OutFile $zip
            } catch {
                [Console]::Error.WriteLine("scripts/lute.ps1: could not fetch $Base/${Asset}: $($_.Exception.Message)")
                exit 1
            }
        }
        $got = Get-Digest $zip
        if ($got -ne $Sha) {
            [Console]::Error.WriteLine("scripts/lute.ps1: refusing to run ${Asset}: its SHA-256 is $got, the pinned digest is $Sha")
            exit 1
        }
        $unpacked = Join-Path $work 'unpacked'
        New-Item -ItemType Directory -Path $unpacked | Out-Null
        Expand-Archive -LiteralPath $zip -DestinationPath $unpacked
        $exe = Join-Path $unpacked 'lute.exe'
        if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
            [Console]::Error.WriteLine("scripts/lute.ps1: $Asset has no lute.exe at its top level")
            exit 1
        }
        $got = Get-Digest $exe
        if ($got -ne $BinSha) {
            [Console]::Error.WriteLine("scripts/lute.ps1: refusing to run lute.exe from ${Asset}: its SHA-256 is $got, the pinned digest is $BinSha")
            exit 1
        }
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        # The work folder is inside .tools, on the same volume, so this is a rename. Replace swaps the file in for the
        # one there ([NullString]::Value: no backup; a plain $null would reach .NET as an empty path); Move puts it
        # where none is (Windows PowerShell's .NET has no Move that overwrites). Another installer may have put the
        # file there between the check and the move, or be running it already, which a rename over it refuses: both
        # are fine when what is there is then the pinned binary, byte for byte, and an error when it is not.
        try {
            if ([System.IO.File]::Exists($bin)) {
                [System.IO.File]::Replace($exe, $bin, [NullString]::Value)
            } else {
                [System.IO.File]::Move($exe, $bin)
            }
        } catch {
            if (-not (Test-Cached)) { throw }
        }
    } finally {
        Remove-Item -Recurse -Force -LiteralPath $work -ErrorAction SilentlyContinue
    }
}

if (-not (Test-Cached)) { Install-Lute }

if ($args.Count -ge 1 -and $args[0] -eq '--path') {
    Write-Output $bin
    exit 0
}
if (Test-LuteGate $args) {
    exit (Invoke-GatedLute $bin $args)
}
& $bin @args
exit $LASTEXITCODE
