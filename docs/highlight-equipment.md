# 08 · 装备、双卡与整包浏览

> **2026-12-13 更新** · [铁匠生命上限减少 388](#铁匠小字的第二行损失)已通过原图回放，尚未在游戏中复现同款胸甲。下文早期记录的漏读描述对应修复前版本。整包响应和其他未通过项见[总清单](highlight-roadmap.md)。

## 手柄仓库双剑

2026-12-12。沿用 [02 的 8 个用例、12 侧标注](../overlay_native/tests/equipment-baseline.json)，不改目标、时间窗和顺序。先用独立生成的低清中文标题及 11 种公开伤害增倍词缀复现 OCR 错字，固定代码后跑保留集。装备类型和单双手须完整，伤害类别可缺括号。乘法词缀的附加纠错只接受乘号、数字、百分号齐全且唯一的目录候选。损失区、错槽和歧义不作命中。

[仓库原图](../overlay_native/tests/fixtures/controller-stash.jpg)两轮均恢复左侧类型、右侧类型及力量、资源上限、暴击伤害增倍。原基线每轮 22/27 行，仅修标题为 26/27，补乘法词缀后每轮 27/27，正例 9/9 侧，错槽均为 NoTarget 3/3 侧，未见误亮、超时或可观测闪烁。悬停侧就绪 115.335、115.926 ms，已装侧 253.389、251.940 ms。

| 构建 | 冷 P95 两轮，ms | 热 P95 两轮，ms | 冷超过 300 ms | 热超过 300 ms |
| --- | --- | --- | --- | --- |
| c1913d6 加仓库修复 | 303.772、266.322 | 307.073、271.471 | 1/3、0/3 | 1/6、0/6 |
| 8156a50 加仓库修复 | 272.820、273.979 | 326.254、284.068 | 0/3、0/3 | 1/6、0/6 |

[逐侧结果](../overlay_native/tests/equipment-08-stash-runs.jsonl)可用 [node scripts/check-equipment-stash.cjs](../scripts/check-equipment-stash.cjs) 复算，另传两轮 JSONL 路径可校验整合版。按 [02 顺序](highlight-baseline.md)重跑时将每行 BASELINE 后的 JSON 加入数字 run 1 或 2，依次保存为 JSONL。隔离版悬浮层 release 常规测试 132 通过、11 忽略，另跑 25Cq 双图通过。静态回放测至识别结果正确，未计实机手柄焦点、抓屏和绘制提交。

[整合版逐侧结果](../overlay_native/tests/equipment-08-stash-integrated.jsonl)可运行 `node scripts/check-equipment-stash.cjs overlay_native/tests/equipment-08-stash-integrated.jsonl` 复查。两轮均为 27/27 行，正例 9/9 侧、错槽 3/3 侧，无误亮、闪烁或超时。仓库悬停侧 120.118、122.272 ms，已装侧 254.737、272.152 ms。冷 P50 247.184、263.548 ms，热 P50 156.333、150.640 ms，P95 均为当轮最大值，只有首轮一侧超过 300 ms。release 常规测试 148 通过、17 忽略，另跑 25Cq 双图、铁匠与战争计划离屏反馈通过。

## 物品强度

[悬浮层](../overlay_native/src/build_data.rs)在启动、切换会话时，按来源版本、槽、名称和同名出现顺序关联原始 `itemPower`。55 套逐一比对名称和数值，原始 530 件与投影一致，666、850、900、901 各 2、40、487、1 件。包括没有可读词条的 29 件，补回原来未投影的 16 件。旧缓存未提供版本或强度时不猜。25BM 第 5 套头盔明确为 900，独立于五个词条。完整强度标签和单个正整数须在同一行，等值时在数字左侧画单线。F8 和摘要分别给出实值及目标。未知、不同、损坏或疑似护甲数字均不画。

按 [03 导出](highlight-import.md)设定 `D4_IMPORT_EXPORT`，在 [02 环境](highlight-baseline.md)运行 `cargo test --locked --offline --release --manifest-path overlay_native/Cargo.toml item_power_on_real -- --ignored --nocapture` 和同命令的 `exported_plans` 过滤器。用[库中原图](../overlay_native/tests/fixtures)和预先标注的行坐标复核两轮。表内为每侧从回放开始到识别结果就绪的 ms，双卡同次输入。

| 方案与图 | 读数与攻略 | 第一轮 | 第二轮 |
| --- | --- | --- | --- |
| 25Cq 第 4 套头盔、裤子 | 850、850 对 900 | 212.588、90.305 | 221.817、97.631 |
| 25BM 第 5 套铁匠 | 409、714 对 900 | 68.321、120.573 | 68.504、120.999 |
| 25BM 第 6 套手柄背包 | 850、900 对 900 | 102.077、197.342 | 102.120、202.079 |
| 同套手柄仓库 | 900、900 对 900 | 79.516、166.529 | 78.688、176.517 |
| 同一头盔换 25xA 第 1 套、25Cq 第 1 套 | 850 对 850、666 | 121.453、114.630 | 118.541、119.785 |

两轮各 10/10 侧，四次等值命中、六次不亮，无超时。各轮首侧冷启动，余九侧热 P50 为 114.630、118.541 ms，P95 和最大值 197.342、202.079 ms，均无超过 300 ms。release 默认 150 通过、18 忽略，额外运行导出会话、铁匠离屏和上述两轮，桌面 11 通过、3 忽略。这里未实测 25BM 第 5 套同款头盔或品质。

## 同名词条差值

F8 焦点对照将焦点卡的词条值减去已装卡的同名值，按“增加”“减少”“持平”列出。百分比的差值按百分点显示。只比较同一目标、完整卡面、两侧各出现一次的同单位加法词条。若游戏在焦点行列出带符号的变化，计算结果必须一致。未列出时，双方都需有能读清的取值范围，当前值须在范围内。乘法、重名、单位冲突、数据不足留待确认，单侧缺项不按零计算。基础护甲和损失区不计，未推算角色战斗力、套装加成或装备去留。

01 的 55 套中，514 个投影槽位有 196 个同时指定同名普通及回火词条。[25BM 第 5 套](https://www.d2core.com/d4/planner?bd=25BM&var=5)胸甲的怒气回复目标原值为 4，普通与回火护甲原值为 2500、2000。实际比较使用[铁匠原图](../overlay_native/tests/fixtures/blacksmith-compare.jpg)上各卡唯一可见的对应词条，未将其认定为特定回火目标。焦点怒气回复 3，已装 2，增加 1。焦点护甲词条 899，已装 1281，减少 382。红色损失区的生命上限和全元素抗性不在同名对照中。

在 [02 的 Rust GNU 与 ORT 环境](highlight-baseline.md)运行 `cargo test --release --locked --offline --manifest-path overlay_native/Cargo.toml affix::comparison::tests::smith_comparison_from_two_live_ocr_crops -- --exact --ignored --nocapture` 可复查两项差值。常规单测覆盖百分比、千分位、范围和游戏差值冲突、重名、词条后图标、单侧缺项、换目标及卡面截断。首版只读出护甲，独立合成的 120 张符号卡复现了词条末尾装饰符和加号混淆，修正后原图两项均通过。

2026-12-12，隔离基点 c1913d6 加仓库、物品强度与差值补丁，悬浮层 release 常规测试 137 通过、13 忽略，另跑上述铁匠原图和 25Cq 双图均通过。02 两轮回放各 27/27 行，9/9 正例侧，3/3 明确错槽。冷 P95 218.924、222.983 ms，热 P95 203.968、210.272 ms，均无超过 300 ms。测试期间另有编译负载，未以该组数据声明提速。回放测到识别结果，F8 实际绘制、物品更换与手柄焦点另验。

用 `node scripts/check-equipment-stash.cjs` 分别传入[隔离记录](../overlay_native/tests/equipment-08-comparison-runs.jsonl)和[整合记录](../overlay_native/tests/equipment-08-comparison-integrated.jsonl)。d7f44df 加差值后各 27/27 行，冷 P50 为 169.924、169.104 ms，P95 为 182.822、186.470 ms，热 P50 为 97.702、98.768 ms，P95 为 193.538、193.847 ms。各组 P95 即最大值，无超过 300 ms。release 常规 153 通过、19 忽略，另跑铁匠差值、十侧强度、25Cq 双图、铁匠和战争计划离屏通过。

实机掉线重连后使用 25BM 第 5 套。首排第 4 格传奇胸甲，焦点和已装分别命中 2/5，强度均为 850 对 900。两边怒气回复均 3，F8 展开核对「持平 怒气回复」。面板位于 (489,146)，320 × 280 像素，未与任一卡交叠。移到相邻稀有胸甲时面板自动收起，焦点已读无命中、已装保留 2/5。点击前无需移走鼠标。两次悬停四侧提交依次 617.308、706.964、366.531、470.909 ms，全部超过 300 ms。首次模型启动占 145.723 ms。记录见本机临时目录 `honghud-08-browse-final-20261212/affix.jsonl` 的 scan 1–4 和 comparison。此处仅验同名差值。传奇卡还明确标有新增 1,197 生命和装备时损失 277 全元素抗性，稀有卡损失 3 怒气回复和 277 全抗，需另验单侧变化。

## 连续浏览和威能越界

2026-12-12，实机 25BM 第 5 套，2560 × 1440，鼠标。先看背包首排第 4–11 格，移到空格，接着看 1–5 格，回看第 4、5 格的两件胸甲，最后看已装手套、头盔并关闭。两侧位置来自实机画面，容差横向 50 像素、行中心 8 像素。第 2 格 F8 正确显示武器伤害 298 对 213 增加 85、力量 292 对 294 减少 2，面板在 (343,52)，320 × 343，与双卡无交叠。同样写有「赛斯切隆怒火」的这张卡实际增加伤害，不证明头盔的怒气上限目标。

[逐侧标注](../overlay_native/tests/equipment-08-browse.json)只计本步骤应画的类型、名称、词条及威能，强度单独校验。对照[初次事件](../overlay_native/tests/equipment-08-browse-initial.jsonl)时，以下第一条命令**应当报错**，保留两侧多标共 12 行的失败。第二条检查误差、28 侧数值、两次 F8 以及错误代次和超时等反例。事件仅保留数值、目标类别、差值和候选边框变化，来自 6bed87c 的测试构建。全量原始日志位于上文临时目录。

```powershell
node scripts/check-equipment-browse.cjs overlay_native/tests/equipment-08-browse-initial.jsonl overlay_native/tests/equipment-08-browse.json
node --test scripts/check-equipment-browse.test.cjs
cargo test --locked --offline --release --manifest-path overlay_native/Cargo.toml equipment_replay::browse -- --ignored --nocapture --test-threads=1
```

首轮 28 侧中 5 侧读完无命中，23 侧应亮，21 侧完全正确，49 行无漏，另有 12 行越界。无超时、错误代次提交或提交后闪动。首双卡冷 2 侧 P50/P95 为 617.308/706.964 ms。热 26 侧含无命中 P50/P95 为 435.394/572.472 ms，最大 601.201 ms。仅看正确应亮的热 19 侧为 489.380/601.201 ms，28 次提交均超过 300 ms。与 02 路径不同，期间有编译，不能据此判游戏帧率。

手套在 (1992,412)，第 27 次扫描 370.185 ms 提交，474、510 两行，提交后上边移动 11 像素又恢复，无复扫或撤销。未在这次悬停中重现大幅在途跳动。另有 8 次悬停在候选期间边框变化至少 64 像素，未重置。大幅手套跳动另验 `glove_rail_replay_keeps_the_scan_in_flight`。

[头盔双卡](../overlay_native/tests/fixtures/equipment/helm-combo.png)和[已装单卡](../overlay_native/tests/fixtures/equipment/helm-equipped.png)均为脱敏 WGC 原像素。旧版把刻印之后直到页脚的所有行都画成了威能，分别多标了下面六行符文。现在以组合名和括号内的供品数字分界，仍跟踪整卡内容变化。[正式扫描器回放](../overlay_native/src/equipment_browse.rs)读取 25BM 第 5 套真实会话，双卡左侧 789 对 900，仅标题、力量及三行威能，右侧 850 对 900，仅力量及全抗，单卡也只有五行。双卡齐 381.106 ms，单卡 128.140 ms。符文 09 另验。尚未重跑修复后的整排实机。

同一识别线程连续跑两轮 25Cq 头盔和裤子。每轮 12 次悬停，其中两次在首帧后 36–40 ms、派发即离开，旧回包均丢弃。其余 10 次共 26/26 行，回看、左右移动 600 像素、模拟同格重排后无串物，末尾空白 4 帧无卡。首侧 290.306、309.815 ms，热 9 侧 P50 为 145.527、149.649 ms，P95 即最大 239.055、231.962 ms。共 1/20 超过 300 ms。未移动游戏物品或实际排序。悬浮层 release 154 通过、21 忽略，另跑上述两组回放，Node 16 通过。

## 按原始槽关联效果

[桌面读取](../desktop_native/src/read_build.js)仅为配装用到的键取威能、暗金、赫拉迪姆、套装及旧版效果目录。共享超时，拒绝重复键。若 IPC 将达到 4 MB，先舍弃可选效果目录并提示。保留攻略原始栏位和条件。旧缓存不补造键。[悬浮层数据](../overlay_native/src/build_data.rs)在读入时为每个目标保留对应槽，避免同名装备互借效果。[效果解析](../overlay_native/src/gear_effects.rs)只用连续、完整的同卡文字认定当前值，保留嬗变和原效果两条，计数条件不等于激活。

沿用 [03 采集样本](highlight-import.md)设置 `D4_IMPORT_REPLAY`、`HONGHUD_PLANNER_FIXTURES` 和 `NODE_PATH`，将 `D4_IMPORT_EXPORT` 指向新的空目录。12 月 12 日实测目录为 `%TEMP%/honghud-08-catalog-20261212/exports-verified`。早于这次改动的缓存不包含效果目录。

```powershell
cargo test --locked --offline --manifest-path desktop_native/Cargo.toml public_plans_round_trip -- --ignored --nocapture
cargo test --locked --offline --manifest-path desktop_native/Cargo.toml gear_effects -- --include-ignored --nocapture
node --test desktop_native/tests/*.test.cjs
```

55 套 530 个槽逐一回查，不重用同槽。传奇 330、暗金 160、嬗变 30、附加神符效果 88、套装计数 91，类别可重叠。25BM 传输 249,127 字节，最大一份 303,618 字节。两份已知的部分导入仍有提示。默认桌面 13 通过、4 忽略，另跑导出、效果 3 项、Node 39 项含离线 Chromium 通过。并行测试曾因 Windows 同一时刻创建同名临时目录失败，测试目录加进程内序号后 14 线程重跑 10 轮通过。25Cq 第 4 套数据测试使用原图 OCR 四行转写，25BM 第 5 套的 +11% 仅用合成文字验证，未据此确认角色实际加成。

## 游戏明示的单侧增减

[识别端](../overlay_native/src/native_ocr.rs)只对同次定位里紧邻损失标题的红字框放行，跳过其余页脚。[对照](../overlay_native/src/affix_comparison.rs)要求两侧完整且选中同一目标。新增要有绿色同值变化、可信范围和唯一的名称及单位，跨行要求前行开括号及下一行对齐。损失还需红字、已装同名实值与单位一致。变化行参与旧卡校验，均不增加命中数。不推算整套收益。仍不可见的条件由玩家复核。

在 [08 效果目录](#按原始槽关联效果)导出后执行 `cargo test --locked --offline --release --manifest-path overlay_native/Cargo.toml affix::comparison::tests -- --include-ignored --test-threads=1 --nocapture`。25BM 第 5 套的[传奇胸甲](../overlay_native/tests/fixtures/equipment/chest-leg.png)与[稀有胸甲](../overlay_native/tests/fixtures/equipment/chest-rare.png)均由本轮实机 WGC 留样。两轮各 4 侧，每图两次扫描。传奇两侧各 2 条，怒气回复持平、生命上限增加 1,197、全抗减少 277，两侧齐为 290.59、257.29 ms。稀有焦点 0、已装 2，怒气回复减少 3、全抗减少 277，两侧齐为 160.08、161.13 ms。此处是静态回放结果。另验铁匠保留图，原两项和损失全抗 216 正确，**损失生命 388 漏读**，保留这个缺口，不放宽确认条件。

**02 静态复测未通过性能预算**。Release 默认 157 通过、23 忽略，另验真实回放。下表每轮 12 侧均正确，含 9 个正例及 3 个负例，均无闪烁与超时。每格为毫秒 P50 / 最近秩 P95 / 超 300 ms 数（冷 3 侧、热 6 侧）。[初测](../overlay_native/tests/equipment-08-delta-integrated.jsonl)和[复测](../overlay_native/tests/equipment-08-delta-repeat.jsonl)后，同机同运行库按旧、新、新、旧顺序交错[旧版](../overlay_native/tests/equipment-08-delta-paired-base.jsonl)与[本版](../overlay_native/tests/equipment-08-delta-paired-candidate.jsonl)。旧版从 6bed87c 附近的对照副本构建，运行时不含本次跨行损失处理。后台游戏及同期编译造成的干扰未隔离，不能归因于单个改动。

| 回放 | 冷 3 | 热 6 |
| --- | --- | --- |
| 初 1 | 214.740 / 247.822 / 0% | 105.692 / 203.412 / 0% |
| 初 2 | 341.536 / 354.319 / 2 (67%) | 225.933 / 454.857 / 3 (50%) |
| 复 1 | 379.297 / 387.815 / 3 (100%) | 202.925 / 405.659 / 2 (33%) |
| 复 2 | 351.967 / 376.341 / 2 (67%) | 212.334 / 394.656 / 2 (33%) |
| 旧 1 | 396.704 / 506.040 / 3 (100%) | 231.827 / 436.434 / 2 (33%) |
| 新 1 | 428.867 / 448.598 / 3 (100%) | 273.950 / 922.530 / 2 (33%) |
| 新 2 | 359.334 / 419.245 / 3 (100%) | 222.194 / 460.611 / 2 (33%) |
| 旧 2 | 489.310 / 556.139 / 3 (100%) | 221.909 / 441.245 / 3 (50%) |

旧、新两版均有冷超 355.459、热超 410.179 的轮次。最慢的已装侧为手柄背包，派发到 310.971 ms，OCR 607.863 ms，匹配 1.100 ms，队列 0.020 ms。优先复查 OCR 与双卡调度，基准不变。

## 基础属性、固有行、强化与回火

2026-12-12，简中窗口模式。用 01 的 10 份公开快照核对 55 套，再把 25Cq 第 4 套和 25BM 第 5 套交给正式 ORT 与[逐卡判断](../overlay_native/src/gear_traits.rs)。以下数值仅说明左、右卡分别读到了什么。F8 的“攻略”行来自当前变体，“制作候选”表示目录中有匹配配方。未用攻略数值推算玩家已达到的强化等级、解锁条件、材料或可制作次数。

| 画面 | 基础护甲 | 单独核对的普通词条 | 不得计入 |
| --- | --- | --- | --- |
| [25Cq 头盔](../overlay_native/tests/fixtures/25cq-helm.png) | 1,275 | 智力、生命上限、资源消耗减免 3 行 | 生命上限 +1,080 不重复填入回火生命 1,500。基础护甲不填普通护甲 |
| [25Cq 裤子](../overlay_native/tests/fixtures/25cq-pants.png) | 1,594 | 智力、护甲值 +1,760 两行 | 基础 1,594 不占 +1,760 的行 |
| 25BM [传奇](../overlay_native/tests/fixtures/equipment/chest-leg.png)、[稀有](../overlay_native/tests/fixtures/equipment/chest-rare.png)胸甲两次双卡 | 四侧均为 2,231 | 按焦点、已装依次为 2+2、0+2 | 不填普通护甲 2,500 或回火护甲 2,000。稀有焦点损失区不算本件属性 |
| [25BM 头盔双卡](../overlay_native/tests/fixtures/equipment/helm-combo.png) | 右 1,275、左 1,184 | 右力量 +87、全抗 +270，左力量 +62 | 右强度 850、左 789，目标 900。两侧均无普通或回火护甲行，威能与符文另计 |

这 8 侧的基础值逐一核对，普通目标合计 14 行。25Cq 两图另取原生像素复核灰菱形。普通和回火同名时优先匹配普通，已确认普通的标志不能填回火。没有图标证据时仍可提示词条名，F8 单列“回火标记待确认”。“词条名已齐”不证明类别、数值或强化状态。F8 文本通过回放核验，本节没有测量显示器上的可见时间。

### 目录和可见证据

- 530 件装备共 2,509 条原始 `mods`。按原键保留 `gearMods` 中的标签、单位模板、回火标记与配方组。25GM 的两条 `S10_Lucky_Hit_Resource_Flat` 缺词缀目录记录，保留未知。目录损坏、会话过旧或名称不符时不猜配方。
- 819 条 `greater=true`，356 条 `critLevel=1`，其中 241 条同时出现。480 条回火里，353 条带强效、59 条带强化。三类独立计数。装备 `quality` 原值 0 和 25 分别 140、390 件，不能替代任一词条的 `critLevel`。品质仅在独立行可读时展示，数字加括号的合成用例不代替真实强化页。
- 回火覆盖 26 个词缀键、15 个配方组。480 项均可按当前职业和装备类别查到候选。25BM 第 5 套头盔目标为普通护甲 1,225、回火护甲 2,000，制作候选“老练持久”，强化目标为全元素抗性。更换为不支持的职业时撤销配方名。制作池、强化预览、附魔互斥、强效和回火图标正例仍缺实图。
- 按来源槽计，160 件暗金目录装备中 128 件有 `armor`，32 件有 `damage`。158 件的 `explicits` 与固有字段分开。仅 [25BM 第 1 套](https://www.d2core.com/d4/planner?bd=25BM&var=1)至第 3 套的 `gear.12`「祖父」有 `implicits` 中的 `Indestructible` 与同序原字段 `implict` 中的“不可摧毁”。只有目录、当前物品名、双手剑类型和完整正文中的唯一独立行相符，才加固有短线。错卡、错类型、截断、损失区、重复、句中提及和目录冲突均不画，移位后随卡片更新。此项使用真实目录片段和合成 OCR 行，暂无同款游戏截图。

### 复验

按 [02 原生测试环境](highlight-baseline.md)准备 release ORT，沿用 [03 离线快照目录](highlight-import.md)。先用当前导入器导出带 `gearMods` 和 `gearEffects` 的 55 份会话。`D4_EQUIPMENT_WGC` 指向脱敏原图目录。临时副本中的三张 WGC 原始输入均与仓库样本逐字节一致。初验 `affix::traits::` 含手动测试 7 项全过，`affix::` 合计 42 项全过。

```powershell
$env:D4_IMPORT_REPLAY = Join-Path $env:TEMP 'honghud-coverage-20261212'
$env:HONGHUD_PLANNER_FIXTURES = $env:D4_IMPORT_REPLAY
$env:D4_IMPORT_EXPORT = Join-Path $env:TEMP 'honghud-08-g3-export'
$env:D4_EQUIPMENT_WGC = (Resolve-Path 'overlay_native/tests/fixtures/equipment').Path
node --test desktop_native/tests/read_build.test.cjs
cargo test --locked --offline --manifest-path desktop_native/Cargo.toml public_plans_round_trip_through_desktop_selection -- --ignored
cargo test --locked --offline --release --manifest-path overlay_native/Cargo.toml affix::traits:: -- --include-ignored --nocapture --test-threads=1
```

合入后按上方路径重跑，`node scripts/check-gear-traits.cjs $env:D4_IMPORT_EXPORT` 复现 55 套、530 件和 2,509 条。桌面 13 项、选择导出 1 项、Node 39 项通过。原生 release 默认 161 通过、26 忽略，另跑 `affix::` 含手动项 45 通过。连续换物 26 行通过。头盔双卡立即切单卡的首次复测失败，期望 789，第一帧仍显示上一件 850。按换物残留单独修复和复验。

## 快切撤销和双卡排队

[三版交错和合入复测](highlight-equipment-performance.md)分开记录。修复 32 ms 窗口内新画面沿用旧文字，预热复用唯一 OCR 引擎，允许已确认的已装侧在焦点处理期间排队。两轮静态 27/27 行及头盔双卡切单卡通过。

## 威能与套装逐行核对

按槽位预先解析效果，交给同一张裁图的识别任务。完整卡片的标题、正文、单位、增减方向、可见区间与代价分开检查。仅在两个端点分属相邻行且与目录完全相符时容许漏掉连接号。正文不能跨过符文标题、损失区或页脚。主效果还需核对装备标题，附加效果另行判定。缺少效果目录的旧缓存保留原有名称前缀路径。每个效果只画实读证据行，数值与攻略范围分列。附加效果、威能不增加普通目标命中数。

| 真实输入 | 正例 | 反例 |
| --- | --- | --- |
| 25BM 第 5 套 [双卡](../overlay_native/tests/fixtures/equipment/helm-combo.png)与[单卡](../overlay_native/tests/fixtures/equipment/helm-equipped.png) | 已装 789，两图分别读主宰的威能 100%，目录 100–150%，闪避冷却时间增加 100%。标题 1、威能 3、普通力量 1 | 目标 900 不亮。焦点 850 只读 2 行普通词缀，右卡生命上限、下方策尔加尔都不属于主宰 |
| 25Cq 第 4 套 [路西昂之冠](../overlay_native/tests/fixtures/25cq-helm.png) | 暗金 6.0%，目录 5.0–7.5%，效果 4 行，另有普通 3 行 | 13 × 12 的行首图标不另占一行。[裤子](../overlay_native/tests/fixtures/25cq-pants.png)仅 2 行普通词缀 |
| 25BM 第 5 套 [双手锤](../overlay_native/tests/fixtures/equipment/set-damage.png) | 焦点在 y=568、599 读到“赛斯切隆怒火”和 +18%[x] 伤害，显示区间 12–20%。类型 1、普通 2、套装 2 | 已装类型 1、普通 3。“全伤害增倍”同为 18%，未填套装。焦点屏障 80% 和损失区不计，不推断已装状态 |

套装提示计数至少 2，激活未知。对照来源的 88 条神符与 91 条计数目标，未见样例所说“至少 1 件对应神符”的独立字段。头盔 +11% 怒气上限仅用合成行验证，不能从同名双手锤或来源的 rolls 推断。

按上文导出后用 release 跑 `gear_effects`、`equipment_replay::browse`、`affix::`、`exported_plans` 和 `offscreen_smith_feedback`，加 `-- --include-ignored --test-threads=1 --nocapture`。默认 166 通过、28 忽略，另验 5、3、49、1、1 项通过。浏览两次各 26 行并丢弃两份旧回包。独立头盔双卡两侧齐为 419.808、353.873 ms，单卡为 174.275、176.502 ms。两侧齐的两次均超 300 ms。

游戏在前台时按 02 回放，`node scripts/check-equipment-stash.cjs overlay_native/tests/equipment-08-effects.jsonl` 复算[逐侧记录](../overlay_native/tests/equipment-08-effects.jsonl)。每轮 9 正侧 27 行全中、3 负侧正确，零闪烁或超时。冷 3 侧 P50 / P95 为 215.950 / 257.274、216.026 / 242.692 ms，均无超 300 ms。热 6 侧为 173.986 / 321.517、165.006 / 280.274 ms，超 300 ms 分别 1/6、0/6。符合 02 静态门槛。

### 迪博特的意志与错部位反例

2026-12-12，永恒野蛮人，简中键鼠 2560×1440。在[已装裤子](../overlay_native/tests/fixtures/equipment/eternal-pants.png)上运行打包的 CPU OCR 一次，把相同的行和原图交给 55 套选择分别匹配。槽 3 的 `Pants_Unique_Generic_102` 要求完整标题和四行正文。不可阻挡期间及之后 5 秒内，伤害提高 16%[x]（卡面和目录范围均为 15–20%），另有 25 点主要资源回复速度。各行分别经过 y=607、637、667、697。识别为“米”的 13×13 星号不另占行。下方两颗宝石从 y=717 开始，均不计入效果。

| 公开选择 | 暗金效果行 | 其余读数 |
| --- | --- | --- |
| [25BM 第 1、2、4、6 套](https://www.d2core.com/d4/planner?bd=25BM&var=2) | 各 4 | 各 4 条目标词缀。第 2 套 +2,524 只满足回火，普通护甲仍未读到 |
| [25At 第 7 套](https://www.d2core.com/d4/planner?bd=25At&var=7) | 4 | 只命中闪电抗性 1 条 |
| 其余 48 套有裤子目标 | 0 | 包括 25BM 第 3、5 套，普通词缀独立计数 |
| 25At 和 25xz 各第 6 套 | 0 | 无裤子目标，返回 NoTarget |

原始 160 个暗金目标的 `itemType` 均与目录 `equipType` 一致。另对 25BM 第 2 套构造坏目录，仅将目录的 `Legs` 改成 `Helm`，改前仍误亮四行暗金效果。现在导入时要求两端部位类型明确且一致，改后四行撤销，四条词缀保留。另改标题、持续时间、乘法符号、区间外实值、范围端点、资源值或删除尾行，均不再给出这四行。分别遮住原图的标题、5 秒、16%、25 点或尾行，旧卡均不能继续通过内容核验。

按 [02 环境](highlight-baseline.md)配置打包 ORT，`D4_IMPORT_EXPORT` 指向 [03 的 55 套导出](highlight-import.md)。在仓库根目录执行下列命令。离线回放不含游戏帧计时和实际换装。

```powershell
cargo test --locked --offline -j1 --manifest-path overlay_native/Cargo.toml -- tibaults_will gear_effects:: wrapped_unique_real_card indestructible_needs_ actual_eternal_traits_remain --include-ignored --test-threads=1 --nocapture
```

## F8 排版与铁匠计时

2026-12-12，25BM 第 5 套，02 同机、同分解页、同三格、同一组人工标注。每轮单独重启 release CPU 悬浮层。导入包含后续补齐的效果与回火。按 F8 才创建 13 px 微软雅黑粗体 DirectWrite 布局，按含义整组换行，测量和绘制复用同一对象。容不下时明示剩余条数。换物和空格收起。实机只读，未选择分解、精造或回火。

[初测一](../overlay_native/tests/equipment-08-f8-smith-1.jsonl)和[初测二](../overlay_native/tests/equipment-08-f8-smith-2.jsonl)的详情虽未压卡，却遮住了铁匠页签。初测一另有两次同坐标分段，缺失间隔，不能用于性能结论。修订后详情放在页签下，窄面板优先用左外侧空隙。两轮面板物理像素起点都是 (12,273)，宽 223，高 360 和 385，目视未挡页签、锤子、分解按钮或双卡。传奇显示怒气回复持平、生命上限增加 1197、全元素抗性减少 277。稀有显示怒气回复减少 3、全元素抗性减少 277，焦点零行仍列出五项未读目标。基础护甲 2231 与攻略回火 2000 分列。

用 `node scripts/check-equipment-smith.cjs` [复算](../scripts/check-equipment-smith.cjs)。记录从进程内同一单调时钟起算。仅在这条已知连续换格的路径上合并相邻同坐标空段，若已提交后断开或缺时钟则拒绝。两轮热侧均从首次观测计时，分别补回 137.666 / 79.086 和 149.118 / 91.567 ms，包含中间未识页的时间。坐标容差 12 px，行中心 8 px。

| 实机记录 | 侧、行、明读零行侧 | 冷侧 ms | 热侧 P50 / P95 ms | 热侧超 300 ms |
| --- | --- | --- | --- | --- |
| [修订一](../overlay_native/tests/equipment-08-f8-smith-3.jsonl) | 6、9、1 | 471.222 | 354.879 / 424.311 | 4/4 |
| [修订二](../overlay_native/tests/equipment-08-f8-smith-4.jsonl) | 6、9、1 | 399.249 | 401.761 / 465.311 | 4/4 |

两轮无错行、多亮或超时。热侧 P95 低于 02 的 502.952 ms，慢事件比例与基线相同。该实机路径满足替换的时间要求，但每轮热侧仅 4 个，P95 即最大值。不能把改进单独归因于排版，未测游戏满载帧时间和显示器发光时间。

release 默认 168 通过、28 忽略。另验 `compact_f8` 的 1024×576 两种窄列和 2560×1440 双卡、完整 12 项、溢出计数和无空隙，铁匠与战争计划离屏、3 项浏览、5 项反馈通过。`node --test scripts/check-equipment-browse.test.cjs` 16 项通过。

## 小号红字与双侧确认

2026-12-12，沿用三张 2560×1440 实拍图，按 Triangle、CatmullRom、Lanczos3、Gaussian 分别离线缩到宽 1024、1280、1440、1920。含原图共 51 对卡，119 行红字中可用于加减比较的是 51 行。缩放不代替游戏分辨率实测。

- [早期对照数据](../overlay_native/tests/equipment-loss-ocr.json)用 `node scripts/check-equipment-loss.cjs` 复算。每侧预热后交替 ABBA 和 BAAB，各 204 次。A 原样读 113 行、取到 44 个候选。B 对全部小号纯红行增强对比，读 119 行、取到 51 个候选。OCR 的 P50 / P95 各为 62.275 / 100.605、62.951 / 97.202 ms。B 在独立铁匠图漏掉原先能确认的全元素抗性 216，拒用。这些耗时不能代表最终版。
- 最终版本保留第一次结果，仅对损失标题下小号纯红、缺正号的整数尝试补读。仅允许原文首个数字变成加号或补前导加号，其余数值与名称必须一致，原先有符号的读数不动。忽略落在上一行左边的独立灰色圆点。另一侧必须存在唯一同名、同单位、同值和完整区间的实读词条。
- [正式回放](../overlay_native/src/loss_replay.rs) `red_loss_rows_across_scales` 得 115/119、候选 51/51、双侧确认 50/51。四处非加减行仍有误字或标点干扰，均为宽 1024 的资源消耗减免或暴击伤害增倍。Triangle 1024 稀有胸甲已装怒气回复的区间少右括号，保留未知。独立铁匠图两次都恢复全元素抗性减少 216，生命上限减少 388 仍漏，未更改标注或放宽断言。
- release 默认 170 通过、29 忽略。另跑上述 102 侧、6 项比较、离屏铁匠、3 项浏览通过。未测低分辨率实机补读耗时。

## 整排浏览与真实排序

2026-12-12，25BM 第 5 套，赛季野蛮人，简中鼠标 2560×1440。[实机事件](../overlay_native/tests/equipment-08-sorted.jsonl)用 `node scripts/check-equipment-sort.cjs` 复算，沿用[原始逐格标注](../overlay_native/tests/equipment-08-browse.json)，为第 12 格双手钉锤加上单独核实的套装两行。原始标注留给旧版复查。

| 动作 | 结果 |
| --- | --- |
| 连看一排，回看两件胸甲，再看手套与头盔 | 28 侧，23 个应亮侧 51 行，5 个明确零行侧。漏亮、错行、超时均 0。头盔双卡与单卡威能都只亮三行 |
| 临时把第一排第四格胸甲移到[第三排第八格](../overlay_native/tests/fixtures/equipment/inventory-moved.png)，核对空位与钉锤，再[排序复原](../overlay_native/tests/fixtures/equipment/inventory-restored.png) | 8 侧 21 行。两处胸甲均各亮 2 + 2 行，移走后的旧位置无提交，离开时撤销。未穿脱、出售或分解 |
| 头盔同坐标前后台中断 | 单列 9 段，7 段重新提交，各 5 行，2 段在提交前中断。另有第四格为空时的重复分段，无提交。未把中断当新悬停，不能据此证明全程无闪动 |

主路径共 31 个应亮侧。冷首侧 372.868 ms。热 30 侧 P50 / P95 为 434.465 / 531.334 ms，最慢 559.050 ms，30/30 超过 300 ms。每格停留时间较长，这轮只验浏览正确性。39 ms 经过钉锤的一段没有提交，未当成读卡机会。手柄导航待测。

同一把钉锤的 F8 详情原在 (12,273)，宽 223、高 377，会压住左侧佣兵。调整为有空间时移至队伍信息下方。重新构建并在相同位置复测，实际面板 (12,705,223,377)，未挡两名佣兵、双卡或技能栏，仍展示武器伤害增加 85、力量减少 2。release 170 通过，29 忽略，另跑 F8、铁匠与战争计划离屏、浏览和反馈。Node 浏览测试 16 项通过。

## 回火配方的制作候选

2026-12-12，简中鼠标界面，2560 × 1440，WGC 原像素。仅验证铁匠的防御回火配方列表。画面给出基础范围，攻略数值单列。没有根据列表判断玩家能否制作、是否已回火、材料数量或最终成品数值。

| 实图 | 可见候选 | 不能作为证据的内容 |
| --- | --- | --- |
| [防御列表](../overlay_native/tests/fixtures/temper/temper-defense.png) | 生命上限 +[90 - 120]，行中心 y358。护甲值 +[100 - 350]，行中心 y459 | 十行共用防御图标，其他行包括抗性和决断层数。图标相同不能替代名称和数值范围 |
| [滚动列表](../overlay_native/tests/fixtures/temper/temper-scrolled.png) | 分类标题已滚出，面板仍有“回火配方”。生命、护甲分别移至 y262、363 | 白框悬停冰霜抗性。不得跟随悬停框、原行坐标或列表序号 |
| [返回回火](../overlay_native/tests/fixtures/temper/temper-empty.png)、[精造页](../overlay_native/tests/fixtures/temper/smith-upgrade.png) | 均无配方行标记 | 分类图标、槽位和铁匠标题不代表配方已打开 |

[候选读取与测试](../overlay_native/src/temper.rs)在方案切换时通过原装备槽、实际选项键、回火标记、职业与部位条件筛选“老练持久”中的两项。只在已识别的回火配方页查找完整可见行。使用加号定位滚动位置，核对范围、名称和防御图标的字形特征。标题或关键区域遮挡、同一选项在可见区重复、范围不符时不保留该行。行下短线为 190 × 3 像素，顶边为行中心下方 17 像素。两处游戏范围均不要求等于攻略数值。

- [25BM 第 5 套](https://www.d2core.com/d4/planner?bd=25BM&var=5) 头盔、胸甲、裤子回火护甲值均为 2,000，合并标一条。头盔普通护甲 1,225 不加入回火候选。第 1 套改为头盔和裤子要护甲，胸甲要生命，两行独立保留。
- [25Cq 第 4 套](https://www.d2core.com/d4/planner?bd=25Cq&var=4) 三件均要回火生命上限 1,500，只标生命一行。第 1、2 套均不保留这两行。55 套会话合计 129 项生命和 18 项护甲，另有护符部位。普通词条、目录冲突和不支持的职业不会加入。
- 独立副本的简中原生回放覆盖上表四张图，另有构造的任意位移、遮挡、重复和错误目录。未验证其他分辨率、手柄或其他配方。测试范围为图像识别、坐标和状态文字，未操作玩家物品。

在上文导出带 `gearMods` 的 55 份会话后，可单独复验。第一行运行仓库图像和反例，第二行连同会话往返结果验证真实变体。

```powershell
cargo test --offline --locked -j1 --manifest-path overlay_native/Cargo.toml temper:: -- --test-threads=1
cargo test --offline --locked -j1 --manifest-path overlay_native/Cargo.toml -- temper:: feedback:: scene:: desktop_session:: --include-ignored --nocapture --test-threads=1
```

主仓复验 release 常规 173 通过、30 忽略。另跑回火四项、铁匠和战争计划离屏各一项、反馈五项、场景九项。桌面 15 通过、4 忽略。尚未验证实机叠加绘制。

## 永恒领域的 900 强度装备

保持 25BM 第 5 套，从赛季独狼换为永恒巅峰 266 野蛮人。实测[换号前后](../overlay_native/tests/equipment-08-realms.jsonl)，先核对双手钉锤与 F8，之后在角色选择页切换。永恒三件强度均独立命中 900。首次实测卡片就绪依次 461.042、505.987、449.561 ms，3/3 超过 300 ms，编译期间采集，不与 02 作性能比较。

| 已装实图 | 25BM 第 5 套逐行标注 | 初次实测及修复 |
| --- | --- | --- |
| [暗金头盔](../overlay_native/tests/fixtures/equipment/eternal-helm.png) | 力量 131、护甲 1232、全抗 800、护甲 3000 | 4 行。不同装备，不亮主宰。内部名称仅读到折行后的“牙盔”，不可据此认定具体暗金 |
| [迪博特的意志](../overlay_native/tests/fixtures/equipment/eternal-pants.png) | 力量 141、怒气回复 5、全抗 448、护甲 2524 | 4 行。底部两颗宝石的 120 和 90 不计入普通力量 |
| [引导之长者钉锤](../overlay_native/tests/fixtures/equipment/eternal-hammer.png) | 装备名、双手锤、武器伤害 334、力量 720、暴击伤害增倍 33%、暴击几率 7.5%、引导效果两行 | 5 → 8 行。单独换行的亮星曾被识别为“荟”。完整标题在同一标题区左对齐且紧挨方形单字上方时优先采用。宝石 24%、20% 和其他物理增伤不亮 |

[威能匹配](../overlay_native/src/gear_effects.rs)只在同名、同型传奇双手武器且主威能完整匹配时，允许单个乘法百分比的可见区间两端均为目录两倍。仍须实值落在卡面区间内。显示 138%、卡面 [100–140]%、目录 50–70%，不把攻略值当实读值。固定代价、嬗变、套装、不同武器或区间边界有误均不适用此路径。

[原生回放](../overlay_native/src/equipment_browse.rs) `eternal_equipment_keeps_weapon_ranges_separate_from_the_catalog` 两轮均 16/16 行、3/3 强度。冷侧 310.969、280.597 ms，热侧 P50 / P95 分别 174.350 / 197.606、156.983 / 209.027 ms，4 个热侧均在 300 ms 内。release 默认 178 通过、31 忽略，另跑效果 6、整包浏览 4、职业 8、铁匠离屏 1、反馈 5 项。修后实机、星号和品质另验。

## 永恒装备的强效、回火与品质

2026-12-12，以 [25BM 第 5 套](https://www.d2core.com/d4/planner?bd=25BM&var=5) 对照三张已装的简中 2560 × 1440 WGC 单卡。F8 将实读属性和攻略目标分开。品质沿用游戏的主值和括号加值，不相加。三件均有独立的“已嬗变”标题，只表示该状态，不代表已经识别出具体嬗变效果。

| WGC 实图 | 标题区和基础值 | 本件标记 | 避免的误判 |
| --- | --- | --- | --- |
| [暗金头盔](../overlay_native/tests/fixtures/equipment/eternal-helm.png) | 25（+25）品质，基础护甲 2,004 | 护甲值 +3,000 带强效星，点全元素抗性 +800 为橙字 | +1,232 护甲值是另一行。星标只证明强效，未见独立回火图形，保留回火来源待核 |
| [迪博特的意志](../overlay_native/tests/fixtures/equipment/eternal-pants.png) | 31（+25）品质，基础护甲 2,505 | +2,524 护甲值有防御回火图形，范围 [1,250–2,000] | 归到攻略回火护甲，保留普通护甲未读到。攻略 2,000 和实际 2,524 分列。卡内词条 +6 物品品质不能再加到 31，黄色 +141 点力量不能当作橙字 |
| [引导之长者钉锤](../overlay_native/tests/fixtures/equipment/eternal-hammer.png) | 25（+25）品质，基础每秒伤害 4,446 | 点力量 +720 同时有强效星和橙字，暴击几率 +7.5% 有强效星 | 威能前的金色小星和 x25% 物理伤害的蓝环不算强效。单独亮星不能确认回火来源。攻略暴击几率 5% 与实值独立 |

[识别实现和回放](../overlay_native/src/gear_traits.rs)复用原生 OCR 已定位的行。在同一行左侧小范围内核对图形轮廓与颜色。仅验证原生 1440p 上两种强效星和一款防御回火标记。护甲回火还要求名称和可见区间吻合。01 目录中，`Tempered_Generic_Armor_Tier3` 对应 [1,250–2,000]，而普通 `X2_Armor_Greater` 的 900 强度范围为 [1,963–2,500]。不能只按实值高低或名称里的 Greater 分配目标。

橙字独立标注“强化待核”。三图没有单条强化等级文本，不能用颜色、星标、品质加值或原配装的 `critLevel` 猜当前等级。未验证其他图标、缩放及实际精造操作。现有证据为三张游戏原图的 F8 内容回放，未测修后实机可见时间。

在测试程序目录提供 `onnxruntime.dll`，`D4_IMPORT_EXPORT` 指向含 `25BM-5.json` 的 55 套会话目录。

```powershell
cargo test --offline --locked -j1 --manifest-path overlay_native/Cargo.toml affix::traits::eternal_tests:: -- --include-ignored --nocapture --test-threads=1
cargo test --offline --locked -j1 --manifest-path overlay_native/Cargo.toml recipes_are_candidates_only_for_the_current_class_and_item -- --include-ignored --nocapture --test-threads=1
```

独立调试回放三项通过，含三次原生装备卡识别，每卡仍为四条目标词条。品质冲突、损坏括号、图标遮住、错误区间、相邻行误认有负例。常规 `affix::` 45 通过、8 忽略。另跑 55 套、530 件目录回归，仍有 480 条回火与 356 条攻略强化。

主仓 debug 复验永恒三项、55 套目录、三张已装卡浏览共 5 项通过。常规装备识别 45 项通过、8 项默认忽略。

## 折行名称与首行撤销

2026-12-12。原生 OCR 已读到“勇武的乔里茨的獠”和“牙盔”，倒序取名丢失了上行。现复用同次 OCR，在同一标题带内核对相邻两行的文字尺寸、对齐、距离和唯一上行。单字结尾要求能与上行补全物品类型，如“胸”和“甲”。[已装锤](../overlay_native/tests/fixtures/equipment/eternal-hammer.png)的单字星形误读仍丢弃。首行也纳入卡片指纹，避免只换上行时旧结果继续可见。

[永恒头盔](../overlay_native/tests/fixtures/equipment/eternal-helm.png)对照 25BM 第 3 套，暗金名完整，普通属性 2 行、暗金效果 5 行，实读 47% 在目录 40–50% 内。第 5 套只保留原有 4 行普通属性。隔离对照 8 图 12 侧普通属性、效果、数值和换装差值一致。三个折行标题单独遮上行，修前全部未撤销，修后均在首帧撤销。主仓 debug 复跑 `wrapped_unique`、`equipment_replay::browse::` 和 `affix::sockets::` 含手动项，8 项通过。未新增 OCR，未以调试构建计时判定性能。

## 08 焦点卡首个可读帧到派发

[分段复算](../scripts/check-equipment-opening.cjs)使用 [08 真实整排、回访与整理记录](../overlay_native/tests/equipment-08-sorted.jsonl)。如同 `check-equipment-sort.cjs`，取 46 次悬停中的主流程，跳过 9 次前台重入，剔除冷首侧，按有高亮的 30 个热侧分别计算最近秩。逐侧总提交 P95 为 531.334 ms。首可读按最终标题及首个高亮行的边缘增益至少 85% 追溯，单独零行侧无此观测起点。零行焦点在同组有已装侧命中时仍计入两侧工作衔接。

| ms，P50 / P95 | 焦点 13 侧 | 已装 17 侧 |
| --- | ---: | ---: |
| 悬停到首可读 | 220.581 / 289.065 | 222.787 / 306.637 |
| 首可读到派发 | 37.525 / 77.070 | 107.975 / 123.235 |
| 派发到工作线程取走 | 0.018 / 0.082 | 27.164 / 65.902 |
| OCR | 108.205 / 142.048 | 76.945 / 146.140 |
| 结果就绪到提交 | 16.173 / 32.196 | 17.365 / 30.244 |
| 首可读到提交 | 177.961 / 204.969 | 250.215 / 304.334 |
| 悬停到提交 | 392.076 / 467.026 | 473.693 / 559.050 |

各行独立取分位数，不能逐列相加。以已装侧派发时刻加其排队时间再扣除焦点结果就绪时刻，负值取零，估得工作线程在双卡之间空等 P50 / P95 至多约 0.820 / 1.250 ms。派发时间记录于主循环返回后，估值含记录开销。提前排队已装侧很难省下整个排队时长。

### 试验判据和复验

只允许 2560×1440 的焦点装备在首读时提前派发。沿用同位置采样、14 ms 最短确认和 85 ms 截止。从同一候选的两帧里验证边框位置、正文覆盖、近白亮字和强边缘是否整体增亮，局部字形变化、内容过少及单行集中时回到原路径。提前时只向同一个 OCR 工作线程提交当前帧，日志 `scan.scanner.ready` 为 `fade`。已装、单符文、重试、保留代次、旧回包及文字戳核验继续使用原判断。没有新增截图、GPU 工作、OCR 模型或并发任务。

```powershell
node scripts/check-equipment-sort.cjs
node scripts/check-equipment-opening.cjs
cargo test --offline --locked -j1 --manifest-path overlay_native/Cargo.toml affix::fade_replay:: -- --include-ignored --test-threads=1 --nocapture
cargo test --offline --locked -j1 --manifest-path overlay_native/Cargo.toml affix:: -- --test-threads=1
```

按原回放环境提供 Windows ORT 和包含 `25BM-5.json` 的 `D4_IMPORT_EXPORT`。8 张 [08 原生装备图](../overlay_native/tests/fixtures/equipment)分别与 `inventory-restored.png` 合成 65%、84%、90% 前帧，随后在 +32、+64 ms 放入两张完整原图。沿用 `find::<false>`，旧判据 24/24 在 +64 ms 达标。新判据在三档下分别有 0/8、7/8、6/8 提前到 +32 ms，24/24 保留原本的 +64 ms 路径，冗余重试和已装提前均为 0。另测同一位置换头盔到裤子，不提前派发。25BM 第 5 套用实图跑 Windows OCR，胸甲焦点和已装各 2 行、共 2 次派发。再次提交焦点后直接换永恒裤子，旧胸甲回包未应用，已装无残留，裤子强度实读与目标均为 900。

旧日志没有逐帧原始字形，本试验只验证调度机会、实读及撤销。合成淡入无法证明游戏实际提前了几毫秒。实机需另抓完整 `D4_AFFIX_TRACE`，分别报告提前次数、重试、错卡、首可读后耗时及主流程端到端分位数。本次没有用 02 留出集选参数。

本分支与单枚符文、技能、预览合并后，两个历史脚本通过。release 默认 203 项通过、48 项忽略，淡入三项及职业、技能、插槽、装备等合计 36 项另跑通过。方案配对回放 3 项单独通过。

### F8 区分同名普通词条和回火

[25BM 第 5 套](https://www.d2core.com/d4/planner?bd=25BM&var=5) 裤子的 `gear.3.mods` 同时列出普通护甲 `X2_Armor_Greater` 2500 和回火护甲 `Tempered_Generic_Armor_Tier3` 2000。回放[迪博特的意志](../overlay_native/tests/fixtures/equipment/eternal-pants.png)，基础护甲 2505 不占词条，带防御图形的 +2524 仅命中回火。F8 维持 4/5，分别显示“本件回火 · 护甲值 +2524”“攻略回火 · 护甲值 2000”“普通词条 · 护甲值未读到”。未读到仅说明当前卡片未读出该目标。

- [胸甲稀有双卡](../overlay_native/tests/fixtures/equipment/chest-rare.png)、[胸甲传奇双卡](../overlay_native/tests/fixtures/equipment/chest-leg.png)和[头盔双卡](../overlay_native/tests/fixtures/equipment/helm-combo.png)两侧都没有读到这两个护甲目标。普通和回火各保留一项，分列“普通词条 · 护甲值未读到”“回火词条 · 护甲值待确认”。卡片或来源不完整时不列缺项。固有“不可摧毁”仍按目录独立核对，不占普通或回火目标。
- 55 套会话共 2505 个命名目标，2025 条普通、480 条回火。同槽同名的两类目标共 196 组，含生命上限 116、移动速度 39、冷却时间缩减 29、暴击几率 6、护甲值 6。用同一 DirectWrite 字体、分组和布置规则，逐槽模拟 501 组所有词条均未读出的画面。1024×576 双卡与 2560×1440 单卡分别有 66、8 条自然换行，最多 3、2 行，未截字或压卡。这是离线版面检查，未经修后实机目视验收。
- release 默认测试 209 通过、49 忽略。另以 `D4_IMPORT_EXPORT` 指向 55 套导出目录，以下专项 12 项全部通过。

```powershell
$env:D4_EQUIPMENT_WGC = (Resolve-Path overlay_native/tests/fixtures/equipment).Path
cargo test --release --offline --locked -j1 --manifest-path overlay_native/Cargo.toml --bin HongHUD-Overlay -- affix::traits:: compact_f8 --include-ignored --nocapture --test-threads=1
```

合并后另跑专项 12/12。14 时 36 分，永恒野蛮人 2560×1440 简中键鼠实测 F8 最后一行已明确为「普通词条 · 护甲值未读到」。保持 4/5，+2524 仍亮。F8 并列 +120 相符和 +90 不同。提交 463.589 ms，首个可读帧 186.522 ms。详情框 (1073,273) 宽 317 高 318，不压卡，转到能力页后收起。只核实一件，未通过速度验收。

## 已装神话剑的实读范围

[永恒连枷双卡](../overlay_native/tests/fixtures/equipment/eternal-flail.png)左侧的“先祖 神话暗金剑”对应[25BM 第 1 套](https://www.d2core.com/d4/planner?bd=25BM&var=1)至第 4 套 `gear.13` 的拉玛兰迪的杰作。原槽 `mythic=true`，同键 `1HSword_Unique_Barb_101` 的原始暗金目录 `isMythic=false`。修前只列目标。用一次 CPU OCR 读左卡，六套复用同一批行，前四套各标出 y 中线约 677、707、737、767 的四行，F8 为“拉玛兰迪的杰作 0.65%  卡面 [0.46-0.65]%  目录 0.35–0.50%”。第 5 套要求另一威能，第 6 套同名但未指定升格，均无这四行。效果不计入普通词条。

[暗黑核配装页脚本](https://www.d2core.com/assets/d4-planner.Djl-cZvJ.js)在暗金槽 `mythic` 为真时调用[公共脚本](https://www.d2core.com/assets/index-V0tx-Ooi.js)导出的 `ah`，对随机区间取上界乘 1.3 后按一位小数展示，网页不会给出游戏中印出的两端。此图的两端与目录各乘 1.3 后按两位小数四舍五入相符。下界只有这张实图佐证。匹配时只对单个两位小数的乘法百分比区间做此交叉核对，不补缺失值、不外推其他精度，不从品质推算。要求卡面神话暗金、同名同武器类型、实值、乘号、双端、条件和每秒损失 7% 怒气全部可见。遮住末行“气。”会让该帧的文字指纹失效。

按 [02 环境](highlight-baseline.md)提供 ORT 及含 55 套桌面导出的 `D4_IMPORT_EXPORT`，运行下列命令。55 套共 530 槽，160 件暗金中只有上述 4 槽符合此次范围校验条件。另测错标题、错品级、改代价、缺尾、缺乘号、越界、原生神话与其他精度。以上为离线复验，未测前台显示与性能。

```powershell
cargo test --offline --locked -j1 --manifest-path overlay_native/Cargo.toml -- mythic_sword_range gear_effects:: wrapped_unique eternal_flail compact_f8 --include-ignored --nocapture --test-threads=1
```

## 永恒连枷和已装剑的同名差值

2026-12-12，简中键鼠 2560×1440，永恒野蛮人，[25BM 第 5 套](https://www.d2core.com/d4/planner?bd=25BM&var=5)。[实图](../overlay_native/tests/fixtures/equipment/eternal-flail.png)焦点在 (1783,1000)，右侧削骨裂肤者是连枷，左侧已装拉玛兰迪的杰作是剑，强度均为 900。修前回放 F8 显示「同名词条差值待确认」。以下为修后 CPU OCR 与 F8 文字回放，普通命中仍为焦点 2/5、已装 3/5。

| 项目 | 已装实值 | 焦点实值或游戏明示损失 | F8 显示 |
| --- | --- | --- | --- |
| 点力量 | 225 | 160（−65） | 减少 65 |
| 暴击伤害增倍 | ×31% | ×18%，−13% 折到下一行 | 减少 13 个百分点 |
| 暴击几率 | +6.3% | 「装备时损失属性」下 +6.3% | 减少 6.3 个百分点 |

攻略槽 `gear.6` 重击威能和 `gear.13` 元素命运之威能均要求剑。两槽力量 180、暴击伤害增倍 0.25、回火暴击几率 0.025 都来自配装，未参与差值运算。Alt 切换两槽后结果相同，保留连枷与剑的类型差异，未推断具体手位、回火来源或实战总收益。损失区的 +35 资源上限、+63% 暴击伤害、独特能力和插槽 (1) 均未计入当前攻略目标。暴击伤害与暴击伤害增倍分开核对。

已装卡有独立的 25（+25）品质行。实值超过基础区间时，还须核对同槽、完整名称与区间、单位、两侧实值和游戏红字差值。单侧损失只认损失区红字与已装唯一同名值完全相符的目标。折行须在正文内紧接未闭合括号，带负号并闭合，位置和颜色都要符合。缺少依据仍显示待确认。实图首轮扫描两次完成双卡，切换比较无需重扫，单独遮住 −13% 下一帧焦点撤销。

修前除回放外，14 时 48 分实机 F8 同样为“同名词条差值待确认”。修后合入版 release 224 项通过、57 项按条件忽略。再跑比较、永恒品质、插槽、中断读卡、巅峰文字及手柄切换 25 项全过。设置 `D4_IMPORT_EXPORT` 后按 [02 环境](highlight-baseline.md)运行 `cargo test --release --offline --locked --manifest-path overlay_native/Cargo.toml eternal_flail_keeps -- --ignored --nocapture` 可复核三条具体变化。未改模型，独立铁匠小号红字仍漏 388 生命。修后双卡实测见下文。

## 主手元素命运的完整标题与效果

[赛季实机的第 2 张卡](../overlay_native/tests/socket-09-sword.jsonl)有 14 行。核对 25BM 第 5 套 `gear.13` 的 `Affix_legendary_generic_114`，目录 id 1485369。说明中间有空行，最后三行包括最多叠加 6 次的限制，仍属于同一威能。实读 48%，目录 40–60%。9 行正文独立于威能标题、剑种类、3 条普通命中与底部的 ×18% 物理伤害增倍头骨。攻略头骨为 ×28%，不作相符标记。

[实图](../overlay_native/tests/fixtures/gems/equipped-socket-main.png)的首行只读到“元素命运之皇家骨”，下一行独占一个“剑”。保持原首行选槽，仅识别到对应的威能前缀、传奇种类、同字高左对齐的单字续行与已核实武器类型完全一致时恢复标题。缺第一段、缺第二段、缺末行、改成 5 次、切到槽 6 重击均不亮这 9 行。遮住末行撤销。连同折行近似字、神话剑和头骨分离回归 5 项通过。标题修复为 CPU OCR 回放，未重新测量实机。

```powershell
cargo test --offline --locked -j1 --manifest-path overlay_native/Cargo.toml -- elemental_sword wrapped_unique mythic_sword_range equipped_sword_skull --include-ignored --test-threads=1
```

## 永恒连枷和神话剑前台复测

16:31–16:32，简中键鼠，2560×1440，永恒巅峰 266 野蛮人。临时 release，沿用上方两件 900 装备。用 `node scripts/check-eternal-flail.cjs` 复算 [五侧提交](../overlay_native/tests/equipment-08-eternal-flail.jsonl)。三次双卡和一次单卡 F8 均未与游戏卡片重叠。

- 实机悬停 (1782, 1000)，25BM 第 5 套，焦点 2/5、已装 3/5，三项损失逐一为力量 65、暴击伤害增倍 13 个百分点、暴击几率 6.3 个百分点。
- 原位切第 2 套，焦点 2/4、已装 3/4，第三项换成暴击伤害 63 个百分点。Alt 对照拉玛兰迪后，焦点 2/5、已装 4/5，多列资源上限损失 35，左卡效果四行全亮，Alt 间没有新扫描。此时双卡 F8 **仅列目录范围**，遗漏已装实值 0.65% 和卡面范围，另修。
- 移到已装剑 (2197, 793)，双卡撤下，单卡 9 行分别为武器类型 1、技能效果 4、普通词条 4。F8 见实值 0.65%、卡面 [0.46-0.65]% 与目录 0.35–0.50%，头骨 ×20% 与攻略 ×28% 分列。未换装或改造。

首对从指针观测起 511.726 / 679.493 ms，从首可读起 209.875 / 377.642 ms。原位切套首帧可读，两侧 174.862 / 364.182 ms。移到单卡 570.212 ms，首可读起 268.765 ms。总时延 4/5 超过 300 ms，可读起 2/5 超过。构建与回归同时进行，仅用于功能核对。

## F8 双卡效果来源

永恒野蛮人装备图 [永恒连枷](../overlay_native/tests/fixtures/equipment/eternal-flail.png)，25BM 第 2 套，2560×1440。原始 OCR 已读到已装剑的实际值，旧 F8 只列焦点上的攻略目标。改用当前 Alt 槽的效果模板逐项核验，在同一项有实读时保留卡片归属和完整区间。两侧实读完全相同才合为「焦点与已装」。不同槽位、缺目录或组件形状不一致时按侧保留。单卡正文沿用已有读数。仅在 F8 详情合并，未新增卡片扫描、识别或状态。

| 25BM/2 | 效果区 | 焦点相比已装 | 已装宝石 |
| --- | --- | --- | --- |
| 初始 gear.6 与切回 | 目标 优势大师的威能 40–60%，狂战士炼狱计数≥2、激活未知，附加目标精英伤害，各出现一次 | 力量少 65，暴击伤害增倍少 13 个百分点，暴击伤害少 63 个百分点 | 攻略头骨 x28% 物理伤害增倍，卡面 x20% 效果不同 |
| Alt 到 gear.13 | 已装 · 拉玛兰迪的杰作 0.65%  卡面 [0.46-0.65]%  目录 0.35–0.50% | 以上三项另加资源上限少 35 | 仍保留两条证据 |

同图 6→13→6 仅启动两次扫描。DirectWrite 排版核对逐组 UTF-16 总数完整、不裁切、不压卡。镜像传入、仅单卡、不同实值、同值、套装条件及目录代价分别断言。复验用已打包的 ORT 和带 gearEffects 的 55 份正式桌面会话目录 `D4_IMPORT_EXPORT`，单线程调试版离线专项 18 项通过。

```powershell
cargo test --offline --locked -j1 --manifest-path overlay_native/Cargo.toml --bin HongHUD-Overlay -- overlay::compact_ overlay::eternal_flail_ overlay::loose_f8_ f8_effects_ mythic_sword_range eternal_flail_keeps equipped_sword_skull gear_effects:: imprinted_helm_stops seal_is_tied eternal_equipment_keeps --include-ignored --test-threads=1
```

16:49 网络恢复后前台 release 复验，重新登录永恒野蛮人，在 (1782, 1000) 悬停同一连枷，F8 打开后按两次 Alt。实机读到焦点与已装 2/4、3/4 → 2/5、4/5 → 2/4、3/4。中间一次左侧 F8 看到已装剑 0.65% 及两个不同区间，换回后这行和资源上限差值一起消失。三次均保留头骨实际与目标差别，移到空格后详情撤销，未换装。

[复测记录](../overlay_native/tests/equipment-08-pair-effect.jsonl)用 `node scripts/check-eternal-flail.cjs` 连同旧样本核对，两次扫描、三次详情均无重叠，三项、四项、三项差值依次正确。日志核对面板和差值，正文由上述实图测试与前台检查核对。焦点和已装首次提交分别 422.782、568.500 ms，首可读起 209.826、355.544 ms，总时延 2/2 超过 300 ms，可读起 1/2 超过。

### 王冠普通护甲和回火生命

2026-12-12，永恒术士 [李奥瑞克的王冠](../overlay_native/tests/fixtures/gems/we-leoric.png) 850，品质 25（+25），已嬗变。55 套没有同名同款目标。25xA 第 5 套目标是 900 骇怖苦笑，实机 3/5 行，分别为意力 +120、普通生命 +1,441 和回火生命 +1,833。17 时 19 分前台 release 展开 F8，基础护甲 1,594、橙字护甲 +1,711 待核、本件回火生命 +1,833、攻略回火生命 1,500 均分列，两个空孔保持。移到背包空格时状态回到 `waiting_equipment`。无同款威能标记，未将“不可摧毁”当成“祖父”的固有属性。

目录 74415 中完整名称及范围一起核对。普通生命 [1,016–1,225] 和护甲 [780–980] 单独出现即可排除相同名字的回火请求。防御回火生命 [1,000–1,500]、护甲 [1,250–2,000] 须同时看到盾牌、准确整数与范围才读作本件回火实值。缺盾牌的数值仍待核，不能从橙字推出强化等级。

离线跨职业只检查读卡规则。原版 25BM 第 1 套把 +1,711 普通护甲误当回火目标，修后只保留普通生命，回火护甲缺失。25Cq 第 4 套三行分别在 y=483、519、626。25xA 第 5 套保持原三处 y=448、483、626。对应 `affix::traits:: empty_socket_cards --include-ignored --test-threads=1` 共 15 项通过，含 55 套和遮挡反例。

### 神话护符单字尾行和星号

2026-12-12 永恒术士 2560×1440，25xA 第 5 套。实机 F8 护符 900 命中 2/5、戒指 850 命中 1/5。护符名称折行，末行只有“焰”和强效星，原读数 `焰·*`。在原有两行字号、行距、对齐及排除装备提示的检查内，仅神话暗金的一字汉字续行可带窄范围的星号读数 `·` 或 `·*`，不把星号并入名称。

用同次 WGC 的 `tests/fixtures/gems/we-amulet.png` 和 `we-ring.png` 复测，读全“摩洛克的跳动之焰”，只标 y=432、575 两行，攻略“赫马特之石”仍列目标。八重神像只标 y=467，未把 +58% 暴击伤害当成伤害增倍，丰饶符印仍列目标。`D4_IMPORT_EXPORT` 指向已导出的会话，运行 `cargo test --bin HongHUD-Overlay -- wrapped_unique empty_socket_cards elemental_sword_includes --include-ignored --test-threads=1` 通过 5 项，覆盖错品质、星号单独成行、过宽、错位和原有剑名。该修复只验证名称及现有攻略行，不证明其他配方的词条来源。

### 普通冷却与回火冷却

2026-12-12 对照目录 74415，通用冷却缩减 `S04_CooldownReductionCDR` 和 `X2_Transfiguration_CooldownReductionCDR` 的范围分别为 5.0–8.0% 与 6.0–8.0%，回火 `Tempered_Generic_CDR_Tier3` 为 3.0–6.0%。护符实读 14.0% [5.0–8.0]%，戒指实读 8.0% [6.0–8.0]%。完整通用名、单位和区间一致时排除只要求回火的目标。缺区间、技能专属冷却及来源无法区分时保持待核，不能从数值超过上限推出强化次数。

对四张永恒术士 WGC（王冠、护符、戒指、聚能器）逐张跑全部 55 套，逐项比较 182 个有首选目标的结果，护符 y=504 撤回 12 次，戒指 y=609 撤回 7 次。目标、标签及其他行均未变。例 25xA 第 4 套对八重神像只保留 y=467，26c7 第 1 套对该戒指从只亮 y=609 改成零行。两卡沿用 `tests/fixtures/gems/we-{amulet,ring}.png`。按上节同一环境运行 `affix::traits:: wrapped_unique --include-ignored --test-threads=1` 通过 18 项。

## 铁匠小字的第二行损失

2026-12-13，第二阶段。对[铁匠保留图](../overlay_native/tests/fixtures/blacksmith-compare.jpg)重新跟踪，CPU ORT 已认出“·+388生命上限”，已装卡有完整区间且数值为 388。焦点卡第二行 81×13 像素，原红色判定要求至少 6 个亮红点，图中只有 3 个。此图已用于诊断，后续按回归样本管理。

仅在损失标题后、上一条目标损失已通过原红色检查、两行相邻且左对齐的情况下，对高 8–16 像素的小字补查。行内排除上下边缘，要求亮红点和饱和红色笔画同时存在，笔画横跨三个区段、有足够行数和总量。保持同目标、唯一、另一侧缺项、已装侧区间和数值完全一致等条件。不改 OCR、普通词条高亮和首行阈值。

- 修前缺生命 388，修后 debug、release 均为 missing loss rows=[]。强制核对怒气回复 +1、护甲 −382、全抗 −216、生命 −388，不能缺项或重复。反例含只有弱红、灰字、局部红点、横线、截断缓冲区。
- 102 侧缩放回放仍为 115/119 行、51/51 损失候选、50/51 双侧确认。1024 宽 Triangle 稀有胸甲的已装侧怒气回复区间仍不完整。25BM 第 5 套传奇胸甲、稀有胸甲、窗口裤子均各两次扫描，三组差值通过。
- 本次实机为赛季野蛮人背包，简中键鼠、2542×1333。用临时 debug 采集测试将当前双卡送入 AffixScanner 和 append_comparison，25BM 第 5 套，食尸鬼板甲胸对广袤胃衣，怒气回复减少 3、全抗减少 277，和屏幕一致。未复现实机同一件铁匠 388 胸甲，未测 F8 绘制。调试采集启动到双卡齐约 890 ms，不能作为 release 悬停延迟。
- [两轮静态计时](../overlay_native/tests/phase2-equipment-runs.jsonl)各 12 侧、27/27 行、3/3 错槽，无额外行、超时和闪烁。冷 P95 326.813 / 342.980 ms，热 P95 393.079 / 387.867 ms。每轮六个热侧有两个超过 300 ms。手柄背包已装侧排队 146.242 / 142.508 ms，手柄仓库已装侧 100.360 / 99.237 ms，均为回放。尚无实机加速结论。
- 悬浮层 release 首轮后台线程测试在工作开始前等待 2 秒超时，同一二进制完整重跑 288 通过、88 忽略。未改超时和线程逻辑。按前文导出 25BM-5 并配置 CPU ORT 后复算。

```powershell
cargo test --release --locked --offline --manifest-path overlay_native/Cargo.toml --bin HongHUD-Overlay -- smith_comparison_from_two_live_ocr_crops item_changes_from_game_tooltips red_loss_rows_across_scales --ignored --test-threads=1 --nocapture
node scripts/check-equipment-stash.cjs overlay_native/tests/phase2-equipment-runs.jsonl
```
