# PowerShell 7. Use a child pwsh process to keep toolchain and DLL paths local.
[CmdletBinding()]
param(
    [string]$CpuRuntime,
    [string]$SitePackages,
    [switch]$WithTimings,
    [switch]$PrepareOnly
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath "$PSScriptRoot/../../..").Path
$base = 'd97d59384e8966fefa8f7dbaf579328aea542a55'
$lab = Join-Path $env:TEMP "honghud-06-$([guid]::NewGuid())"
$src = Join-Path $lab 'src'
$null = New-Item -ItemType Directory -Path $src
Write-Host "Experiment directory $lab"
git -C $repo -c core.autocrlf=false archive --format=tar -o "$lab/src.tar" $base overlay_native data brand scripts
if ($LASTEXITCODE) { throw "Cannot export $base" }
tar -xf "$lab/src.tar" -C $src
if ($LASTEXITCODE) { throw 'Cannot extract archive' }
$patch = Get-Content -Raw -Encoding utf8 -LiteralPath "$PSScriptRoot/experiment.patch"
[IO.File]::WriteAllText("$lab/experiment.patch", $patch.Replace("`r`n", "`n"))
git -C $src apply "$lab/experiment.patch"
if ($LASTEXITCODE) { throw 'Cannot apply experiment patch' }
if ($PrepareOnly) { return }

if (!$CpuRuntime -or !$SitePackages) { throw 'Specify -CpuRuntime and -SitePackages' }
$runtimes = @{ cpu = $CpuRuntime; cuda = "$SitePackages/onnxruntime/capi" }
foreach ($arm in 'cpu','cuda') {
    $null = New-Item -ItemType Directory -Path "$lab/$arm"
    $runtime = $runtimes[$arm]
    foreach ($dll in 'onnxruntime.dll','onnxruntime_providers_shared.dll') {
        Copy-Item -LiteralPath "$runtime/$dll" -Destination "$lab/$arm"
    }
}
Copy-Item -LiteralPath "$($runtimes.cuda)/onnxruntime_providers_cuda.dll" -Destination "$lab/cuda"
$env:CARGO_TARGET_DIR = Join-Path $lab 'target'
cargo test --offline --locked --release --manifest-path "$src/overlay_native/Cargo.toml" --no-run
if ($LASTEXITCODE) { throw 'Compilation failed' }
$exe = @(Get-ChildItem -LiteralPath "$lab/target/release/deps" -Filter 'HongHUD_Overlay-*.exe')
if ($exe.Count -ne 1) { throw 'Expected one overlay test executable' }
foreach ($arm in 'cpu','cuda') {
    Copy-Item -LiteralPath $exe[0].FullName -Destination "$lab/$arm/replay.exe"
}

& "$PSScriptRoot/replay.ps1" -Lab $lab -SitePackages $SitePackages
if ($WithTimings) {
    & "$PSScriptRoot/replay.ps1" -Lab $lab -SitePackages $SitePackages -Timing
}
