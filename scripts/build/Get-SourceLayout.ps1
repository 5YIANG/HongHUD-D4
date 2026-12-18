param([Parameter(Mandatory)][string]$Root)
# The launcher may point at a worktree predating the src/ migration.
$desktop = 'src/desktop'
$overlay = 'src/overlay'
$catalog = 'src/shared/catalog.json'
if (!(Test-Path -LiteralPath "$Root/src/desktop/Cargo.toml") -and
    !(Test-Path -LiteralPath "$Root/src/overlay/Cargo.toml")) {
    $desktop = 'desktop_native'
    $overlay = 'overlay_native'
    $catalog = 'shared/catalog.json'
    if (!(Test-Path -LiteralPath "$Root/$catalog")) { $catalog = "desktop_native/src/catalog.json" }
}
foreach ($file in "$desktop/Cargo.toml","$overlay/Cargo.toml",$catalog) {
    if (!(Test-Path -LiteralPath "$Root/$file" -PathType Leaf)) { throw "Missing source file: $Root/$file" }
}
[pscustomobject]@{ Desktop = $desktop; Overlay = $overlay; Catalog = $catalog }
