# 10 职业机制取样和实机检查

2026-12-12。已核对 [01 采样](highlight-coverage.md)中的 10 份公开配装、55 套变体、8 职业。下表列出攻略声明及需核对的游戏场景。文末单列野蛮人专精页实图和验证边界。

## 字段和核验方法

[配装页面](https://www.d2core.com/d4/planner?bd=25BM&var=5)的技能标签使用公开的 `state.ssr.data["d4_build_" + bd].data.variants`。按来源职业 `char` 和原始键连接[简中职业目录](https://cloudstorage.d2core.com/data/d4/74415/expertise_zhCN.json?env=prod&v=2026120301)与[技能目录](https://cloudstorage.d2core.com/data/d4/74415/skills_zhCN.json?env=prod&v=2026120301)。03 协议将原始数组保存在 `variants[].source.expertise` 和 `variants[].source.equipSkills`，`source.number` 从 1 开始。对照时带上配装、修订、职业和变体号。来源的 ptr/live 仅描述配装渠道。

[离线样本](../test/fixtures/class-mechanics.json)保留两类数组、修订、112 条职业目录的必要字段以及相关技能的名称、图标和修饰键。用 [node test/overlay/check-class-mechanics.cjs](../test/overlay/check-class-mechanics.cjs) 核对。另传 01 样本根目录可从 `dirs.json`、原始配装和 `exports` 内 55 份会话逐项复算。8 职业共 118 个选择均能在本职业唯一解析，涵盖 36 个不同键，其中 88 个为平铺数组项，30 个来自德鲁伊分组。只有 25xz 第 6 套为空。

## 八职业采样

| 职业及变体数 | 公开方案与实际选择 | 界面上需确认的证据 | 对照与易错条件 |
| --- | --- | --- | --- |
| 野蛮人 6 | [25BM 第 5 套](https://www.d2core.com/d4/planner?bd=25BM&var=5) 长柄武器专精，突刺打击双持，旋风斩双手钝击 | 武器专精页的技巧槽与当前选中项，技能分配页每招的武器文字 | 悬停、熟练等级、技巧槽选择分别读。第 4 套旋风斩为自动。 |
| 德鲁伊 7 | [25xz 第 1 套](https://www.d2core.com/d4/planner?bd=25xz&var=1) 鹿灵、镰爪、狼性焕发与灾祸持久、施虐 | 恩惠页鹿、鹰、狼、蛇四组，核对狼组两项及绑定状态 | 第 2 套狼组顺序反转，第 3 套双选转到蛇组。第 6 套无选择，须撤旧标。 |
| 死灵法师 4 | [25Ks 第 1 套](https://www.d2core.com/d4/planner?bd=25Ks&var=1) 夺魂者升级 B、暗影法师升级 B、钢铁傀儡牺牲 | 仆从面板先辨兵种和子类，再辨升级 A/B 或牺牲 | 三种兵种重复使用“升级 B”“牺牲”。第 3 套夺魂者改 A，第 4 套钢铁傀儡改 A。 |
| 游侠 5 | [25GM 第 1 套](https://www.d2core.com/d4/planner?bd=25GM&var=1) 心眼，`T1_N1` | 专精页当前选中边框、详情与锁定文字 | 第 2 套变为预备 `T1_N2`，目录还有连击点数。悬停其他项后已选状态应不变。 |
| 巫师 17 | [25Cq 第 1 套](https://www.d2core.com/d4/planner?bd=25Cq&var=1) 焚烧、寒冰甲 | 技能分配界面两个附魔位及解锁标志。按 `keywordMode=enchantment` 和 `keywordSkillId` 核对技能 | [25I3 第 1 套](https://www.d2core.com/d4/planner?bd=25I3&var=1) 与 25Cq 第 2 套对同一对技能顺序相反。勿将常规技能栏的同图标计作附魔。 |
| 魂灵师 7 | [25At 第 1 套](https://www.d2core.com/d4/planner?bd=25At&var=1) `eagle_sun` 与 `eagle_moon` 都叫天鹰 | 核验主副灵分组及日月标识，按目录 `category` 分开定位 | 第 4 套为天鹰与猎豹。主副槽同名时也须分别确认，勿依据数组位置断定分组。 |
| 圣骑士 1 | [26c7 第 1 套](https://www.d2core.com/d4/planner?bd=26c7&var=1) 狂热者，`Paladin_Oath_Zealot` | 誓言页确认当前誓言和锁定提示 | 目录另有主宰者、审判者、虔信者。本样本无另一誓言变体，需另采。 |
| 术士 8 | [25xA 第 1 套](https://www.d2core.com/d4/planner?bd=25xA&var=1) 战术大师碎片与亵渎残片 | 碎片和残片分别核对 `category=shard/fragment`，两项 `group=mastermind` | 第 5 套为仪祭者碎片与深渊残片。切换主组后须撤旧子选，禁止跨组配对。 |

## 野蛮人操作记录建议

1. 打开角色页，按当前键位提示进入职业专精。记录全景、当前技巧槽、长柄武器专精悬停及相邻非目标悬停。来源只有 `Barbarian_WeaponExpertise_2HPolearm`，目录 `ranks=10` 表示上限。巅峰等级不能证明已选中或已解锁。
2. 打开技能分配页，只悬停不切换武器。25BM 第 5 套第 5 个来源栏位是突刺打击，键 `barbarian_lunging_strike`，图标 3162284554，分配 `dual`。第 6 个是旋风斩，键 `barbarian_whirlwind`，图标 3374508764，分配 `blunt`。核对文字和图标，另记实际游戏键位。此处槽号是配装数组序号。
3. 同一画面改选第 4 套，旋风斩改为 `auto`，图标 142917427。第 3 套双重横扫和第 4 套狂乱都只列备选 `[dual]`，实际 `arsenal=null`，不据此宣布已分配。关页、切错职业、遮挡和失焦都应撤销过期结果。

## 与 12 技能栏共用的边界

330 个来源栏位中，空槽 8 个，322 个有技能键。逐招武器字段仅 6 个明确赋值，分别为 `blunt` 4 次、`dual` 和 `auto` 各 1 次，另有 301 个 null、23 个缺键。26 个备选值不能当作 26 次分配。

322 个技能按职业和技能键均能定位，889 个修饰键均在相应技能的 `mods[].engName` 中唯一匹配。仅 230 个槽位与默认图标相同，90 个与已选修饰的图标相同。另 2 个是 [25At 第 4 套](https://www.d2core.com/d4/planner?bd=25At&var=4) 第 1 槽吞噬者和 [26b0 第 2 套](https://www.d2core.com/d4/planner?bd=26b0&var=2) 第 3 槽魔宠，等级为 0、修饰为空，图标却与目录中未选的修饰一致。保留原值，不能反推已选修饰。总计有 22 个非空槽的等级为 0，不能仅据此宣布玩家已学、已装或未装。

## 第 10 项已验证范围

- [公开配装导入](../src/desktop/web/read_build.js)在 v1 的 `source` 和原始数组之外可选地携带 `classCatalog`。仅保存本职业引用的机制行、巫师附魔和明确分配武器的技能条目。缺失或重复的条目不借用其他职业的同名选项。目录超出 IPC 限制时优先保留原始方案。旧缓存无目录仍可读取。
- [共享解析](../src/shared/build_data/class_mechanics.rs)用职业与原始键核对，按变体检查互斥、绑定和分组。德鲁伊双选限定同一兽灵，死灵法师按兵种核对升级或牺牲，巫师核对附魔技能 ID，魂灵师以日月区分同名，术士拒绝跨组残片。野蛮人的实际分配字段必须在对应技能备选中且图标能由本技能或已选修饰解释。机制与武器分配独立验证。目录等级上限和技能投入分别保存，不产生游戏等级提示。
- 桌面技能页展示“攻略目标”，切换变体、配装、标签页或载入缺目录的缓存会更新或隐藏。角色职业已确认且与配装相符、技能树已定位时，浮层状态栏可复用同一提示。提示在载入快照时生成，读帧时只核对职业并取当前变体。该文案没有标注角色在职业面板中实际已选、已解锁或已绑定。
- 2026-12-12 在独立副本串行验证。10 份公开快照导入后的 IPC 为 60,142 至 315,045 字节，25GM 和 26b0 保持原有部分导入状态。新导出 55 份桌面会话，浮层复算得到 8 职业、118 项选择、6 项武器分配、1 套无目标。Node 导入与面板模拟 38 项通过，桌面 debug 默认 18 项通过、4 项忽略，另跑真实会话往返 1 项通过。浮层的来源、角色职业判定和桌面会话测试含手动项 23 项通过。职业颜色测试含构造帧，不能据此认定八个专属页面已实测。野蛮人专精实图见下节，其他职业的实机槽位、等级、锁定、已选边框与悬停对照均待核验。

### 复跑

沿用 [02 本机原生工具链](highlight-baseline.md)与 [03 离线快照](highlight-import.md)。先运行不需要联网的目录核对，再开启 01 原始快照回放。导出目录使用本轮专用位置，避免混入旧会话。

```powershell
node test/overlay/check-class-mechanics.cjs
$env:D4_IMPORT_REPLAY = Join-Path $env:TEMP 'honghud-coverage-20261212'
$env:HONGHUD_PLANNER_FIXTURES = $env:D4_IMPORT_REPLAY
Remove-Item Env:D4_IMPORT_EXPORT -ErrorAction SilentlyContinue
node --test --test-concurrency=1 test/desktop/read_build.test.cjs test/desktop/selection.test.cjs
$env:D4_IMPORT_EXPORT = Join-Path $env:TEMP 'honghud-class-10-export'
cargo test --offline --locked -j1 --manifest-path src/desktop/Cargo.toml -- --test-threads=1
cargo test --offline --locked -j1 --manifest-path src/desktop/Cargo.toml public_plans_round_trip_through_desktop_selection -- --ignored --test-threads=1 --nocapture
cargo test --offline --locked -j1 --manifest-path src/overlay/Cargo.toml -- build_data:: character_class:: desktop_session:: --include-ignored --test-threads=1
```

本分支接入装备和回火后复验。Node 全部 41 项、桌面端默认 21 项和真实往返 1 项通过。浮层 release 默认 182 项通过，32 项默认忽略。另单跑职业机制 4 项、两项真实导出检查、回火 4 项和铁匠绘制 1 项均通过。55 份新会话逐一传到浮层，包含 118 项职业选择、6 项武器分配和 1 套空选择。

## 野蛮人武器专精页

2026-12-12，简中鼠标右侧面板，2560 × 1440 WGC。三张脱敏原图来自同一角色。仅覆盖该布局。图中七行从上到下是单手斧、单手锤、单手剑、双手斧、长柄武器、双手剑、双手锤，顺序与目录不同。

| 图与交互 | 画面真值 | 回放结果 |
| --- | --- | --- |
| [专精页](../test/fixtures/class/expertise-side.png) | 右侧页签选中，左下技巧槽为长柄武器，长柄行 10/10 | 25BM 第 5 套在 (2059, 926) 下划 144 × 3 像素短线，不盖文字和进度条 |
| [当前技巧悬停](../test/fixtures/class/expertise-current.png) | 悬停卡明示长柄武器专精、武器技巧、级别 10/10 | 同一目标、等级和技巧槽判定保持不变 |
| [单手斧悬停](../test/fixtures/class/expertise-axe.png) | 单手斧 1/10，单手斧与长柄行都有红底 | 仍认长柄为当前技巧。把测试用攻略改为单手斧时只标单手斧，显示 1/10 及当前技巧为长柄 |

[识别与测试](../src/overlay/src/expertise.rs)先查活动页签和“武器专精”“武器技巧”两处文字特征，先于在该页也会命中的装备探针。两帧确认后才可显示，冲突首帧撤销。已确认的其他职业优先。无职业读数时，仅在本页使用野蛮人信号，离页即失效。攻略行通过本变体的唯一原键、本职业目录名称和可见行标题共同定位。画面同时满足技巧槽和行图标底色、图形轮廓、可见名称且无歧义，才认定已选。已选线为绿色，其他攻略目标线为金色。遮挡后不能确认技巧槽时只显示目标并提示待确认。

三张图各自的七行等级均读作 1、4、10、1、10、10、10。进度条右边的数字与图标下的等级徽记必须相符。其他等级暂缺样本，保留未知。目录上限、满进度条、悬停红底均不能替代数字或选择证据。三图的当前技巧均为长柄，尚缺切到另一技巧、锁定、手柄和其他分辨率实图。没有执行分配或修改角色。

在上节生成带目录的会话后运行以下测试。四张相邻页反例为 `tree-side.png`、`tree-full.png`、`pad-paragon-34.png` 和 `assign.png`，不随本节分发。没有本机 WGC 目录时可省略 `--include-ignored`，仍可复核仓库的三张正例及遮挡、换目标与撤销。独立副本单线程 debug 的专精、场景、职业、反馈和会话 28 项通过。最后一条是另行执行的 Windows 离屏 Direct2D 验收。

```powershell
$env:D4_EXPERTISE_WGC = Join-Path $env:TEMP 'honghud-tree-12-20261212/wgc'
cargo test --locked --offline -j1 --manifest-path src/overlay/Cargo.toml -- expertise:: scene:: character_class:: desktop_session:: feedback:: --include-ignored --test-threads=1
cargo test --locked --offline -j1 --manifest-path src/overlay/Cargo.toml offscreen_expertise_feedback -- --ignored --test-threads=1 --nocapture
```

本分支复验使用换号修复后的实际职业跟踪器。桌面默认 21 项、导出回放 1 项通过。浮层 release 默认 184 项通过、34 项忽略，另跑专精、场景、职业、桌面会话、反馈与离屏绘制 34 项通过。三张专精图均显示“长柄武器专精 10/10 · 技巧槽已选”。

## 永恒角色精通复测

简中 2560 × 1440，在巅峰 266 的永恒野蛮人上从角色页进入“精通”。实机 25BM 第 5 套显示“长柄武器专精 10/10 · 技巧槽已选”，绿色短线在第五行标题下，桌面状态为 `expertise_target`、`Barbarian`，上一页装备详情已消失。仅查看，未更改技巧。

[永恒脱敏实图](../test/fixtures/class/expertise-eternal.png)七行等级依次为 0、7、4、10、10、10、10。原样本同一位置的单手剑为 10，双手斧为 1。计数器右对齐，个位相比两位起点右移 12 像素。数字与图标下方的徽记仍需独立相符。0 级行标题为暗灰，要求字形吻合且两处都读为 0，不能以部分进度条推定等级。遮徽记、用旧角色单手斧徽记替换后均不发布等级。本分支复跑四项专精和一项离屏绘制，5 项通过，含新旧角色各七行。新补的 0、7 级为实图回放，当前实机攻略只要求长柄。其余级别、不同技巧与锁定样本仍待补。

## 野蛮人技能要求与配装指定武器

[目录切片](../test/fixtures/class-arsenal.json)来自 01 的简中技能目录 74415，保留 14 个野蛮人技能的 6 种原文要求及允许选项。03 v1 会话沿用 `variants[].source.equipSkills` 内的 `arsenal` 和 `arsenalOptions`。[导入](../src/desktop/web/read_build.js)额外在 `classCatalog.skills[]` 保留引用技能自身的 `requirements` 与 `arsenalOptions`。未提供这两个字段的旧缓存可显示原来明确填写的攻略目标，技能目录要求保持未知。

[校验](../src/shared/build_data/class_mechanics.rs)从目录单独查询要求。有明确分配时，职业、原键、图标和攻略选项必须成立，新增目录的选项集须与原文要求及攻略选项集各自相符。只改变选项顺序不影响结果。目录有冲突、重复或残缺时，撤掉该变体武器分配提示，专精仍可独立读取。此核验不表示游戏内已分配或已经装备某类武器。

55 套共 330 个来源栏位，26 个选项值集中在 25BM 的 8 个栏位。第 1、2、5、6 套第 6 栏旋风斩指定双手钝击，第 4 套第 6 栏指定自动，第 5 套第 5 栏突刺打击指定双持。两招的目录原文均为“需要装备任意兵器类武器”。第 3 套第 6 栏双重横扫、第 4 套第 1 栏狂乱的原文均为“需要双持型武器”，唯一候选是双持，但作者未指定分配。两个栏位均不产生攻略分配目标。

2026-12-12 独立副本单线程 debug 验证。桌面 Rust 7 项、浮层 Rust 6 项、Node 44 项通过，含 55 份新会话和 3 个离线 Chromium 窗口尺寸。可在生成当前桌面导出后用下列命令重算。第二条使用 01 旧会话，第三条同时要求新目录原文与选项逐项相符。

```powershell
node test/overlay/check-class-mechanics.cjs
node test/overlay/check-class-mechanics.cjs "$env:D4_IMPORT_REPLAY"
node test/overlay/check-class-mechanics.cjs "$env:D4_IMPORT_REPLAY" "$env:D4_IMPORT_EXPORT"
cargo test --offline --locked -j1 --manifest-path src/desktop/Cargo.toml -- build_data::class_mechanics:: class_mechanics_conflict public_plans_round_trip_through_desktop_selection --include-ignored --test-threads=1
cargo test --offline --locked -j1 --manifest-path src/overlay/Cargo.toml --bin HongHUD-Overlay -- build_data::class_mechanics:: desktop_session::tests::class_mechanics_reach --include-ignored --test-threads=1
```
## 野蛮人技能分配页的兵器选择

简中键鼠 2560 × 1440 的四张原生 WGC 脱敏图，均只查看提示卡。[兵器选择识别](../src/overlay/src/arsenal.rs)同时要求技能格白框和图标、卡顶图标可见部分及技能名、“需要装备任意兵器类武器”、“兵器选择”、亮起的自动图标与“自动选择”、其余三个未亮图标、页脚“设置技能”和滚轮“循环武器”。候选坐标来自屏幕图标。技能的伤害、投入、等级和自动选用的装备图均不用于判断当前分配。已覆盖的当前值只有自动。旧缓存缺独立目录要求、职业未知、来源冲突、无明确分配或证据不足时撤销提示。

| 脱敏画面 | 25BM 第 5 套攻略目标中心 | 第 4 套同帧对照 |
| --- | --- | --- |
| [赛季旋风斩](../test/fixtures/class/seasonal-assign-whirl-rim.png) 15/15，当前自动 | 双手钝击 (1190, 901)，不同 | 自动 (1069, 901)，相符 |
| [赛季突刺打击](../test/fixtures/class/seasonal-assign-lunge-rim.png) 1/15，当前自动 | 双持 (1046, 961)，不同 | 无明确分配，撤销 |
| [永恒旋风斩](../test/fixtures/class/eternal-assign-whirl-rim.png) 19/15，物品贡献 4，当前自动 | 双手钝击 (1190, 936)，不同 | 自动 (1069, 936)，相符 |
| [永恒突刺打击](../test/fixtures/class/eternal-assign-lunge-rim.png) 有白框，尚未学习，缺少选择栏 | 撤销 | 撤销 |

独立副本单线程 debug 共 6 项通过。55 份真实会话逐一在赛季两图回放，旋风斩仅命中 25BM 第 1、2、4、5、6 套，突刺打击仅命中第 5 套。第 3 套两图无提示。另查 10 张相邻画面，包括无提示卡、只有卡且白框被挡、腾空斩同样有自动选择。逐项遮挡 12 处证据及点亮第二图标后均撤销。每图重复 2000 次，仅测内存画面，判页和完整读取平均分别为无卡 49/73 ns，赛季旋风 39.865/63.026 µs、突刺 43.191/64.612 µs，永恒旋风 53.464/74.428 µs。完整读取本身包含判页。未计入采集、切场景和绘制。

```powershell
$env:D4_ARSENAL_WGC = Join-Path $env:TEMP 'honghud-tree-12-20261212/wgc'
# D4_IMPORT_EXPORT 使用含职业技能要求的 55 份当前桌面导出
cargo test --offline --locked -j1 --manifest-path src/overlay/Cargo.toml --bin HongHUD-Overlay -- arsenal:: --include-ignored --test-threads=1 --nocapture
```

没有本机扩展样本时去掉 `--include-ignored`，仍可运行 5 项仓库实图及遮挡测试。

### 兵器选择前台复测

16:33，永恒角色临时 release，25BM 第 5 套悬停旋风斩，状态 `arsenal_target`，金色短线位于第 3 个图标双手钝击下方，摘要分列当前自动与攻略双手钝击。原位换第 4 套，线移动到第 1 个自动图标，变为绿色，摘要两侧均为自动。第 3 套无明确分配，标记撤掉。16:33:21 出现[职业颜色漂移](highlight-input-realms.md#资源球动画与职业误判)，16:33:28 状态恢复为野蛮人 `waiting_assignment`。本轮未操作循环选择，不据此认定其他当前选项可读。

合并后运行 `arsenal:: assignment_replay:: skill_progress::assignment:: feedback:: scene:: desktop_session::tests::protocol_serializes_the_shared_state_ids`，浮层 33 项通过，独立副本桌面注册 1 项通过。13 次离屏切换逐像素检查 28×3 短线、左右及上下留白、原底栏标记清除、错职业、未学习和无目标。

### 术士灵魂碎片

2026-12-12，永恒术士，简中 2560×1440，居中键鼠。主碎片从左到右是军团、先锋、战术大师和仪祭者。四张悬停标题逐一核对，图形、颜色及位置共同识别。白圈是鼠标焦点，当前主碎片由唯一一条通往下方插槽的完整红色连线确认。只能看到连线终点时不能推算残片名称。攻略残片依照来源同组原始键显示，选组不一致时提示换组后再核对残片。

17 时 06 分，前台 release 从技能树切入。25xA 第 5 套在红色仪祭者上方显示金线，摘要为仪祭者碎片和深渊残片，当前为先锋。悬停粉色军团，当前值不变。切第 1 套，金线移动到紫色战术大师，攻略残片改为亵渎。悬停炼狱残片挡住目标，金线和摘要同时消失，状态为 `waiting_soul_shards`。移回军团恢复 `soul_shard_target`。切 25BM 第 3 套得到 `class_mismatch`，切回 25xA 第 5 套恢复，再回树页为 `locked`。全程未变更游戏选择。当前选项只实测先锋，换组后下排各残片、锁定与已选目标仍待实机。未把上排已选当作整套已满足。

旧版在[首页](../test/fixtures/class/warlock-shards.png)和[军团悬停](../test/fixtures/class/warlock-pink.png)命中背包判据，因页签和下方红色背景恰好同时出现。现在先看职业页签和内标题，只有页签时不启动装备识别。两处背包判据仍保留在脱敏样本中。原图和仓内图各 6 张，分别回放第 1、5 套，各 10 次命中、2 次遮挡撤销。另验错职业、断线条、标题缺失、错组、重复选项和同组模拟选择。

`cargo test --offline --locked -j1 --manifest-path src/overlay/Cargo.toml --bin HongHUD-Overlay -- expertise:: scene:: feedback:: protocol_serializes_the_shared --include-ignored --test-threads=1` 共 25 项通过。需用含当前职业目录的桌面导出设置 `D4_IMPORT_EXPORT`，原图目录设为 `D4_SHARD_FRAMES` 和 `D4_EXPERTISE_WGC`。去掉 `--include-ignored` 可仅跑仓内样本。桌面默认 37 项通过、6 项忽略。
