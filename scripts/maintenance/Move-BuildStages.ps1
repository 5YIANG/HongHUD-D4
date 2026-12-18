# Move old staging directories out of dist without deleting their contents.
[CmdletBinding()]
param([switch]$Apply)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/../..").Path
$dist = Join-Path $root 'dist'
$local = Join-Path $root '.local'
$archive = Join-Path $local 'build-stages'
foreach ($path in $dist,$local,$archive) {
    if ((Test-Path -LiteralPath $path) -and
        ((Get-Item -Force -LiteralPath $path).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Refusing linked path: $path"
    }
}
$marker = Join-Path $dist 'last-build.txt'
$latest = (Resolve-Path -LiteralPath ([IO.File]::ReadAllText($marker).Trim())).Path
if ((Split-Path $latest -Parent) -ne $dist) { throw "Unexpected last build: $latest" }
$limit = (Get-Date).AddDays(-1)
foreach ($stage in Get-ChildItem -LiteralPath $dist -Directory) {
    if ($stage.Name -cnotmatch '^stage-[a-f0-9]{32}$' -or $stage.FullName -eq $latest -or
        $stage.LastWriteTime -gt $limit -or ($stage.Attributes -band [IO.FileAttributes]::ReparsePoint)) { continue }
    $source = (Resolve-Path -LiteralPath $stage.FullName).Path
    $target = Join-Path $archive $stage.Name
    if ((Split-Path $source -Parent) -ne $dist -or (Test-Path -LiteralPath $target)) { continue }
    $files = Get-ChildItem -LiteralPath $source -Recurse -Force
    if ($files | Where-Object { $_.LastWriteTime -gt $limit -or ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) }) { continue }
    if (Get-Process -Name 'HongHUD-D4','HongHUD-Overlay' -ErrorAction SilentlyContinue |
        Where-Object { !$_.Path -or $_.Path.StartsWith("$source\", [StringComparison]::OrdinalIgnoreCase) }) { continue }
    if (!$Apply) { Write-Output "Would archive $source"; continue }
    if ([IO.File]::ReadAllText($marker).Trim() -ne $latest) { throw 'Last build changed' }
    [void][IO.Directory]::CreateDirectory($archive)
    [IO.Directory]::Move($source, $target)
    Write-Output "Archived $target"
}
