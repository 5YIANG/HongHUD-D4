# Reuse the exact release executable from run.ps1 in new output directories.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Lab,
    [Parameter(Mandatory)][string]$SitePackages,
    [switch]$Timing
)
$ErrorActionPreference = 'Stop'
$src = Join-Path $Lab 'src'
$nv = (Get-ChildItem -LiteralPath "$SitePackages/nvidia" -File -Recurse -Filter '*.dll').DirectoryName | Sort-Object -Unique
$env:PATH = ($nv -join ';') + ';' + $env:PATH
$env:CUDA_CACHE_PATH = Join-Path $Lab 'cuda_cache'

function Invoke-ReplayRound([string]$Run, [string[]]$Order) {
    $results = Join-Path $Lab "bench/$Run"
    $null = New-Item -ItemType Directory -Path $results
    foreach ($pair in $Order) {
        $arm, $split = $pair.Split('-')
        if ($arm -eq 'cuda') {
            $env:D4_EXPERIMENT_CUDA = '1'
        } else {
            Remove-Item Env:D4_EXPERIMENT_CUDA -ErrorAction SilentlyContinue
        }
        $dir = Join-Path $results $pair
        $null = New-Item -ItemType Directory -Path $dir
        $env:D4_PERF_LOG = Join-Path $dir 'perf.jsonl'
        if ($Timing) {
            Remove-Item Env:D4_EXPERIMENT_PROFILE -ErrorAction SilentlyContinue
        } else {
            $env:D4_EXPERIMENT_PROFILE = $dir
        }
        $start = Get-Date
        $params = @{
            FilePath = "$Lab/$arm/replay.exe"
            WindowStyle = 'Hidden'
            WorkingDirectory = "$src/overlay_native"
            ArgumentList = @('--exact', "equipment_replay::baseline::$split", '--ignored', '--nocapture')
            RedirectStandardOutput = "$dir/test.out"
            RedirectStandardError = "$dir/test.err"
        }
        $test = Start-Process @params -PassThru
        if (!$test.WaitForExit(35000)) { $test.Kill(); throw "Timeout $pair" }
        $test.Refresh()
        [ordered]@{
            arm = $arm
            split = $split
            exit = $test.ExitCode
            seconds = ((Get-Date) - $start).TotalSeconds
            profiles = !$Timing
            startedUtc = $start.ToUniversalTime().ToString("o")
        } | ConvertTo-Json -Compress | Tee-Object -FilePath "$dir/result.json"
        if ($test.ExitCode -ne 0) { throw "Failed $pair, inspect $dir/test.err" }
    }
}

$first = @('cpu-tune','cuda-tune','cuda-holdout','cpu-holdout')
if ($Timing) {
    if (!(Test-Path -LiteralPath "$Lab/bench/pair1" -PathType Container)) {
        throw 'Expected the device placement run from run.ps1 in the same directory'
    }
    foreach ($run in 'timing1','timing2') {
        if (Test-Path -LiteralPath "$Lab/bench/$run") { throw "Existing results in bench/$run" }
    }
    $second = @('cuda-tune','cpu-tune','cpu-holdout','cuda-holdout')
    Invoke-ReplayRound -Run 'timing1' -Order $first
    Invoke-ReplayRound -Run 'timing2' -Order $second
    node "$PSScriptRoot/check.cjs" $Lab --timing
} else {
    Invoke-ReplayRound -Run 'pair1' -Order $first
    node "$PSScriptRoot/check.cjs" $Lab
}
if ($LASTEXITCODE) { throw 'Could not verify replay output' }
