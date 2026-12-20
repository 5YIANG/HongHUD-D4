param(
    [Parameter(Mandatory)][string]$Package,
    [switch]$Offline
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$layout = & "$root/scripts/build/Get-SourceLayout.ps1" -Root $root
$catalog = Get-Content "$root/$($layout.Catalog)" -Raw -Encoding UTF8 | ConvertFrom-Json
$required = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($name in @(
    'Start-HongHUD.bat','HongHUD-D4.exe','WebView2Loader.dll','LICENSE','NOTICE.md','使用说明.md',
    'brand/honghud-preview.png','bin/HongHUD-Overlay.exe','bin/onnxruntime.dll',
    'bin/onnxruntime_providers_shared.dll','bin/msvcp140.dll','bin/msvcp140_1.dll',
    'bin/vcruntime140.dll','bin/vcruntime140_1.dll','licenses/onnxruntime-LICENSE',
    'licenses/onnxruntime-ThirdPartyNotices.txt','data/assets/ocr/LICENSE-APACHE',
    'data/assets/ocr/tiny_det.onnx','data/assets/ocr/tiny_rec.onnx','data/assets/ocr/tiny_dict.txt',
    'data/hellwyrm/zones.json','data/hellwyrm/terrain.bin','data/hellwyrm/terrain-2.idx','data/hellwyrm/terrain-3.idx'
)) { [void]$required.Add($name) }
foreach ($hub in 'basic','core','defensive','brawling','weapon_mastery','ultimate') {
    [void]$required.Add("data/assets/hub_$hub.webp")
}
foreach ($id in $catalog.icons.PSObject.Properties.Value) {
    [void]$required.Add("data/assets/$id.webp")
}

# Read fixture identities only in the packaging process. Hex pixels and game
# SNOs may contain the same digits, so match complete identifiers only.
$samples = Get-Content "$root/test/baselines/mercenary-11.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$ids = $samples.plans | ForEach-Object { [regex]::Escape($_.bd) }
$guide = '(?<![A-Za-z0-9])(' + ($ids -join '|') + ')(?![A-Za-z0-9])'
$local = '(?i)[a-z]:[\\/]+(Users|Documents and Settings)[\\/]|[\\/]\.local[\\/]|[\\/]target[\\/]debug[\\/]'
$paths = @($root, $env:USERPROFILE, $env:CARGO_HOME, $env:RUSTUP_HOME) | Where-Object { $_ }
function Test-LocalContent([string]$text) {
    if ($text -cmatch $guide -or $text -match $local) { return $true }
    foreach ($path in $paths) {
        if ($text.IndexOf($path, [StringComparison]::OrdinalIgnoreCase) -ge 0) { return $true }
    }
    return $false
}
$archive = [IO.Compression.ZipFile]::OpenRead($Package)
try {
    foreach ($entry in $archive.Entries) {
        $name = $entry.FullName.Replace('\','/')
        if ($Offline -and $name.StartsWith('WebView2/') -and
            $name -notmatch '(^|/)(\.{1,2}|User Data|\.local)/|\.(pdb|log|guide|jsonl)$') { continue }
        if (!$required.Remove($name) -or !$entry.Length) { throw "Unexpected or empty release file: $name" }
        if ($name -notmatch '(^|/)HongHUD-[^/]+\.exe$|\.(md|bat|json)$') { continue }
        $reader = [IO.StreamReader]::new($entry.Open(), [Text.Encoding]::UTF8)
        try { $text = $reader.ReadToEnd() } finally { $reader.Dispose() }
        if ((Test-LocalContent $text) -or
            ($name.EndsWith('.exe') -and (Test-LocalContent $text.Replace([string][char]0, '')))) {
            throw "Local data in release file: $name"
        }
    }
    if ($required.Count) { throw "Missing release files: $($required -join ', ')" }
} finally {
    $archive.Dispose()
}
