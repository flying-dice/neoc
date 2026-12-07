# The pinned Lute for Windows PowerShell: scripts/lute.sh's counterpart (same version, digests, cache and rules).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/lute.ps1 --path            print the binary's path
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/lute.ps1 <lute args...>    run it
#
# Nothing but the pinned asset is fetched; a digest mismatch refuses to run, and only `lute.exe` is taken from the
# archive, which is unpacked into a fresh, empty folder. Every run checks the cached binary, in
# .tools/lute-1.0.0-windows-x86_64, against the pinned digest of the binary itself, so a binary that changed, or one
# cached for another pin, is a miss and is fetched again. Installs are serialised by an exclusive lock on a file (the
# operating system drops it when the process ends, so a run that dies leaves no stale lock), the cache is checked again
# once the lock is held, and the binary is put in place by a rename on the same volume.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$Version = '1.0.0'
$Base = "https://github.com/luau-lang/lute/releases/download/v$Version"
$Platform = 'windows-x86_64'
$Asset = "lute-$Platform.zip"
# The release's own digest of its one Windows asset (its metadata), then the digest of lute.exe inside it.
$Sha = '4f5de7cb1844d0df4e5796ad08d485ce7b6c35f7ba8d54046c7e7a12e7c28d92'
$BinSha = 'f770f4e595872edbf393158f9e5b94c3d2ae03e0a86ae09a4ed65fc60d976709'
# How long a run waits for another run's install before it gives up.
$LockWaitMinutes = 10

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
$lockPath = Join-Path $tools "lute-$Version-$Platform.lock"

function Get-Digest([string]$Path) { (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant() }

# Whether the cached binary is the one pinned for this host.
function Test-Cached { (Test-Path -LiteralPath $bin -PathType Leaf) -and ((Get-Digest $bin) -eq $BinSha) }

# Opens the lock file with no sharing, waiting while another run holds it; dispose of the result to release it.
function Lock-Cache {
    New-Item -ItemType Directory -Force -Path $tools | Out-Null
    $deadline = (Get-Date).AddMinutes($LockWaitMinutes)
    $said = $false
    while ($true) {
        try {
            return [System.IO.File]::Open($lockPath, [System.IO.FileMode]::OpenOrCreate, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None)
        } catch {
            # A sharing violation (another run holds it) is an IOException; anything else is a real failure.
            if (-not ($_.Exception.GetBaseException() -is [System.IO.IOException])) { throw }
            if ((Get-Date) -gt $deadline) {
                [Console]::Error.WriteLine("scripts/lute.ps1: gave up after $LockWaitMinutes minutes waiting for another run to install Lute v$Version (lock $lockPath)")
                exit 1
            }
            if (-not $said) {
                [Console]::Error.WriteLine("scripts/lute.ps1: waiting for another run to install Lute v$Version (lock $lockPath)")
                $said = $true
            }
            Start-Sleep -Milliseconds 500
        }
    }
}

# Fetches, checks and installs the binary; called with the lock held.
function Install-Lute {
    $work = Join-Path $tools (".lute-$Version-$Platform." + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $work | Out-Null
    try {
        [Console]::Error.WriteLine("scripts/lute.ps1: fetching Lute v$Version ($Asset)")
        $zip = Join-Path $work $Asset
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$Base/$Asset" -OutFile $zip
        } catch {
            [Console]::Error.WriteLine("scripts/lute.ps1: could not fetch $Base/${Asset}: $($_.Exception.Message)")
            exit 1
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
        # The work folder is inside .tools, on the same volume, so both are renames. Replace swaps the file in for the
        # one there ([NullString]::Value: no backup; a plain $null would reach .NET as an empty path).
        if (Test-Path -LiteralPath $bin) {
            [System.IO.File]::Replace($exe, $bin, [NullString]::Value)
        } else {
            [System.IO.File]::Move($exe, $bin)
        }
    } finally {
        Remove-Item -Recurse -Force -LiteralPath $work -ErrorAction SilentlyContinue
    }
}

if (-not (Test-Cached)) {
    $lock = Lock-Cache
    try {
        # Another run may have installed it while this one waited.
        if (-not (Test-Cached)) { Install-Lute }
    } finally {
        $lock.Dispose()
    }
}

if ($args.Count -ge 1 -and $args[0] -eq '--path') {
    Write-Output $bin
    exit 0
}
& $bin @args
exit $LASTEXITCODE
