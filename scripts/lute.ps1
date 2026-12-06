# The pinned Lute for Windows PowerShell: scripts/lute.sh's counterpart (same version, digest, cache and rules).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/lute.ps1 --path            print the binary's path
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/lute.ps1 <lute args...>    run it
#
# Nothing but the pinned asset is fetched; a digest mismatch refuses to run, and only `lute.exe` is taken from the
# archive, which is unpacked into a fresh, empty folder.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$Version = '1.0.0'
$Base = "https://github.com/luau-lang/lute/releases/download/v$Version"
# The release's own digest (its metadata) for its one Windows asset.
$Asset = 'lute-windows-x86_64.zip'
$Sha = '4f5de7cb1844d0df4e5796ad08d485ce7b6c35f7ba8d54046c7e7a12e7c28d92'

$onWindows = ($PSVersionTable.PSEdition -eq 'Desktop') -or $IsWindows
$arch = $env:PROCESSOR_ARCHITECTURE
if (-not $onWindows -or $arch -ne 'AMD64') {
    [Console]::Error.WriteLine("scripts/lute.ps1: Lute v$Version has no Windows release binary for this host ($arch); it is published for Windows x86_64 (use scripts/lute.sh on Linux and macOS)")
    exit 2
}

$repo = Split-Path -Parent $PSScriptRoot
$tools = Join-Path $repo 'target\tools'
$dir = Join-Path $tools "lute-$Version"
$bin = Join-Path $dir 'lute.exe'
$stamp = "$bin.sha256"

function Get-Digest([string]$Path) { (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant() }

function Install-Lute {
    New-Item -ItemType Directory -Force -Path $tools | Out-Null
    $work = Join-Path $tools (".lute-$Version." + [guid]::NewGuid().ToString('N'))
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
        $install = Join-Path $work 'install'
        New-Item -ItemType Directory -Path $unpacked, $install | Out-Null
        Expand-Archive -LiteralPath $zip -DestinationPath $unpacked
        $exe = Join-Path $unpacked 'lute.exe'
        if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
            [Console]::Error.WriteLine("scripts/lute.ps1: $Asset has no lute.exe at its top level")
            exit 1
        }
        Move-Item -LiteralPath $exe -Destination (Join-Path $install 'lute.exe')
        Set-Content -LiteralPath (Join-Path $install 'lute.exe.sha256') -Value (Get-Digest (Join-Path $install 'lute.exe')) -NoNewline
        # Another run may have installed it meanwhile: keep the first, which was checked the same way.
        if (-not (Test-Path -LiteralPath $dir)) {
            try { Move-Item -LiteralPath $install -Destination $dir } catch { if (-not (Test-Path -LiteralPath $bin)) { throw } }
        }
    } finally {
        Remove-Item -Recurse -Force -LiteralPath $work -ErrorAction SilentlyContinue
    }
}

# A cached binary is used only if it is still the one that was checked when it was installed.
$valid = (Test-Path -LiteralPath $bin) -and (Test-Path -LiteralPath $stamp) -and
    ((Get-Digest $bin) -eq (Get-Content -Raw -LiteralPath $stamp).Trim())
if (-not $valid) {
    Remove-Item -Recurse -Force -LiteralPath $dir -ErrorAction SilentlyContinue
    Install-Lute
}

if ($args.Count -ge 1 -and $args[0] -eq '--path') {
    Write-Output $bin
    exit 0
}
& $bin @args
exit $LASTEXITCODE
