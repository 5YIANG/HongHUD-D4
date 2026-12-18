[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Lab,
    [Parameter(Mandatory)][string]$Prototype,
    [ValidateSet('history','profile','repeat1','repeat2','load')][string]$Run = 'history'
)
$ErrorActionPreference = 'Stop'
$work = Join-Path $Lab 'resident'
$python = Join-Path $Prototype 'venv/Scripts/python.exe'
$env:PYTHONUTF8 = '1'
$env:PYTHONDONTWRITEBYTECODE = '1'
$sets = @('tune')
if ($Run -notin 'history','load') { $sets += 'holdout' }
foreach ($split in $sets) {
    $out = Join-Path $work "$Run-$split"
    if ((Test-Path -LiteralPath $out) -or (Test-Path -LiteralPath "$out.jsonl")) {
        throw "Existing resident evidence $out"
    }
    $params = @{
        FilePath = $python
        ArgumentList = @('-X','faulthandler','-u',("""$PSScriptRoot/resident.py"""),
                         ("""$Lab"""),("""$Prototype"""),$split,$Run)
        WorkingDirectory = $work
        WindowStyle = 'Hidden'
        RedirectStandardOutput = "$out.jsonl"
        RedirectStandardError = "$out.err"
    }
    $start = Get-Date
    $test = Start-Process @params -PassThru
    if (!$test.WaitForExit(90000)) { $test.Kill(); throw "Timeout $Run $split" }
    $test.Refresh()
    [ordered]@{
        run = $Run
        split = $split
        exit = $test.ExitCode
        stderrBytes = (Get-Item -LiteralPath "$out.err").Length
        seconds = ((Get-Date) - $start).TotalSeconds
    } | ConvertTo-Json -Compress | Tee-Object -FilePath "$out.result.json"
    if ($test.ExitCode -ne 0) { throw "Failed $Run $split, inspect $out.err" }
}
