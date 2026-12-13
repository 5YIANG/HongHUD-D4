# 03 · 从公开配装到悬浮层

2026-12-12，在 Windows 本机用两个在线链接走过 WebView2、桌面选择、独立缓存和实际 release 悬浮层。用 [01 的十份公开快照](highlight-coverage.md)另验全部 55 个变体。这里检验来源保真与选择一致性。游戏中的命中、位置和玩家任务分别由 04 以后各项验收。

## 多职业攻略库

2026-12-13 在 Windows 本机独立临时目录和离线 Chromium 中复核。操作指引见[切换职业与攻略](player-guide.md#切换职业与攻略)。

- [本机存储](../desktop_native/src/shelf.rs)用攻略编号区分大小写，列表仅读取摘要，打开时重新校验完整数据。收藏和上次方案随编号保存。部分导入保留同编号已有的完整副本。恢复时优先选择该副本，否则显示全局备份编号供确认。
- [桌面测试](../desktop_native/src/selection_tests.rs) release 常规 39 通过，6 个按条件忽略。另单跑 public_plans_round_trip_through_desktop_selection 通过。新用例覆盖 25BM 与 25bm 独立选择、收藏与取消、完整副本保护、移除和路径校验。
- [界面回放](../desktop_native/tests/selection.test.cjs)随 Node 全套 91 项通过。55 套公开方案分别在 1040×660、760×600、380×480 下检查四页浏览无横向溢出。1240×790 检查同职业多份攻略、收藏排序、组合搜索、清除筛选与移除确认。380×480 检查抽屉焦点、Esc 收起及打开指令。面板用模拟消息通道验证指令，存储由 Rust 独立验证。
- 用 8 职业 10 份公开快照查看宽窄窗口，核对本地构建 49 个文件。未替换玩家运行中的进程，未在游戏内验收跨职业切换。

## 攻略阅读界面

2026-12-13 用 25BM 第 5 套在 1240×790 查看装备、技能树、巅峰盘和战争计划。标题开头的方括号标注移入来源行，完整原名仍可搜索。完整导入的来源和修订号可悬停「刷新攻略」查看，部分导入继续显示提示。检查 12 行装备和当前部位图标，修正巅峰盘雕文与接门说明的绕图排版。用上一节的三档窗口与 55 套导出数据复核浏览和溢出。本轮只涉及桌面阅读界面。

## 装备与职业徽章

2026-12-14，25BM 第 5 套在隔离 WebView2 中通过 offline_panel_webview，验证 12 件装备、60 条目标、职业徽章和详情图片解码。Chromium 离线回放 55 套 × 3 档，另验证头盔两枚插入物、Esc 返回徽章和勾选消息。未改玩家配置。仅有威能时显示部位图，旧攻略同名物品无法区分时不猜插孔。

[资源索引](../data/panel-index.json)每行组依次记录偏移、长度和出处。976 个图像条目来自暴雪职业页、暗黑核静态资源和已有本地模板，按原始响应字节拼接为 panel.pack。panel-meta.json 使用暗黑核 74415 目录中的暗金物品、雕文和战争计划条目。测试 offline_art_is_complete_and_local 检查包边界和无效路径。

## 助手技能树全图

使用本地八职业技能目录、技能图标和原始连线转折点。在 Chromium 离线回放 55 份导出，三档窗口核对目标节点、连接数和缩放，selection.test.cjs 五项通过。仅验证助手内攻略显示。

## 助手巅峰盘连接全图

本地 55 份攻略三档窗口离线回放通过。对有完整连接数据的变体核对接门连线数、选点数、盘名定位与节点详情。抽查 25BM 第五套，战争使者旋转 180° 后右接血怒，上接自然之力。未修改游戏内加点。

## 助手战争计划九宫格

2026-12-14 以游戏右侧九个标签为序，核对 25BM 第五套八份目标与一份缺项、跨方案预览、节点说明、放大和 Esc 返回。窄窗改为纵排。55 套攻略三档窗口回放逐分支核对缩略图、列表与源点数。资源包加入技能和计划边框及巅峰盘节点图集后共 978 个条目。

本机隔离 WebView2 测试 offline_panel_webview 通过，涵盖四页切换、装备与职业徽章、技能图标、盘面接门、战争计划九个缩略图及放大视图。Node 91 项通过，桌面 release 常规 40 通过、7 项忽略，另跑公开攻略往返测试通过。不涉及游戏内识别或手柄移动实测。

## 默认窗口装备总览

25BM 第五套在 1240×790 下，装备区内容和可用高度均为 496 像素，12 张卡片、60 个词条选项同屏可见。已加回归断言，Node 91 项、隔离 WebView2 与本地预览四档横向溢出审计通过。长词条和小窗口可滚动。重新生成本机单文件预览及 18 张截图，仅保存在被排除的 design-preview 目录。

## 原始选择与现有显示

- [导入器](../desktop_native/src/read_build.js)只在目标站、路径和配装号匹配时读取公开方案。等待实际玩法数据，拒绝仅有标题的列表、未公开、已删除、变体超过 256 套或消息达到 4,000,000 字节的配装。保留旧站单方案。目录并行加载，独立处理异常和超时。只接受指定暗黑核数据域的简中目录 URL，保留版本查询参数。
- [共享数据结构](../overlay_native/src/build_data.rs)的 `build.source` 保存版本 1、修订、赛季、渠道、目录和问题列表。没有修订时按源变体 JSON 生成 SHA-256 的前 8 字节摘要。配装号和职业沿用 `bd` 与 `class`。每个 `variants[i].source` 带原始名称及从 1 开始的序号，原样保留装备、护身符、技能、加点顺序、技能栏、精通、巅峰盘、战争计划、佣兵、药水、赛季字段及过滤规则的标题和配置。排除作者、正文、互动记录等页面信息。
- 保留原键、槽位、数组分组、重复值、显式空值和缺字段的区别。只有来源明示时才有数值范围、必选或备选、成对关系、数量、优先级、条件与顺序。25BM 第 5 套头部第 5 条数值为 2000，两个插槽，战争计划通用分支 816 为 25，技能顺序为空。25xz 第 1 套顺序含 131 条操作，第 4 条是撤点。两例在[悬浮层读回测试](../overlay_native/src/desktop_session.rs)中逐项核验。
- 原来的技能节点、词缀标签和巅峰布局仍供绘制使用。55 套的兼容字段与采集时的旧输出比对一致。去重标签不能反推同名物品或表示满足条件，不能把缺失项当零。未识别部位保留源数据并提示，不按武器名猜槽。缺少技能模板时暂停技能定位，其他模块仍可用。新增的来源数据不参与每帧解析。
- [桌面缓存](../desktop_native/src/build_cache.rs)分别原子替换当前选择 `last.json` 与最近完整快照 `last-complete.json`。完整指本次导入未报目录和解析问题，不保证每个模块均有攻略目标。部分方案可用，保留手动恢复入口。上次缓存损坏或越界时回退到完整快照。旧缓存可离线加载，不补造修订。玩家核心词缀来自本地。
- `var` 从 1 开始，会话索引从 0 开始。链接越界报错，无指定且有多套时显示选择框，同名按序号区分。刷新失败保留原选择。自动沿用要求新导入完整，且编号、职业、修订、赛季、渠道与原位置的源方案一致。其余要求重选，滞后和重复响应无效。会话修订是进程内的发布计数，与网站修订分开。

## 证据

| 在线输入 | 网站修订 | 技能节点 / 装备投影 / 巅峰盘 | 悬浮层回执 |
| --- | --- | --- | --- |
| [25BM 第 5 套 开荒《旋风斩》](https://www.d2core.com/d4/planner?bd=25BM&var=5) | 1797043679434 | 24 / 12 / 5 | 修订 1，索引 4，idle |
| [25Cq 第 4 套 折磨12电暴风雪速刷](https://www.d2core.com/d4/planner?bd=25Cq&var=4) | 1796528933119 | 37 / 9 / 5 | 修订 2，索引 3，class_mismatch |

第二项是巫师方案，前台角色为野蛮人。两份在线输入均无导入问题，读回缓存与发布选择逐值相等。[测试](../desktop_native/src/selection_tests.rs)使用隐藏 WebView2、真实 IPC 和独立会话目录，复用桌面选择逻辑。没有覆盖玩家手动操作整个分发包。

- 十份快照往返后 55 个编号唯一，最大消息 260389 字节。8 份完整。25GM 第 2、4 套槽位 13 词缀键未解析，26b0 第 2 套巅峰节点或连接未确认。问题范围标在方案上，完整性按整份快照计，所以两份合计 7 套均保留恢复入口。
- 桌面 Rust 10 通过，含 2 项手动验收。Node 32 通过，含延迟加载、各目录独立失败、未知槽位、同名异物、旧缓存、刷新失败、重选和恢复。[离线 Chromium](../desktop_native/tests/selection.test.cjs)在 1040×660、380×480、760×600 检查 55 套各 3 个标签，共 495 次，无脚本错误、横向溢出或序号错选。悬浮层 release 默认 103 通过、10 忽略，另跑其中的会话读回通过。
- 默认测试无需公开原件。手动测试使用本机临时目录，可能清理。保留最小断言与脱敏样例，不提交整站目录、网页正文和用户配置。网站更新时先核对修订和编号，勿把快照断言直接当作最新攻略。

## 复跑

在已配置 Rust、WebView2、游戏模型依赖与 Node 的 Windows 环境，从仓库根执行。无外部样本时先运行下面三项。

```powershell
node --test desktop_native/tests/*.test.cjs
cargo test --locked --manifest-path desktop_native/Cargo.toml
cargo test --locked --release --manifest-path overlay_native/Cargo.toml
```

本机实采目录含十个编号 JSON、dirs.json、可用的 playwright-core 与 Chromium。package03 为有 bin、data 和模型依赖的独立测试包。下面第一条测试会访问两个公开链接、启动悬浮层并导出离线会话，后两条复用导出。

```powershell
$env:D4_IMPORT_REPLAY = Join-Path $env:TEMP 'honghud-coverage-20261212'
$env:HONGHUD_PLANNER_FIXTURES = $env:D4_IMPORT_REPLAY
$env:NODE_PATH = Join-Path $env:D4_IMPORT_REPLAY node_modules
$env:D4_IMPORT_EXPORT = Join-Path $env:D4_IMPORT_REPLAY exports
$env:D4_IMPORT_PACKAGE = Join-Path $env:D4_IMPORT_REPLAY package03
cargo test --locked --manifest-path desktop_native/Cargo.toml -- --include-ignored --nocapture --test-threads=1
node --test desktop_native/tests/*.test.cjs
cargo test --locked --release --manifest-path overlay_native/Cargo.toml desktop_session::tests::exported_plans_reach_the_overlay_with_their_original_keys -- --ignored --exact
```
