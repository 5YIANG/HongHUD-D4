# 五平台构筑导入

## 2026-12-20 部分配置与 74542 核对

本轮从下方 25 份构筑、89 套方案保存的原始字段重放，保留原始地址、变体标识和未识别字段。数量按方案内出现次数统计。客户端版本为 [3.3.1.74542](https://github.com/DiabloTools/d4data/tree/889e094f956f30355951c9250c7e079a336f62f2/json/base/meta)，核查 Item、ItemType、Affix、Aspect 引用及英文名称。目录显示文本的来源见本文末尾。

| Mobalytics 字段 | 修复前 | 修复后 |
| --- | ---: | ---: |
| 装备类型 | 378/440 | 402/440 |
| 普通及回火词缀 | 1903/2061 | 2059/2061 |
| 赫拉迪姆属性 | 76/148 | 148/148 |
| 嬗变词缀 | 0/47 | 47/47 |
| 嬗变威能 | 18/23 | 23/23 |
| 神符及封印词缀 | 62/292 | 269/292 |

普通及回火中 2051 条精确匹配，5 条仅确认词缀族，3 条仅确认回火效果。后两类不指定数值区间。详见 [Mobalytics 79 条原始字段和 74542 证据](mobalytics-s16-audit.md)。武器只在原始字段有可验证类型时确定子类。15 个灵魂碎片只有家族，未指定四个等级中的哪一级。来源未写的字段不生成目标。来源给了值但与职业、槽位冲突或对应多个记录时，保留原值和未确认提示。

InfinityBuilds 421 条装备记录中折叠了 10 条双手武器的副手镜像。核对同一物品、同一首孔和其余字段一致后，保留 411 件装备及 2178 条有效词缀。风暴利角之击和伊菲的恐狼图腾按 Item 的 snoItemType 分别识别为 FocusBookOffHand 和 OffHandTotem。

- [火墙巫师](https://mobalytics.gg/diablo-4/builds/sorcerer-firewall-endgame-build-guide) 的 Unique 和 Mythic 第五盘分别有两片互不连通的选点。即使计入已用雕文槽和对角相邻，两片仍各自只有一条已确认入口。核对旋转后的双方 Generic_Gate 后保留两条边，不推定先后次序。
- [死灵练级](https://mobalytics.gg/diablo-4/builds/necromancer-minion-leveling) 的 Leveling 1-60 起始盘无选点、无雕文。保留 Flesh Eater 的 16 个节点，按单盘展示。
- [灵巫闪避荆棘](https://infinitybuilds.gg/en/builds/PhhP0H-FeO) 的 3 套方案各有两块盘仅记录摆放坐标。按原始记录保留 5 盘，未配置的接门不连线。游戏内局部配置只对当前直接识别到的同向盘面标注节点，不提示下一块盘的接门。

复测时设置 D4_CLIENT_74542 为含 CoreTOC_flat.json 和 verify74542 的原始目录，D4_S16_ARTICLE_REPLAY 为本批 25 份重放输出目录，执行 `node --test test/integration/client-74542.test.cjs`。另将 D4_PLATFORM_REPLAY 指向重放输出并设置 D4_S16_REPLAY=1，运行下文的 platform_panels_offline。测试覆盖无配置、单件、部分装备、单盘、双盘和多入口，以及跨方案切换清空旧目标。

## 2026-12-20 两站第 16 赛季原文复测

桌面端 WebView2 重新读取了上批触发验证的全部 9 条原始链接。Mobalytics 术士、游侠、野蛮人共 13 套，InfinityBuilds 法师、游侠、死灵法师、德鲁伊、野蛮人、圣骑士共 27 套。网站验证在可见窗口中完成。

| 新增原文 | 实测结果 |
| --- | --- |
| [Mobalytics 全职业 1–70 级练级攻略](https://mobalytics.gg/diablo-4/news/best-season-16-leveling-builds) | 从正文按顺序提取 8 个职业，逐条导入共 25 套 |
| [InfinityBuilds 高塔 150 层五职业攻略](https://infinitybuilds.gg/zh/news/five-diablo-4-classes-have-already-cleared-tier-150-in-season-16) | 中文原文指向 5 份英文配装，共 20 套 |
| [Mobalytics 终局榜](https://mobalytics.gg/diablo-4/tier-list) | 另测 [死亡陷阱](https://mobalytics.gg/diablo-4/builds/rogue-death-trap)、[灵巫](https://mobalytics.gg/diablo-4/builds/spiritborn-sunbirds-gorget-endgame)、[火墙](https://mobalytics.gg/diablo-4/builds/sorcerer-firewall-endgame-build-guide) |
| [InfinityBuilds S16 配装榜](https://infinitybuilds.gg/zh/builds) | 另测 [术士末日](https://infinitybuilds.gg/zh/builds/doom-warlock-Hv5kS5FEuw)、[法师陨石](https://infinitybuilds.gg/zh/builds/meteor-mekunas-meteorkuna-sorcerer-xrQwTDNA21)、[灵巫凤凰涅槃](https://infinitybuilds.gg/zh/builds/30-spiritborn-krV8hctyMv) |

按平台构筑标识去重，德鲁伊践踏、游侠刀舞、法师陨石的中英文链接各计一次。共 25 份构筑、89 套方案，其中 88 套含技能，另有术士独立战争计划。原文候选不保存正文，选中后保留原文和构筑地址。

Mobalytics 野蛮人练级的 ENDGAME PLANNER 是空占位。术士 1–14 和圣骑士 1–24 只给了赛季封印、护身符和技能等数据，不补用后期装备。火墙和死灵练级后续核对结果见上节。

## 2026-12-19 第 16 赛季原文导入复测

从 [Maxroll 终局榜](https://maxroll.gg/d4/tierlists/endgame-tier-list) 按梯度与职业选样，未按阅读量排序。桌面端 WebView2 从左列原文开始，自动读取文章返回的模拟器地址，导入后检查方案选择、缓存重开和原文地址。10 篇覆盖 8 个职业，共 44 套可见方案。

| 原始攻略 | 文中解析出的模拟器与方案 | 可见方案数 |
| --- | --- | ---: |
| [旋风斩野蛮人](https://maxroll.gg/d4/build-guides/whirlwind-barbarian-guide) | [n42m2s0u#3](https://maxroll.gg/d4/planner/n42m2s0u#3) | 5 |
| [球状闪电巫师](https://maxroll.gg/d4/build-guides/ball-lightning-sorcerer-guide) | [4v2jkg03#3](https://maxroll.gg/d4/planner/4v2jkg03#3) | 4 |
| [践踏德鲁伊](https://maxroll.gg/d4/build-guides/trample-druid-guide) | [2v4n6c02#2](https://maxroll.gg/d4/planner/2v4n6c02#2) | 5 |
| [盾冲圣骑士](https://maxroll.gg/d4/build-guides/shield-charge-paladin-guide) | [i339l008#3](https://maxroll.gg/d4/planner/i339l008#3) | 3 |
| [乱舞游侠](https://maxroll.gg/d4/build-guides/flurry-rogue-guide) | [3d8faw0g#5](https://maxroll.gg/d4/planner/3d8faw0g#5) | 8 |
| [刀锋之舞游侠](https://maxroll.gg/d4/build-guides/dance-of-knives-rogue-guide) | [fb76so02#3](https://maxroll.gg/d4/planner/fb76so02#3) | 5 |
| [陨石巫师](https://maxroll.gg/d4/build-guides/meteor-sorcerer-guide) | [4v2pks03#3](https://maxroll.gg/d4/planner/4v2pks03#3) | 3 |
| [Dread Claws 术士](https://maxroll.gg/d4/build-guides/dread-claws-warlock-guide) | [k1230j03#3](https://maxroll.gg/d4/planner/k1230j03#3) | 3 |
| [Thrash 灵巫](https://maxroll.gg/d4/build-guides/thrash-spiritborn-guide) | [6445gd08#4](https://maxroll.gg/d4/planner/6445gd08#4) | 4 |
| [骨魂死灵法师](https://maxroll.gg/d4/build-guides/bone-spirit-necromancer-guide) | [tm49ku0q#1](https://maxroll.gg/d4/planner/tm49ku0q#1) | 4 |

7 篇原文的 plannerProfile.public 为 false，但正文嵌入可见方案，模拟器允许匿名读取。仅接受当前文章中链接与档案 ID 一致的有效构筑块，跳过预览、删除项和关联文章。按访客可见顺序从 1 编号，优先使用原文片段。无片段且没有 embeds 时按 activeProfile 换算。旧缓存从 0 编号，导入带编号的链接时重新读取。旋风斩的第 3 套为 Endgame。

其余四站使用原站构筑页，未单独覆盖独立文章页。五站在线共成功 18/27 条，82 套方案。下表仅统计本轮在线结果。

| 平台与样本 | 成功链接 | 方案 | 限制 |
| --- | ---: | ---: | --- |
| 暗黑核 [25I3](https://www.d2core.com/d4/planner?bd=25I3)、[25xA](https://www.d2core.com/d4/planner?bd=25xA)、[25At](https://www.d2core.com/d4/planner?bd=25At) | 3/3 | 26 | 直接导入构筑 |
| D4Builds [球状闪电](https://d4builds.gg/builds/ball-lightning-sorcerer-endgame/)、[圣盾](https://d4builds.gg/builds/blessed-shield-paladin-endgame/)、[召唤死灵](https://d4builds.gg/builds/minion-necromancer-endgame/) | 3/3 | 5 | 部分宝石没有等级 |
| Mobalytics [践踏](https://mobalytics.gg/diablo-4/builds/druid-trample-endgame-build-guide)、[球状闪电](https://mobalytics.gg/diablo-4/builds/sorcerer-ball-lightning-endgame-build-guide) | 2/5 | 7 | 术士、游侠、野蛮人触发网站验证 |
| [InfinityBuilds](https://infinitybuilds.gg/zh/builds/WX_tGzXNR7) | 0/6 | 0 | 全部触发网站验证 |

D4Builds 召唤死灵第 5 盘有两个相邻候选，来源没有明确父盘。仅当原始 selectedTiles 首次进入该盘前后两步连续、且双方节点分别紧邻旋转后相对的客户端接门时，才从多个候选中确定唯一连接。证据不足时保留未知。

桌面面板离线复测另加 8 份既有样本，合计 26 份构筑、120 套技能方案，未计作新增在线成功。导入成功不表示每个词缀均有客户端映射。

## 2026-12-19 第 16 赛季实测

24 份公开构筑均核对了来源赛季。各站热度口径不同，Maxroll 没有可核实的站内浏览排名。以下记录与下方五份早期回归样本分开统计。

| 平台 | 选取依据 | 本轮原页 | 变体数 |
| --- | --- | --- | ---: |
| 暗黑核 | 总榜前十，按详情页核对赛季 | [巫师](https://www.d2core.com/d4/planner?bd=25I3)、[术士](https://www.d2core.com/d4/planner?bd=25xA)、[灵巫](https://www.d2core.com/d4/planner?bd=25At)、[死灵](https://www.d2core.com/d4/planner?bd=25Ks)、[德鲁伊](https://www.d2core.com/d4/planner?bd=25IB)、[野蛮人](https://www.d2core.com/d4/planner?bd=25BM) | 45 |
| D4Builds | S16 Meta 与终局 S 档 | [灵巫](https://d4builds.gg/builds/evade-spiritborn-endgame/)、[野蛮人](https://d4builds.gg/builds/flay-barbarian-endgame/)、[术士](https://d4builds.gg/builds/umbral-chains-warlock-endgame/) | 4 |
| Maxroll | 12 月 Planner，参考引用视频播放量 | [德鲁伊](https://maxroll.gg/d4/planner/2v4n6c02)、[游侠](https://maxroll.gg/d4/planner/iq3qx80u)、[圣骑士](https://maxroll.gg/d4/planner/nq725t08)、[术士](https://maxroll.gg/d4/planner/4m7e6107)、[野蛮人](https://maxroll.gg/d4/planner/anaghn02#1) | 19 |
| Mobalytics | 精选页与详情页，12 月更新 | [德鲁伊](https://mobalytics.gg/diablo-4/builds/druid-trample-endgame-build-guide)、[术士](https://mobalytics.gg/diablo-4/builds/warlock-dread-claws)、[游侠](https://mobalytics.gg/diablo-4/builds/rogue-shadow-endgame-build-guide)、[巫师](https://mobalytics.gg/diablo-4/builds/sorcerer-ball-lightning-endgame-build-guide)、[野蛮人](https://mobalytics.gg/diablo-4/builds/barbarian-whirl-wind-barb) | 20 |
| InfinityBuilds | 本季精选及旋风斩原页 | [巫师](https://infinitybuilds.gg/zh/builds/ball-lightning-mekunas-ballkuna-sorcerer-tqojtUdf0y)、[游侠](https://infinitybuilds.gg/zh/builds/16-wismoon-rogue-ZMq30SMH2C)、[死灵](https://infinitybuilds.gg/zh/builds/s16-1130-necromancer-s7mhbc9nEw)、[德鲁伊](https://infinitybuilds.gg/zh/builds/s16-trample-leap-druid-NzStdbkhKH)、[野蛮人](https://infinitybuilds.gg/en/builds/barbarian-fL8P6vVSqI) | 26 |

WebView2 与悬浮层回放覆盖八个职业。114 个变体中有 112 套含技能的方案，另有暗黑核的备忘录和 Mobalytics 术士的独立战争计划各一条。将 D4_PLATFORM_REPLAY 指向这组快照并设置 D4_S16_REPLAY=1 可运行文末两项批量回放。回放按来源核对，练级阶段允许少于五块盘。

实机仅覆盖野蛮人。暗黑核 25BM 第六套实测装备、技能树和巅峰双盘视野，缩小后显示 112 个标记。D4Builds 剥皮实测技能树，当前角色的可见巅峰盘未定位。Maxroll Starter 实测技能目标。Mobalytics Selig 与 InfinityBuilds Paragon 100-200 在同一双手锤上分别显示 2/5 与 3/5。命中数随游戏装备和攻略变化。未实测战争计划和佣兵面板。

仍需证据的字段包括未指明的宝石等级、未选择的援兵触发条件、部分护身符词缀和武器子类型。德鲁伊 grizzly-rage-fortify、地下城 Pathfinder 和超过目录上限的 Greater Helltide 选择保留来源值。客户端 74542 的同名雕文键按职业分别取名，避免将巫师加固显示成德鲁伊保护者。

## 导入方式与早期样本

桌面端用 WebView2 直接访问公开站点及其数据源。下载、解析、映射、选择、版本保存均在本机完成。游戏悬浮层读取已选方案，不连接攻略平台。首次读取和检查更新需要联网，已保存的方案可以离线切换。第三方站点仍能看到正常浏览请求，可能要求在窗口内完成验证。

| 来源与样本 | 原始输入 | 方案定位与已知边界 |
| --- | --- | --- |
| [暗黑核](https://www.d2core.com/d4/planner?bd=25BM&var=5) | 页面公开构筑、变体与对应版本目录 | 保留原编号，var 从 1 开始 |
| [Maxroll](https://maxroll.gg/d4/planner/kh52x506) | planners.maxroll.gg 的公开档案、profiles 和嵌套装备引用 | 过滤隐藏方案，按访客顺序从 1 编号。SoJFakeGem 仅识别种类 |
| [D4Builds](https://d4builds.gg/builds/ball-lightning-sorcerer-endgame/?var=0) | 页面数据解析出 UUID，读取站点公开 Firestore 文档与技能树、战争计划表 | var 从 0 开始。部分英文同名词缀、无等级的宝石和超过当前目录上限的点数不能直接映射 |
| [Mobalytics](https://mobalytics.gg/diablo-4/builds/barbarian-whirl-wind-barb) | 页面预加载的主文档、buildVariants.values 和 childrenVariants | 以 activeVariantId 匹配。部分武器仅有大类，部分宝石无等级 |
| [InfinityBuilds](https://infinitybuilds.gg/en/builds/barbarian-fL8P6vVSqI?variant=v-mx3ifexk-n0yux) | 页面 Next.js Flight 字符串中的公开构筑 | 按 variant 匹配。门坐标已旋转，普通节点使用原坐标，旧版威能不自动替换为新版 |

## 文章和变体

支持 Maxroll 的 /d4/build-guides/、Mobalytics 的 /diablo-4/guides/ 和 /diablo-4/news/、InfinityBuilds 带语言前缀的 /guides/ 和 /news/ 路径。扫描正文内可识别的公开链接、嵌入框及模拟器标识，过滤导航和推荐区域，最多提供 32 个候选。选择后保留原文地址和构筑地址，不保存攻略正文。单个构筑的变体一起导入。Mobalytics 构筑正文中的其他链接在预览里选择。仅有图片、登录后内容、站点未公开或通过其他交互加载的构筑可能无法发现。

## 客户端 3.3.1.74542 核对记录

依据 [DiabloTools 的 74542 数据导出](https://github.com/DiabloTools/d4data/tree/889e094f956f30355951c9250c7e079a336f62f2/json)。下表按上方四份外站样本的每次装备引用计数，威能包含嬗变。词缀列统计可与 Affix SNO 和回火标志核对的条目。计数只覆盖样本中已映射的项目，不能证明每个攻略的每个属性都可恢复。

| 来源 | 变体 | 传奇威能 | 暗金和神话物品 | 装备词缀 |
| --- | ---: | ---: | ---: | ---: |
| Mobalytics | 4 | 36 | 16 | 239，另 1 条仅能确定词缀族 |
| InfinityBuilds | 3 | 25 | 14 | 180 |
| Maxroll | 3 | 22 | 8 | 137 |
| D4Builds | 3 | 18 | 12 | 126 |

- 野蛮人武器候选取自 161 条 ItemType 记录的 fUsableByClass 和 arBodySlots。身体槽位 11 仅剩 Mace2H，12 允许 Axe2H、Polearm 和 Sword2H，14、15 存在多种单手武器。Mobalytics 的 5 件双持和 2 件劈砍装备未声明具体子类。双手剑专精独立于实际武器。旋风斩 206435 引用 [AnyBarbArsenal 1356421](https://raw.githubusercontent.com/DiabloTools/d4data/889e094f9/json/base/meta/ItemRequirement/AnyBarbArsenal.irq.json)，原站明确选择双手钝器。词缀族 2736495953 包括不同伤害区间，仅显示共享属性名称。
- Mobalytics 43 个、D4Builds 21 个宝石孔提供种类。每种对应 9 条 Item 记录。Maxroll 的 [SoJ_FakeGem_Ruby](https://raw.githubusercontent.com/DiabloTools/d4data/889e094f9/json/base/meta/Item/SoJ_FakeGem_Ruby.itm.json) 属于 SoJFakeGem，外观引用的图标不能证明等级。
- Mobalytics 两套方案的 new-seal 只给传奇品质。客户端 [2609197](https://raw.githubusercontent.com/DiabloTools/d4data/889e094f9/json/base/meta/Affix/Talisman_SealAffix_AdditionalCharmSlot.aff.json) 可额外增加一个插槽，不能从 6 颗神符推定基础封印。D4Builds 两套方案给出了唯一的套装折扣效果，沿 Item 2622269 的 arForcedAffixes 核对到 Affix 2437380。另一套只给插槽加一，具体型号仍未知。单独的 Damage 同时符合通用和套装词缀，保留原文。
- 对 607 条 AspectDefinition 读取 snoAffix。InfinityBuilds 的 [049](https://raw.githubusercontent.com/DiabloTools/d4data/889e094f9/json/base/meta/Aspect/Asp_Legendary_Druid_049.asp.json) 与 [114](https://raw.githubusercontent.com/DiabloTools/d4data/889e094f9/json/base/meta/Aspect/Asp_Legendary_Druid_114.asp.json) 分别指向 2542658、2542976。祖父 223271 与 S14 的 2646279 分开保存。CritChance 577051 和物理伤害回火 1939855 通过属性 275、254 与英文 AttributeDescriptions 核对倍率，不能借用其他词缀的区间。
- Mobalytics 以玩家旋风斩触发援兵。Maxroll 的 4 套佣兵 SkillKit 共 72 个可选节点，按各自 dwID 和 [SkillTreeRewards](https://raw.githubusercontent.com/DiabloTools/d4data/889e094f9/json/base/meta/GameBalance/SkillTreeRewards.gam.json) 关联。D4Builds 的技能串按 id 减一读取，其 Skill Cast 对应任意战斗技能。InfinityBuilds 的苏博按页面悬停核对了 17 Wire Trap、11 Ready At Hand、14 Cover Fire、9 Opening Fire，其他未验证索引保持未知。
- [战术树奖励](https://raw.githubusercontent.com/DiabloTools/d4data/889e094f9/json/base/meta/Reputation/Warplans_General.rep.json) 共 12 点。D4Builds 的 Greater Helltide 提供 3 点，节点 771 上限为 1，保留冲突。地下城 [74043 版 Pathfinder](https://raw.githubusercontent.com/DiabloTools/d4data/75e619f0d/json/enUS_Text/meta/StringList/Power_Warplans_Undercity_9.stl.json) 与 [74542 版 Thief’s Gambit](https://raw.githubusercontent.com/DiabloTools/d4data/889e094f9/json/enUS_Text/meta/StringList/Power_Warplans_Undercity_9.stl.json) 使用同一字符串标识但效果已改变。Mobalytics 同时列出两者，保留 49 个可确认点和原始选择。InfinityBuilds 的本次样本未填战争计划。

## 字段与来源

- 原始变体的选择字段保存在 variants[].source.raw 中，清除作者正文和账号信息。暗黑核继续使用原有 source 格式。来源网址、站点、目录版本信息和缺失原因随快照保存。平台的编号不会作为游戏 ID。
- 技能按职业、节点与技能引用核对，分别保存终点、顺序、技能栏和职业机制。巅峰盘按盘、节点、旋转、相邻门与雕文处理。只知道终点时不生成加点顺序。
- 装备按槽位、Item、ItemType、威能和 Affix 匹配，另存回火、强化、镶嵌、护身符和印记。武器子类型缺失时桌面显示槽位和已知描述，悬浮层跳过无法可靠绑定的目标。战争计划按分支和节点核对。佣兵、人选、技能、触发条件分别处理。
- 按[游戏数据建模](game-data.md)核对客户端 74542 的标识。简中与英文名称、属性模板来自暗黑核发布的 74415 游戏目录，按相同键匹配，存在版本差异。英文切换仅影响桌面端可匹配的游戏文本，作者命名、未匹配文本及 OCR 对照保留原文。软件界面、悬浮层识别语言仍为中文。语言设置存放在应用本机目录 game-language.txt。

## 生成与验证

构建默认读取仓库的 data/import-catalog.json.gz 和 data/import-enUS.json.gz，无需下载目录。更新数据前先准备本机输入目录。

1. 从 [74542 对应的 CoreTOC](https://raw.githubusercontent.com/DiabloTools/d4data/889e094f9/json/CoreTOC_flat.json) 保存 CoreTOC_flat.json。核对 data/game-items.json 的版本及补充 Item 的 snoItemType。
2. dirs.json 使用暗黑核回放目录的键值对象。每个 zhCN_目录名 对应原始中文 JSON，paragon 使用该 JSON 的完整 URL 为键。目录名依次为 gem、mercenary、aspect、paragon、uniqueItem、affix、expertise、rune、talisman、warplan、skilltree、skills、horadricPower。目录地址格式为 `https://cloudstorage.d2core.com/data/d4/74415/{目录名}_{语言}.json?env=prod&v=2026120301`。英文使用 enUS，保存为 en-目录名.json，跳过 horadricPower。
3. 将固定提交 json/ 下使用的记录放入输入目录的 verify74542/，把相对路径的斜线改成短横线，例如 base-meta-Aspect-Asp_Legendary_Druid_049.asp.json。按 CoreTOC 取 98、128 组全部有效记录，排除 Axe Bad Data，另取 SoJ_FakeGem 系列和生成脚本引用的 Item、Affix、Power、ItemRequirement、Recipe、Reputation 和英文 StringList。运行 `node scripts/assets/build-import-catalog.mjs .local/输入目录`，默认校验引用并输出长度和 SHA-256。核对后加 `--write` 更新正式资源。
4. 按 [回归测试入口](../test/README.md) 运行。在线桌面测试使用 D4_LIVE_LINKS（每行一个链接）和 D4_LIVE_EXPORT（已有的绝对目录），运行 `cargo test --locked --manifest-path src/desktop/Cargo.toml live_platform_imports -- --ignored --nocapture`。D4_LIVE_VERIFY=1 时显示站点验证窗口。
5. D4_PLATFORM_CAPTURE 指向上表导出的两份旋风斩样本，运行 `node --test test/integration/platform-replay.test.cjs`。D4_PLATFORM_REPLAY 指向五份构筑快照，D4_PLATFORM_ASSETS 指向发行目录 data/assets，运行 `cargo test --locked --manifest-path src/overlay/Cargo.toml five_platform_desktop_builds_reach_overlay -- --ignored --nocapture`。快照回放不能验证游戏实际画面、鼠标悬停和当前客户端的识别率。
6. D4_CLIENT_74542 指向含 CoreTOC 和 verify74542 的输入目录。补齐快照引用的物品、词缀及威能英文 StringList 后运行 `node --test test/integration/client-74542.test.cjs`。用 `cargo test --locked --manifest-path src/desktop/Cargo.toml platform_panels_offline -- --ignored` 验证缓存、佣兵绑定和桌面显示。
