param(
    [string]$Cache = (Join-Path ([IO.Path]::GetTempPath()) 'honghud-native-spike'),
    [string]$Version,
    [switch]$StageOnly,
    [switch]$Offline,
    [string]$HellwyrmAtlas,
    [string]$DevelopmentRoot
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = (Resolve-Path "$PSScriptRoot/../..").Path
if ($DevelopmentRoot) {
    if (!$StageOnly -or $Offline -or $HellwyrmAtlas) { throw 'Development requires the local stage-only profile.' }
    $root = (Resolve-Path -LiteralPath $DevelopmentRoot).Path
}
$layout = & "$PSScriptRoot/Get-SourceLayout.ps1" -Root $root
if (!$Version) {
    $package = Select-String -LiteralPath "$root/$($layout.Desktop)/Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (!$package) { throw 'Missing desktop package version.' }
    $Version = 'v' + $package.Matches[0].Groups[1].Value
}
$catalogPath = "$root/$($layout.Catalog)"
# A stale development copy must never stand in for a missing source asset.
$requiredAssets = @('ocr/tiny_det.onnx','ocr/tiny_rec.onnx','ocr/tiny_dict.txt','ocr/LICENSE-APACHE')
$hubNames = @('hub_basic.webp','hub_core.webp','hub_defensive.webp','hub_brawling.webp','hub_weapon_mastery.webp','hub_ultimate.webp')
foreach ($name in $requiredAssets) {
    if (!(Test-Path -LiteralPath "$root/data/assets/$name" -PathType Leaf)) { throw "Missing required asset: $name" }
}
$catalog = Get-Content -LiteralPath $catalogPath -Raw -Encoding UTF8 | ConvertFrom-Json
$iconIds = @($catalog.icons.PSObject.Properties | ForEach-Object Value | Sort-Object -Unique)
if (!$iconIds.Count) { throw 'Missing skill category icons in catalog' }
$skillIcons = foreach ($name in $hubNames + @($iconIds | ForEach-Object { "$_.webp" })) {
    if ($name -notin $hubNames -and $name -cnotmatch '^[0-9]+[.]webp$') { throw "Invalid skill icon: $name" }
    $file = Join-Path $root "data/assets/$name"
    # The launcher may target a checkout predating bundled numeric frames.
    if ($DevelopmentRoot -and $name -notin $hubNames -and !(Test-Path -LiteralPath $file -PathType Leaf)) {
        $file = Join-Path $PSScriptRoot "../../data/assets/$name"
    }
    if (!(Test-Path -LiteralPath $file -PathType Leaf)) { throw "Missing skill icon: $name" }
    $bytes = [IO.File]::ReadAllBytes($file)
    if ($bytes.Length -lt 20 -or [Text.Encoding]::ASCII.GetString($bytes,0,4) -cne 'RIFF' -or
        [Text.Encoding]::ASCII.GetString($bytes,8,4) -cne 'WEBP' -or [BitConverter]::ToUInt32($bytes,4) -ne ($bytes.Length - 8)) {
        throw "Invalid WebP: $name"
    }
    $file
}
$dist = Join-Path $root 'dist'
$stage = Join-Path $dist ('stage-' + [guid]::NewGuid().ToString('N'))
if ($DevelopmentRoot) { $stage = Join-Path $dist 'dev/run' }
$bin = Join-Path $stage 'bin'
$licenses = Join-Path $stage 'licenses'
foreach ($dir in $Cache,$bin,$licenses) { [void](New-Item -ItemType Directory -Force $dir) }
function Get-Archive($name,$url,$hash) {
    $path = Join-Path $Cache $name
    if (!(Test-Path -LiteralPath $path)) {
        & curl.exe -fsSL --retry 2 --max-time 600 $url -o "$path.pending"
        if ($LASTEXITCODE) { throw "Download failed: $name" }
        Move-Item -LiteralPath "$path.pending" -Destination $path -Force
    }
    if ((Get-FileHash -LiteralPath $path).Hash -ne $hash) { throw "Archive checksum mismatch: $name" }
    $path
}
$env:HONGHUD_VERSION = $Version
function Build-ReleaseBinary([string]$manifest) {
    # Cargo invokes rustc in the crate directory. Remap absolute paths from
    # dependencies, generated files and panic locations before linking.
    $previous = $env:CARGO_ENCODED_RUSTFLAGS
    $flags = @()
    if ($previous) { $flags += $previous }
    elseif ($env:RUSTFLAGS) { $flags += $env:RUSTFLAGS -split '\s+' | Where-Object { $_ } }
    $prefixes = @($env:USERPROFILE, $env:CARGO_HOME, $env:RUSTUP_HOME, $root)
    foreach ($prefix in $prefixes) {
        if ($prefix) { $flags += "--remap-path-prefix=$prefix=." }
    }
    try {
        $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
        & cargo build --release --locked --manifest-path $manifest
        if ($LASTEXITCODE) { throw "Build failed: $manifest" }
    } finally {
        $env:CARGO_ENCODED_RUSTFLAGS = $previous
    }
}
foreach ($project in $layout.Desktop,$layout.Overlay) {
    if ($DevelopmentRoot) {
        $log = Join-Path $dist "dev/$(Split-Path $project -Leaf).log"
        Write-Host "  $project"
        $build = Start-Process -FilePath (Get-Command cargo.exe).Source -WindowStyle Hidden -Wait -PassThru `
            -ArgumentList 'build','--release','--locked','--manifest-path',('"' + "$root/$project/Cargo.toml" + '"') `
            -RedirectStandardError $log
        if ($build.ExitCode -ne 0) {
            Get-Content -LiteralPath $log -Tail 30 -Encoding UTF8 | Out-Host
            throw "编译失败，已停止启动。完整日志：$log"
        }
    } else {
        Build-ReleaseBinary "$root/$project/Cargo.toml"
    }
}
if ($DevelopmentRoot) {
    $out = Join-Path $env:CARGO_TARGET_DIR 'release'
    $stamp = Join-Path $dist 'dev/ready.txt'
    # Verify the actual inputs and the staged runtime, including generated map indexes.
    $inputs = @(
        $PSCommandPath, "$PSScriptRoot/Move-StaleDevAssets.ps1", "$out/HongHUD-D4.exe", "$out/HongHUD-Overlay.exe",
        "$root/$($layout.Desktop)/Cargo.lock", $catalogPath,
        "$root/docs/player-guide.md", "$root/brand/honghud-preview.png", "$root/LICENSE", "$root/NOTICE.md"
        $skillIcons
        Get-ChildItem "$root/data/assets/ocr","$root/data/hellwyrm" -File -Recurse | ForEach-Object FullName
    )
    function Get-DevFingerprint {
        $files = @($inputs) + @(Get-ChildItem -LiteralPath $stage -File -Recurse | ForEach-Object FullName)
        ($files | Sort-Object | ForEach-Object { "$_ $((Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash)" }) -join [Environment]::NewLine
    }
    if ((Test-Path -LiteralPath $stamp) -and [IO.File]::ReadAllText($stamp) -ceq (Get-DevFingerprint)) {
        Write-Output "开发运行目录已校验，复用现有文件。"
        return
    }
    if (Test-Path -LiteralPath $stamp) { Remove-Item -LiteralPath $stamp }
    Copy-Item -LiteralPath "$out/HongHUD-D4.exe" -Destination $stage -Force
    Copy-Item -LiteralPath "$out/HongHUD-Overlay.exe" -Destination $bin -Force
} else {
    Copy-Item "$root/$($layout.Desktop)/target/release/HongHUD-D4.exe" $stage
    Copy-Item "$root/$($layout.Overlay)/target/release/HongHUD-Overlay.exe" "$bin/HongHUD-Overlay.exe"
}
$hostTarget = ((& rustc -vV) | Select-String '^host:').ToString().Split(' ')[1].Trim()
$meta = (& cargo metadata --locked --format-version 1 --filter-platform $hostTarget --manifest-path "$root/$($layout.Desktop)/Cargo.toml") | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Cargo metadata failed' }
$loader = $meta.packages | Where-Object name -eq 'webview2-com-sys' | Select-Object -First 1
Copy-Item (Join-Path (Split-Path $loader.manifest_path) 'x64/WebView2Loader.dll') $stage
if ($Offline) {
    $ver='158.0.4370.61'
    $cab=Get-Archive 'webview-fixed.cab' "https://msedge.sf.dl.delivery.mp.microsoft.com/filestreamingservice/files/fb04cb1e-4719-4b6d-adbd-c0733f160944/Microsoft.WebView2.FixedVersionRuntime.$ver.x64.cab" '46F5D06FA2D0709513F0E92DF5ECE1D95ACD22B2748BB17385BD35E8B0514567'
    $extract=Join-Path $Cache ('extract-'+[guid]::NewGuid().ToString('N'))
    [void](New-Item -ItemType Directory $extract)
    & expand.exe '-F:*' $cab $extract | Out-Null
    if ($LASTEXITCODE) { throw 'Fixed runtime extraction failed' }
    $source=(Resolve-Path "$extract/Microsoft.WebView2.FixedVersionRuntime.$ver.x64").Path
    if ((Split-Path $source) -ne (Resolve-Path $extract).Path) { throw 'Unexpected runtime path' }
    Move-Item -LiteralPath $source -Destination "$stage/WebView2"
}
$ort=Get-Archive 'ort-1.32.0.nupkg' 'https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime/1.32.0/microsoft.ml.onnxruntime.1.32.0.nupkg' 'A9150BC2992CBBB6722070DA9910E1FFA989A8BFC67BDD5BB8E745CA755641DB'
$pkg=[IO.Compression.ZipFile]::OpenRead($ort)
try {
    foreach($file in 'onnxruntime.dll','onnxruntime_providers_shared.dll') {
        [IO.Compression.ZipFileExtensions]::ExtractToFile($pkg.GetEntry("runtimes/win-x64/native/$file"),"$bin/$file",$true)
    }
    foreach($file in 'LICENSE','ThirdPartyNotices.txt') {
        [IO.Compression.ZipFileExtensions]::ExtractToFile($pkg.GetEntry($file),"$licenses/onnxruntime-$file",$true)
    }
} finally {$pkg.Dispose()}
foreach($name in 'msvcp140','msvcp140_1','vcruntime140','vcruntime140_1') {
    $crt = Join-Path ([Environment]::SystemDirectory) "$name.dll"
    if ((Get-AuthenticodeSignature $crt).Status -ne 'Valid') { throw "Missing signed Microsoft VC runtime: $name" }
    Copy-Item $crt $bin
}
$assets=New-Item -ItemType Directory -Force "$stage/data/assets"
$atlasDir = Join-Path $stage 'data/hellwyrm'
$bundledAtlas = !$HellwyrmAtlas
if ($bundledAtlas) { $HellwyrmAtlas = Join-Path $root 'data/hellwyrm' }
$atlasHashes = @{
    'zones.json' = 'AE41B0F3F605498EC29B710BDA650E21D131F60984CB4B4E58CD97876422AAFB'
    'terrain.bin' = '5CCA037C6D66DE71CCF92E124F36EBA820BEF3E2BFBB7A492B0D4A99DE7F8483'
}
[void](New-Item -ItemType Directory -Force $atlasDir)
foreach ($name in $atlasHashes.Keys) {
    $sourceFile = Get-Item -LiteralPath (Join-Path $HellwyrmAtlas $name)
    $limit = if ($name -eq 'zones.json') { 128KB } else { 1MB }
    if ($sourceFile.PSIsContainer -or !$sourceFile.Length -or $sourceFile.Length -gt $limit) {
        throw "Invalid atlas file: $name"
    }
    Copy-Item -LiteralPath $sourceFile.FullName -Destination $atlasDir
    if ($bundledAtlas -and (Get-FileHash -LiteralPath (Join-Path $atlasDir $name)).Hash -ne $atlasHashes[$name]) {
        throw "Bundled atlas checksum mismatch: $name"
    }
}
$prepare = Start-Process -FilePath "$bin/HongHUD-Overlay.exe" -WindowStyle Hidden -Wait -PassThru -ArgumentList @('--prepare-hellwyrm-index', ('"' + $atlasDir + '"'))
if ($prepare.ExitCode -ne 0) { throw 'Could not prepare map indexes' }
& "$PSScriptRoot/Test-HellwyrmPayload.ps1" -Stage $stage
Copy-Item "$root/data/assets/ocr" $assets -Recurse -Force
foreach ($file in $skillIcons) { Copy-Item -LiteralPath $file -Destination $assets -Force }
[void](New-Item -ItemType Directory -Force "$stage/brand")
Copy-Item "$root/brand/honghud-preview.png" "$stage/brand"
Copy-Item "$root/LICENSE" $stage
Copy-Item "$root/NOTICE.md" $stage
Copy-Item "$root/docs/player-guide.md" "$stage/使用说明.md"
if ($DevelopmentRoot) {
    & "$PSScriptRoot/Move-StaleDevAssets.ps1" -Root $root -IconIds $iconIds
    [IO.File]::WriteAllText($stamp, (Get-DevFingerprint))
    Write-Output $stage
    return
}
Copy-Item "$root/packaging/windows/Start-HongHUD.bat" $stage
[IO.File]::WriteAllText("$dist/last-build.txt",$stage)
if($StageOnly){Write-Output $stage;return}
$zipName = if ($Offline) { "HongHUD-D4-$Version-test-windows-x64-offline.zip" } else { "HongHUD-D4-$Version-test-windows-x64.zip" }
$zip=Join-Path $dist $zipName
& "$PSScriptRoot/../release/Compress-HongHUD.ps1" -Stage $stage -Zip $zip -Offline:$Offline
