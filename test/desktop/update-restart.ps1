# Exercise the production restart handshake with a disposable Windows app.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/../../src/desktop/src/update.ps1"
$work = Join-Path ([IO.Path]::GetTempPath()) ("hud-restart-" + [guid]::NewGuid().ToString('N'))
$null = [IO.Directory]::CreateDirectory($work)
$package = Join-Path $work 'package'
$null = [IO.Directory]::CreateDirectory("$package/bin")
$env:HUD_ROOT = "$work/install"
$env:HUD_CURRENT = $env:HUD_ROOT
$env:HUD_CACHE = "$work/cache"
$env:HUD_BASE = 'https://test.invalid'
$env:HUD_VERSION = 'v1.0.0'
$env:HUD_MODE = 'install'
$null = [IO.Directory]::CreateDirectory($env:HUD_ROOT)
$null = [IO.Directory]::CreateDirectory($env:HUD_CACHE)
try {
    Add-Type -OutputAssembly "$package/HongHUD-D4.exe" -OutputType WindowsApplication -TypeDefinition @'
using System.IO;
class App {
    static void Main() {
        if (File.Exists("fail")) return;
        File.WriteAllText("ready","");
        System.Threading.Thread.Sleep(700);
    }
}
'@
    Copy-Item "$package/HongHUD-D4.exe" "$env:HUD_ROOT/HongHUD-D4.exe"
    foreach ($rel in 'bin/HongHUD-Overlay.exe','WebView2Loader.dll') { [IO.File]::WriteAllText("$package/$rel",'fixture') }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    function Manifest { @{version='v1.0.1';size=1;sha256='fixture'} }
    function Download($url,$file) { [IO.Compression.ZipFile]::CreateFromDirectory($package,$file) }
    function Report($state,$id) {
        if ($state -eq 'restart') {
            [IO.File]::WriteAllText("$env:HUD_ROOT/.honghud-updates/$id/approved",'')
            $testParent.Kill()
        }
    }
    $pointer = "$env:HUD_ROOT/.honghud-updates/active"
    foreach ($attempt in 1..3) {
        $testParent = Start-Process powershell.exe -ArgumentList '-NoProfile -Command Start-Sleep -Seconds 60' -WindowStyle Hidden -PassThru
        $env:HUD_PARENT = $testParent.Id
        try {
            if ($attempt -eq 3) {
                [IO.File]::WriteAllText("$package/fail",'')
                try { Run; throw 'Expected startup failure' } catch { if ($_ -notmatch 'New version failed to start') {throw} }
                if ([IO.File]::ReadAllText($pointer) -ne $active) { throw 'Failed update changed the pointer' }
                Start-Sleep -Milliseconds 900
                if (!(Test-Path "$env:HUD_CURRENT/ready")) {throw 'Previous application did not restart'}
            } else {
                Run
                $next = [IO.File]::ReadAllText($pointer)
                if ($next -eq $active -or !(Test-Path "$env:HUD_ROOT/.honghud-updates/$next/ready")) {throw 'No new active version'}
                $active = $next
            }
        } finally { if (!$testParent.HasExited) {$testParent.Kill()} }
    }
} finally {
    Start-Sleep -Milliseconds 800
    $expected = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
    if ([IO.Path]::GetDirectoryName($work) -eq $expected -and [IO.Path]::GetFileName($work) -match '^hud-restart-[0-9a-f]{32}$') {
        Remove-Item -LiteralPath $work -Recurse -Force
    }
}
