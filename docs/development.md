# 本地开发与启动

日常只使用 `Start-HongHUD.bat`。源码目录会自动编译并启动，完整解压的 ZIP 直接运行同目录程序。切换版本或重新编译前先退出助手。关闭桌面窗口时，它会通知自己启动的悬浮层退出。

## 工程入口

| 用途 | 目录 |
| --- | --- |
| 桌面端与内嵌页面 | [src/desktop](../src/desktop/) 和 [web](../src/desktop/web/) |
| 悬浮层、识别和引导 | [src/overlay](../src/overlay/) |
| 共享模型、协议和编译支持 | [src/shared](../src/shared/README.md) 和 [src/build-support](../src/build-support/) |
| 自动化测试、回放和样本 | [test](../test/README.md) |
| 开发、编译、发布、资源和维护 | [scripts](../scripts/) |

## 运行架构

```text
Start-HongHUD.bat
├─ 源码目录 → scripts/dev/Start-HongHUD.ps1
│  ├─ 选择工作区，读取版本、分支和 Git 提交，检查重复启动
│  └─ scripts/build/Build-HongHUD.ps1 -StageOnly -DevelopmentRoot ...
│     ├─ Cargo 分别检查和构建两个 Rust 工程
│     └─ 校验程序和运行资源 → 所选工作区/dist/dev/run/
└─ ZIP 目录 → 同目录
     ↓
HongHUD-D4.exe  桌面窗口、WebView2、攻略、设置、Boss 时间表
     ├─ 启动 bin/HongHUD-Overlay.exe
     └─ 经用户目录中的 session 文件传递方案、提醒与状态
          ↓
HongHUD-Overlay.exe  游戏画面采集、识别、浮层绘制
     └─ 读取同一个运行目录的 OCR 模型、职业图标、地图与索引
```

两个程序的协议和资源需要匹配，始终从桌面程序启动整套运行目录。开发版使用各工作区独立的编译缓存和运行文件，沿用当前 Windows 用户已有的攻略和设置。开发版和发布版共用 `%LOCALAPPDATA%\HongHUD-D4`，不能同时运行。开发版中修改的收藏和设置也会影响发布版。

| 修改内容 | 验证方式 |
| --- | --- |
| 只调整面板样式、HTML 或前端交互 | 可运行 `node scripts/dev/preview-panel.mjs` 做浏览器预览，参见 [面板预览](panel-preview.md) |
| 桌面端 Rust、攻略导入、嵌入的网页和面板资源 | 退出助手后双击启动，Cargo 检查桌面端变更 |
| 倒计时、OCR、高亮、地图、悬浮层 Rust | 退出助手后双击启动，Cargo 检查悬浮层变更 |
| 运行时读取的资源 | 启动时核对源文件与运行目录的 SHA-256，必要时重新准备资源 |

## 哪份代码会运行

优先级从高到低为一次性参数 `-Source`、入口所在仓库的 `.local/dev-source.txt`、入口所在仓库。路径指向具体工作区，读取该目录已保存的源码，包括未提交的修改。不会按修改时间猜测分支，不会自动切换、拉取或合并。指定目录失效时直接报错。

启动窗口会打印源码路径、分支及版本。桌面端版本含 `-dev.` 和短提交号，Git 报告存在未提交内容时增加 `.dirty`。未检测到 Git 时使用 `local`。文件版本资源仍是基础发行版本。

从入口所在仓库运行以下 PowerShell 命令可切换后续双击使用的工作区。将示例目录替换为已存在的源码目录。改回当前仓库时将第一行改为 `$source = $PWD.Path`。清理 dist 不会改变工作区选择。旧版的 dist/dev-source.txt 可手动迁移到 .local/dev-source.txt。

```powershell
$source = (Resolve-Path -LiteralPath 'D:\Projects\HongHUD-D4').Path
New-Item -ItemType Directory -Force -Path ./.local | Out-Null
[IO.File]::WriteAllText((Join-Path $PWD '.local/dev-source.txt'), $source)
```

仅检查构建可运行 `powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/dev/Start-HongHUD.ps1 -BuildOnly`。需要临时验证其他目录时附加 `-Source "完整路径"`。同一次启动只选一个工作区。入口和打包逻辑来自入口仓库，Rust 工程、嵌入文件及运行资源来自所选目录。

工作区布局由脚本 [Get-SourceLayout.ps1](../scripts/build/Get-SourceLayout.ps1) 识别。新布局的两个工程位于 src 下。旧工作区仍可使用原来的两个工程目录，日志沿用 desktop_native.log 和 overlay_native.log。工作区缺少其中一个工程时启动器会停止，避免混用两份源码。

## 开发与发布的边界

- 开发使用系统 WebView2，依赖 Windows x64、Rust、对应的链接器和资源编译器、VC 运行库。首次准备依赖可能联网。GNU 工具链需要 windres 和配套工具。本机额外工具和下载缓存可放在 `%LOCALAPPDATA%\HongHUD-Dev\tools` 与 `cache`。只放置可信文件。可选的 cpp-passthrough.exe 仅适用于没有预处理指令的资源文件。
- 开发使用优化编译并开启增量缓存，关闭 LTO。编译产物位于所选工作区的 `dist/dev-target`。开发启动不生成 ZIP，不读写发布用的 `dist/last-build.txt`。开发构建不配置在线更新密钥。
- 发布仍运行 `scripts/build/Build-HongHUD.ps1`，使用正式 release 参数、独立的 stage 目录及校验和。ZIP 中只保留一个启动脚本。发布或性能验收应使用正式构建。
- 编译失败时查看所选目录的 `dist/dev/desktop.log` 和 `dist/dev/overlay.log`。资源校验失败时查看启动窗口。失败后不会启动旧包。若已打开助手，先正常关闭其桌面窗口，启动器不会强制结束其他进程。

开发构建会检查 OCR 文件与技能树图标是否齐全。刷新运行目录时，已移除的图标及 OCR 文件会移至 `dist/dev/retired-assets-*`，保留原文件供核对。

## 构建目录的保留和归档

开发版在所选源码树的 dist/dev 下运行，增量缓存位于 dist/dev-target。开发版与正式版共用本机设置。源码树选择保存在入口仓库的 .local/dev-source.txt，清理 dist 不会移除它。

运行 `./scripts/maintenance/Move-BuildStages.ps1` 预览，添加 `-Apply` 才将闲置超过一天的 stage- 加 32 位小写十六进制编号的目录移入 .local/build-stages/。先结束构建和打包任务。保留 last-build.txt 指向的目录、正在运行的目录、开发缓存和命名发布包。归档只整理位置，不释放磁盘空间。需要恢复时，将对应目录原名移回 dist，避免覆盖同名文件。
