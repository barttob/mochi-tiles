<#
.SYNOPSIS
Brings this project's copy of Mochi Shell's shared code up to date.

.DESCRIPTION
Replaces mochi\ (the shared crates, fonts and brand, compiled as they are), look\src\theme.rs (how Mochi turns [glaze]
into a theme) and reference\ (Mochi's own code and decisions to learn from, never compiled) with those of a Mochi
checkout, and writes what they came from to mochi\REVISION. Nothing in those places is edited by hand, so nothing is
lost. Afterwards build and test: a changed interface shows as a compile error.

.PARAMETER From
A Mochi checkout. Without it, the dev branch is fetched from GitHub into a temporary folder.

.EXAMPLE
scripts/sync-mochi.ps1 -From D:\DEV\mochi
#>
param([string]$From = '')

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$fetched = $null
if (-not $From) {
    $fetched = Join-Path ([System.IO.Path]::GetTempPath()) "mochi-sync-$PID"
    git clone --quiet --depth 1 --branch dev https://github.com/barttob/mochi.git $fetched
    if ($LASTEXITCODE -ne 0) { throw 'cannot fetch Mochi from GitHub; pass -From with a checkout' }
    $From = $fetched
}

try {
    $From = (Resolve-Path $From).Path
    if (-not (Test-Path (Join-Path $From 'core\mochi-core\Cargo.toml'))) { throw "$From is not a Mochi checkout" }

    # Checked before anything here is removed.
    $wanted = @(Get-Content (Join-Path $PSScriptRoot 'reference.txt') |
        ForEach-Object { $_.Trim() } | Where-Object { $_ -and -not $_.StartsWith('#') })
    $shared = 'core\mochi-core', 'core\mochi-glaze', 'core\mochi-ui', 'core\mochi-windows', 'assets\fonts', 'assets\brand'
    $missing = @($shared + $wanted + 'app\src\theme.rs' | Where-Object { -not (Test-Path (Join-Path $From $_)) })
    if ($missing) { throw "Mochi no longer has: $($missing -join ', '). Update scripts\reference.txt or this script." }

    foreach ($name in 'mochi', 'reference') {
        $folder = Join-Path $root $name
        if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
    }
    function Copy-Part($Path, $To) {
        $target = Join-Path $To $Path
        New-Item -ItemType Directory -Force (Split-Path -Parent $target) | Out-Null
        Copy-Item (Join-Path $From $Path) $target -Recurse -Force
    }
    foreach ($path in $shared) { Copy-Part $path (Join-Path $root 'mochi') }
    foreach ($path in $wanted) { Copy-Part $path (Join-Path $root 'reference') }
    # Under another name: coding agents would take a second AGENTS.md for this project's own rules.
    Copy-Item (Join-Path $From 'AGENTS.md') (Join-Path $root 'reference\mochi-guidelines.md')
    Copy-Item (Join-Path $From 'LICENSE') (Join-Path $root 'mochi\LICENSE')
    Copy-Item (Join-Path $From 'app\src\theme.rs') (Join-Path $root 'look\src\theme.rs')

    $commit = git -C $From rev-parse HEAD
    if (git -C $From status --porcelain --untracked-files=no) { $commit = "$commit (with uncommitted changes)" }
    $text = "https://github.com/barttob/mochi`n$commit`n"
    [System.IO.File]::WriteAllText((Join-Path $root 'mochi\REVISION'), $text)

    # The shared crates take these versions from the workspace they are in.
    $names = 'windows', 'windows-core', 'windows-numerics', 'serde', 'toml'
    function Get-Versions($Folder) {
        Get-Content (Join-Path $Folder 'Cargo.toml') | Where-Object { $_ -match '^([a-z-]+)\s*=' -and $names -contains $Matches[1] }
    }
    $theirs, $ours = (Get-Versions $From), (Get-Versions $root)
    foreach ($line in $theirs) { if ($ours -notcontains $line) { Write-Warning "Mochi's Cargo.toml has: $line" } }
    Write-Host "Mochi at $commit"
} finally {
    if ($fetched -and (Test-Path $fetched)) { Remove-Item $fetched -Recurse -Force }
}
