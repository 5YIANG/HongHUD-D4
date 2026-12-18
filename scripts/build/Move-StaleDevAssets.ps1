# Only retire files in the asset namespaces copied by Build-HongHUD.ps1.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Root, [string[]]$IconIds = @())
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $Root).Path
$dev = Join-Path $root 'dist/dev'
$assets = Join-Path $dev 'run/data/assets'
$archive = Join-Path $dev ('retired-assets-' + [guid]::NewGuid().ToString('N'))
foreach ($part in 'dist','dist/dev','dist/dev/run','dist/dev/run/data','dist/dev/run/data/assets','dist/dev/run/data/assets/ocr') {
    if ((Get-Item -LiteralPath (Join-Path $root $part) -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
        throw "Refusing linked directory: $part"
    }
}
$keep = @{}
foreach ($id in $IconIds) { $keep["$id.webp"] = $true }
foreach ($file in Get-ChildItem -LiteralPath $assets -File) {
    if ($file.Name -match '^\d+\.webp$') {
        if ($keep.ContainsKey($file.Name)) { continue }
    } elseif ($file.Name -like 'hub_*.webp') {
        if (Test-Path -LiteralPath "$root/data/assets/$($file.Name)" -PathType Leaf) { continue }
    } else { continue }
    [void][IO.Directory]::CreateDirectory($archive)
    Move-Item -LiteralPath $file.FullName -Destination $archive
}
foreach ($file in Get-ChildItem -LiteralPath "$assets/ocr" -File) {
    if (Test-Path -LiteralPath "$root/data/assets/ocr/$($file.Name)" -PathType Leaf) { continue }
    [void][IO.Directory]::CreateDirectory("$archive/ocr")
    Move-Item -LiteralPath $file.FullName -Destination "$archive/ocr"
}
