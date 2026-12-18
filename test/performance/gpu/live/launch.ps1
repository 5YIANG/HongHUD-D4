param(
 [Parameter(Mandatory)][ValidatePattern('^[A-Za-z0-9_-]+$')][string]$Tag,
 [int]$GamePid=0,
 [int64]$Hwnd=0,
 [ValidateRange(1,90)][int]$Seconds=90,
 [switch]$MonitorOnly,
 [int]$OverlayPid=0,
 [switch]$Offline,
 [string]$Prototype=(Join-Path $env:TEMP 'honghud-gpu-8e28918')
)
$ErrorActionPreference='Stop'
if (!$Offline -and ($GamePid -le 0 -or $Hwnd -le 0)) {
    throw 'Provide the current game process ID and window handle'
}
if (!(Test-Path -LiteralPath "$PSScriptRoot/matcher.exe")) {
    throw 'Run the copy prepared by prepare-resident.ps1 -WithLive'
}
$old=(Resolve-Path -LiteralPath $Prototype).Path
$python=Join-Path $old 'venv/Scripts/python.exe'
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PYTHONUTF8='1'
$out=Join-Path $PSScriptRoot $Tag
$null=New-Item -ItemType Directory -Path $out
$params=@('-X','faulthandler','-u',"""$PSScriptRoot/measure.py""",'--out',"""$out""",'--old',"""$old""",'--pid',$GamePid,'--hwnd',$Hwnd,'--seconds',$Seconds)
if ($MonitorOnly){$params+=@('--monitor-only','--overlay-pid',$OverlayPid)}
if ($Offline){$params+='--offline'}
$child=Start-Process -FilePath $python -WindowStyle Hidden -WorkingDirectory $PSScriptRoot -PassThru -ArgumentList $params -RedirectStandardOutput "$out/stdout.log" -RedirectStandardError "$out/stderr.log"
if (-not $child.WaitForExit(($Seconds+4)*1000)) {
    New-Item -ItemType File -Path "$out/stop" -Force | Out-Null
    if (!$child.WaitForExit(4000)){ $child.Kill($true); throw "Unresponsive session $Tag" }
}
$child.Refresh()
[ordered]@{exit=$child.ExitCode;stderrBytes=(Get-Item "$out/stderr.log").Length;done=(Test-Path "$out/done")}|ConvertTo-Json -Compress|Tee-Object -FilePath "$out/result.json"
if ($child.ExitCode) {Get-Content -LiteralPath "$out/stderr.log" -Tail 15; throw 'Experiment failed'}
if (!$Offline -and !(Test-Path -LiteralPath "$out/done")) { throw 'Missing completion marker' }
