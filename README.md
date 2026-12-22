# HongHUD · 洪哥暗黑4助手

<img src="brand/honghud-preview.png" alt="HongHUD" width="300">

[Windows x64 最新版本](https://github.com/HongHUD/HongHUD-D4/releases/latest)。导入公开配装后，可在游戏内对照装备双卡、技能树、巅峰盘和战争计划。部分职业机制、佣兵和镶嵌内容也支持对照。详见[使用说明](docs/player-guide.md)和[验收范围](docs/highlight-roadmap.md)。

在「装备 → 目标装备 → 目标词条」勾选核心词条，游戏内会以金色高亮。对比两件装备时，双方均高亮的同名词条会用同色色带连接。便携版可点「检查更新」，发现新版后点「更新并重启」。

安装包已内置[地狱狂潮蠕虫候选点数据](docs/hellwyrm.md)，无需另行下载。小地图和大地图标记默认开启，可在设置中分别关闭。该功能仅提示候选位置，不判断实际刷新。

更多资料见[文档导航](docs/README.md)。

## 使用测试包

点击顶栏「世界 Boss」查看本地时间表、选择提前提醒和试听系统提示音。默认提前 5 分钟静默提醒，最长可提前 1 小时。开启「游戏内常驻倒计时」后，本场开始时会自动切换到下一场。时间按常规周期离线推算，详见[使用说明](docs/player-guide.md)。

完整解压 ZIP，双击 `Start-HongHUD.bat` 即可运行，玩家无需编译。切换版本前请先退出旧版助手。

在源码目录双击同一个 `Start-HongHUD.bat` 会自动增量编译桌面端和悬浮层，校验运行资源后启动开发版。默认使用当前工作区，分支和提交会显示在启动窗口。多工作区选择、构建要求和排错见[本地开发与启动](docs/development.md)。

输入暗黑核配装编号或公开分享链接，导入后选择与角色对应的配装和变体。在线导入需要网络。每篇攻略的完整版本、收藏、核心词缀和上次使用的方案独立保存在当前 Windows 用户的 `%LOCALAPPDATA%\HongHUD-D4`。

在「我的攻略」按职业筛选，点击星标收藏常用攻略。小窗口从左上角打开「攻略库」。点击已保存的攻略可离线切换。

将暗黑 IV 切到前台，打开背包或仓库并悬停装备。命中当前配装的词条默认以整行半透明青色长条高亮。开启游戏的装备对比可同时查看双卡。悬停装备时默认自动展开对照，Alt 切换同部位目标，F9 切换标记。在桌面「设置」中取消勾选「一直显示装备词条对照」后，可用 F8 手动展开或收起。关闭桌面窗口会退出本次启动的悬浮层。测试前请先退出已运行的旧版悬浮层，避免重复标记。

切换到游戏内技能树可查看当前变体的目标技能，打开巅峰盘可查看已定位面板上的路线。战争计划按当前打开的分支显示可核对的节点。

助手会自动判断职业。切出游戏时隐藏标记，保留本次运行已确认的职业，切回后重新定位。若提示等待确认职业，请露出技能栏或打开背包。职业与攻略不符时，高亮暂停，需手动选择匹配的攻略。

测试包附带 Rust 桌面程序、原生悬浮层、中文 OCR 模型和 ONNX Runtime，默认使用 Windows 系统自带的 WebView2 运行时。解压后请保留 `bin` 和 `data` 子目录（离线完整包还需保留 `WebView2` 子目录）。如系统未安装 WebView2，可安装微软官方 WebView2 Runtime 或使用 `-offline` 离线完整包。装备 OCR 在本机执行。

更新验证、下载和发布说明见[在线更新指南](docs/server-updates.md)。

## 构建与复测

### Microsoft Store 发行包

在 [Microsoft Store 开发者中心](https://storedeveloper.microsoft.com/) 注册个人账号，在 Partner Center 创建 MSIX 应用并保留名称。在仓库的 Actions variables 中设置以下四项，再手动运行 **Build Microsoft Store MSIX**。

| 变量 | Partner Center 中的值 |
| --- | --- |
| `STORE_IDENTITY_NAME` | Product identity 中的 Package/Identity/Name |
| `STORE_PUBLISHER` | Package/Identity/Publisher，含完整的 `CN=…` |
| `STORE_PUBLISHER_DISPLAY_NAME` | Package/Properties/PublisherDisplayName |
| `STORE_DISPLAY_NAME` | 已保留的应用显示名称 |

下载工作流产物 `store-msix-x64` 并解压，将其中的 `.msix` 上传到提交页面的 **Packages**，应用价格选择 **Free**。商店认证通过后由微软签包。包内包含 PolyForm Noncommercial 许可证和第三方声明。提交时可在认证说明中解释 `runFullTrust` 的用途：主程序启动随包附带的桌面悬浮层，捕获游戏画面，在本机进行 OCR 并显示高亮。

商店预览包需要 Windows x64、PowerShell 7.4 或更高版本，以及 Windows SDK 的 `MakeAppx.exe`。在开发者命令行中运行：

```powershell
./scripts/build/Build-HongHUD.ps1 -StageOnly
$stage = Get-Content dist/last-build.txt
./scripts/build/Build-StoreMsix.ps1 -Stage $stage -Preview
```

预览包使用临时标识，用于检查布局。正式包将 `-Preview` 替换为 `-IdentityName`、`-Publisher`、`-PublisherDisplayName` 和 `-DisplayName` 四个参数及上述实际值。可用 `-MakeAppx` 指定 SDK 工具路径，用 `-Version` 指定递增的四段式版本号，最后一段为 0。产物位于 `dist/store/`。

### Windows ZIP 发行包

GitHub Release 提供未签名的 Windows ZIP 和 SHA-256 校验文件。需要商店签名版本时，可从 [Microsoft Store](https://apps.microsoft.com/detail/9NJB0SHCMS8P) 安装。

[地图数据](docs/hellwyrm.md#集成到安装包)随源码提供，构建时直接从本地读取。在 Windows x64 开发环境配置 Rust 工具链、对应链接器及 Windows 资源编译器（GNU 使用 windres，MSVC 使用 rc.exe）、PowerShell 7（或 Windows PowerShell 5.1）和 Microsoft VC 运行库后，从仓库根目录运行 `./scripts/build/Build-HongHUD.ps1`。脚本按 Cargo 锁文件构建程序，校验上游运行时归档，默认生成轻量包 `dist/HongHUD-D4-<版本号>-test-windows-x64.zip`（使用系统 WebView2）和 SHA-256 文件；如需内嵌固定版本 WebView2，运行 `./scripts/build/Build-HongHUD.ps1 -Offline` 生成 `dist/HongHUD-D4-<版本号>-test-windows-x64-offline.zip`（默认取桌面端 Cargo 版本，可通过 `-Version` 指定包和应用显示版本）。正式发布见[带注释的 Tag 发版流程](docs/release-highlights.md)。

装备模型与字典来自 PaddlePaddle PP-OCRv6 tiny，许可证随模型提供。游戏界面图标和配装数据来自暗黑核公开资源。

### 技能树回放

旧版 `--verify` 依赖未随仓库提供的截图，已退役。使用仓库内的技能树样本验证定位和拖动跟踪。

```powershell
cargo test --locked --release --manifest-path src/overlay/Cargo.toml --bin HongHUD-Overlay -- matcher::tests
```

## 诊断日志

在桌面窗口顶栏的「设置」中勾选「记录诊断日志（含运行日志与性能）」。默认关闭，默认日志位置为 `%LOCALAPPDATA%\HongHUD-D4\diagnostics.jsonl`，设置面板会显示实际路径。「日志大小上限」默认 2 MB，可选 1、2、5 或 10 MB（每 MB 按 1024 × 1024 字节计算）。开关和大小上限即时生效，并保存在应用数据目录下的 `settings.json` 中。

桌面端与识别引擎共用一个紧凑 JSONL 文件。`kind: "log"` 记录启动、退出、设置变更、抓屏后端切换、关键识别状态和异常，包含 `unix_ms`、`level`、`event` 和 `message`。`kind: "perf"` 约每 5 秒汇总一次，包含 `unix_ms`、`window_ms`、`dropped` 和各阶段的计数及微秒单位的 p50/p95/max。追加记录将超出上限时，先按时间顺序保留最近约上限 75% 的完整记录，再原子替换文件。调低上限时会清理超限的历史记录，打开和收缩文件时会清理残缺行。用同一台机器分别录制待机、技能树缩放或拖动、巅峰盘和装备悬停，可比较各阶段的耗时与频率。

启动前可将 `D4_PERF_LOG` 设为可写的日志路径。桌面端尚未保存开关时，非空路径也会启用诊断日志。保存开关后，以开关为准，开启时仍可用该变量指定路径。独立启动悬浮层时，仍由非空的 `D4_PERF_LOG` 启用，并沿用已保存的大小上限。

## 协作与发布流程

欢迎通过 Fork 提交改动，无需加入组织。请先阅读[贡献指南](CONTRIBUTING.md)，从最新主线创建独立分支，向本仓库的 `main` 提交 PR。

**提交 PR 即表示你已阅读并同意[《贡献权利转让协议》v1.1](CONTRIBUTION-AGREEMENT.md)。**你将本人原创贡献中可转让的著作财产权无偿转让给项目原作者，保留署名权。项目未来可能提供收费或闭源版本。公众仍按 [LICENSE](LICENSE) 使用源码。

所有改动均需经过 PR。检查通过后，等待负责人 @hongge-ai 明确同意当前版本，再使用 **Squash and merge**。发布版本另需创建标签并审批[发布流程](docs/server-updates.md)。

## 工作原理与许可证

- **工作原理**：本工具仅通过 Windows 画面捕获识别界面，装备词条 OCR 在本机离线执行，仅在导入暗黑核公开配装时联网；不读取游戏内存，不注入游戏进程，不模拟键鼠操作。账号规则与判定权归游戏运营方所有。
- **源码许可**：本项目采用 **PolyForm Noncommercial License 1.0.0**（详见 [LICENSE](LICENSE)），允许个人免费使用、自编译、修改与免费分享，禁止未经书面授权的商业使用与收费倒卖。品牌标识及第三方组件声明见 [NOTICE.md](NOTICE.md)。
