# 游戏数据建模

装备、技能、巅峰、雕文、佣兵、符文等游戏对象优先采用对应客户端版本的记录结构。先确认记录所属的 SNO 组，再按组内标识关联。界面名称可能重复或因语言而变，不能单独作为身份依据。

## 从客户端定义到攻略

1. 查明客户端版本和原始记录。记录每个字段的类型、单位、缺失值、数组顺序和引用对象。保留游戏命名，例如 Rust 用 `sno_item_type` 对应 `snoItemType`。
2. 区分静态定义和实例。物品定义中的 `nFixedIPowerLevel` 表示固定强度，攻略实例的 `itemPower` 可能不同。禁止用前者替代缺失的实例数值。
3. 每个平台单独解释来源字段。保留原始数据用于回放，把能验证的引用转换成游戏标识。遇到未知类型、同名歧义或版本冲突时，保留可验证部分。
4. 方案序号、用户选择、OCR 目标下标、显示文本及缓存修订号属于应用状态。仅在有依据时才给字段使用游戏定义的名字。新增平台时用同一套游戏定义核对转换结果。

## 装备对照

`data/game-items.json` 是客户端 3.3.1.74542 的引用子集。字段名对照 [DiabloTools/d4data 的 3.3.0.74415 社区解析定义](https://github.com/DiabloTools/d4data/blob/a611a3a48853828953fdacddde6e909cc7cf521c/definitions.json)。这两个版本不同，编号和允许槽位以本机 74542 数据为准。

| 游戏记录 | 本次保留的内容 | 读取规则 |
| --- | --- | --- |
| ItemType，组 98 | 31 种物品类型的 SNO 和 `arBodySlots` | 数组列出允许的位置。戒指的值为 `[20, 19]`，无法据此判断具体佩戴在哪一格 |
| Item，组 73 | 381 个物品的 SNO 和 `snoItemType` | 以已核对的物品定义细分类型。例如 `1HFocus_Unique_Sorc_100` 指向 `FocusBookOffHand` |
| Affix，组 104 | 1,414 个名称与 SNO 的对应关系 | 暗黑核威能键去掉来源前缀 `Affix_` 后核对。普通词缀保留重复项和未知位置 |

顶层分组和 `sno` 是本地索引格式。Rust 的 `Item` 汇集攻略实例中已知的引用。主威能、嬗变威能及普通词缀分别保留，`sno_transfigured_affix` 是应用为区分来源用途设置的字段。平台给通用装备的数字键可能只是位置，不能填入 `snoItem`。平台位置、原始词缀值及配方仍可从原始方案读取。

InfinityBuilds 的「破碎的誓言」保留 `2HPolearm_Unique_Generic_001`（2059813）。在 74542 中它和 `S14_2HPolearm_Unique_Generic_001`（2646275）都引用 Polearm（446813）与 twoHandPolearm_uniq16（2037232）。两者共用物品图标，分别保留各自的物品标识和词缀。

## 更新和验证

- 从目标客户端的 CoreTOC 按组和原始名称核对 ID。以已有面板物品目录、导入目录和真实攻略覆盖的物品与词缀为范围，读取 Item 到 ItemType 的引用和 ItemType 的允许槽位。升级版本先复核字段布局，再更新版本号和引用表。
- 区分平台别名和真实子类型。暗黑核的 `DruidOffhand` 对应 `OffHandTotem`。`Crossbow` 和 `Crossbow2H` 在游戏中是不同记录，即使界面都显示为“弩”，也要保留不同的 SNO。
- 先运行 `cargo test --locked --manifest-path src/overlay/Cargo.toml build_data::equipment`。有离线攻略时，设置 `D4_IMPORT_REPLAY` 和独立的 `D4_IMPORT_EXPORT`，运行桌面端的 `public_plans_round_trip_through_desktop_selection`，再运行悬浮层的 `exported_effects_follow_every_original_slot` 和 `recipes_are_candidates_only_for_the_current_class_and_item`。这些回放用例需传入 `-- --ignored`。

## 技能树分类图标

8 个职业的 6 个分类槽位共用 23 个帧。客户端 3.3.1.74542 的 Texture（组 44）记录 `2DUI_SkillCategoryIcon`（SNO 1305010）包含这些帧。`src/shared/catalog.json` 的 `icons` 按职业保存帧 ID 和已有槽位顺序。帧 ID 不是纹理 SNO。按原始尺寸和 RGBA 保存无损 WebP，保留非正方形帧。旧版无分类 ID 的野蛮人方案仍使用 6 个 `hub_*.webp` 别名。

- 普通构建从 `data/assets/` 读取，缺失或文件头损坏时在编译前报错。开发启动器针对旧工作区缺失的数字帧可使用启动器所在仓库的同 ID 文件。无需安装游戏或下载图标。
- 复核时安装 Python 3.10+ 和 Pillow，运行 `python scripts/assets/build-skill-icons.py --client "<游戏目录>"`。默认对照客户端逐像素检查。仅在确认版本和帧映射后加 `--write` 更新，再运行 `node --test test/integration/skill-icons.test.cjs` 和悬浮层 `matcher::tests`。
- 攻略平台负责提供配装选择、组合和变体。新增静态游戏数据优先从对应版本客户端生成，平台别名只在导入层解释。目前暗黑核导入仍会读取平台的技能树、巅峰、词缀等目录，部分本地导入表也使用平台快照。迁移这些目录时需要逐项核对客户端引用与平台键，不能把平台编号直接当成 SNO。
