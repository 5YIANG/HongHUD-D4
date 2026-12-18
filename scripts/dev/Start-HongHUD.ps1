[CmdletBinding()]
param(
    [string]$Source,
    [switch]$BuildOnly
)
$ErrorActionPreference = 'Stop'
$checkout = (Resolve-Path -LiteralPath "$PSScriptRoot/../..").Path
$pin = Join-Path $checkout '.local/dev-source.txt'
if (!$Source) {
    $Source = $checkout
    if (Test-Path -LiteralPath $pin) {
        $Source = [IO.File]::ReadAllText($pin).Trim()
        if (!$Source -or ![IO.Path]::IsPathRooted($Source)) { throw "开发工作区路径无效：$pin" }
    }
}
$root = (Resolve-Path -LiteralPath $Source).Path
$layout = & "$PSScriptRoot/../build/Get-SourceLayout.ps1" -Root $root
$devHome = Join-Path $env:LOCALAPPDATA 'HongHUD-Dev'
$tools = Join-Path $devHome 'tools'
$dir = Join-Path $root 'dist/dev'
[void](New-Item -ItemType Directory -Force -Path $dir)
try {
    $lock = [IO.File]::Open("$dir/launch.lock",'OpenOrCreate','ReadWrite','None')
} catch { throw '已有开发启动任务正在运行，请等待它完成。' }
$previous = @{}
foreach ($name in 'Path','WINDRES_PREPROCESSOR','CARGO_TARGET_DIR','CARGO_PROFILE_RELEASE_LTO',
    'CARGO_PROFILE_RELEASE_INCREMENTAL','CARGO_PROFILE_RELEASE_CODEGEN_UNITS','HONGHUD_UPDATE_BASE',
    'HONGHUD_UPDATE_PUBLIC_KEY','HONGHUD_VERSION') {
    $previous[$name] = [Environment]::GetEnvironmentVariable($name)
}
try {
    Push-Location -LiteralPath $root
    if (Test-Path -LiteralPath $tools) {
        $env:Path = "$tools;$env:Path"
        if (!$env:WINDRES_PREPROCESSOR -and (Test-Path -LiteralPath "$tools/cpp-passthrough.exe")) {
            $env:WINDRES_PREPROCESSOR = "$tools/cpp-passthrough.exe"
        }
    }
    $versionLine = Select-String -LiteralPath "$root/$($layout.Desktop)/Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (!$versionLine) { throw "无法从 $root/$($layout.Desktop)/Cargo.toml 读取版本号。" }
    $version = $versionLine.Matches[0].Groups[1].Value
    $commit = 'local'
    $branch = 'local'
    if ((Get-Command git.exe -ErrorAction SilentlyContinue) -and (Test-Path -LiteralPath "$root/.git")) {
        $commit = & git.exe rev-parse --short HEAD
        if ($LASTEXITCODE) { throw '无法读取当前 Git 提交。' }
        $branch = & git.exe rev-parse --abbrev-ref HEAD
        $changes = & git.exe status --porcelain --untracked-files=normal
        if ($LASTEXITCODE) { throw '无法读取当前 Git 状态。' }
        if ($changes) { $commit += '.dirty' }
    }
    $version = "v$version-dev.$commit"
    Write-Host "HongHUD 开发版  $version  [$branch]" -ForegroundColor Cyan
    Write-Host "入口  $checkout"
    Write-Host "源码  $root"
    if (!$BuildOnly) {
        $busy = Get-Process -Name 'HongHUD-D4','HongHUD-Overlay' -ErrorAction SilentlyContinue
        if ($busy) {
            $busy | ForEach-Object { Write-Host "$($_.ProcessName)  $($_.Path)" }
            throw '助手已在运行。请退出原窗口再启动，避免两个版本同时使用游戏浮层。'
        }
    }
    $env:CARGO_TARGET_DIR = Join-Path $root 'dist/dev-target'
    $env:CARGO_PROFILE_RELEASE_LTO = 'false'
    $env:CARGO_PROFILE_RELEASE_INCREMENTAL = 'true'
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'
    $env:HONGHUD_UPDATE_BASE = ''
    $env:HONGHUD_UPDATE_PUBLIC_KEY = ''
    Write-Host '检查并增量编译桌面端、悬浮层。首次编译耗时较长，请勿关闭窗口。'
    $stage = Join-Path $dir 'run'
    $exe = Join-Path $stage 'HongHUD-D4.exe'
    if (Test-Path -LiteralPath "$stage/.honghud-updates/active") { throw '开发目录中存在更新跳转，已停止启动。' }
    & "$PSScriptRoot/../build/Build-HongHUD.ps1" -StageOnly -DevelopmentRoot $root -Cache "$devHome/cache" -Version $version | Out-Host
    if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "缺少开发程序：$exe" }
    if (!$BuildOnly) {
        Write-Host "启动  $exe" -ForegroundColor Green
        $app = Start-Process -FilePath $exe -WorkingDirectory $stage -PassThru
        if ($app.WaitForExit(1000)) { throw "桌面程序提前退出，退出码 $($app.ExitCode)" }
    }
} finally {
    $lock.Dispose()
    Pop-Location
    foreach ($name in $previous.Keys) { [Environment]::SetEnvironmentVariable($name, $previous[$name]) }
}
