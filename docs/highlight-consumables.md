# 11 消耗品来源和识别边界

2026-12-12。39 份公开配装、191 个变体没有提供一条可核对的非空 `elixirs`。目前只验证来源及拒绝误认。游戏中的持有、使用、持续时间和到期提醒仍未验收。

## 抽样与字段

对第 01 项原有 10 份 55 套，逐份比对原始变体和本次桌面会话。再从[暗黑核公开配装列表](https://www.d2core.com/d4/builds)匿名读取补充样本。S16 取当时首页 20 份中与 01 未重复的 13 份，S13、S14 各取筛选后前 3 份，S1、S4、S8、S12、S15 各取前 2 份。只取当时公开且未删除的记录，不含作者正文。此次抽样不能证明站内所有配装都没有消耗品。

| 来源 | 配装数 | 变体数 | 实际字段 |
| --- | ---: | ---: | --- |
| S16，01 原样本，含 [25BM 第 5 套](https://www.d2core.com/d4/planner?bd=25BM&var=5) | 10 | 55 | 空数组 |
| S16，新增，含 [26dw](https://www.d2core.com/d4/planner?bd=26dw) | 13 | 53 | 空数组 |
| S15，含 [23tb](https://www.d2core.com/d4/planner?bd=23tb) | 2 | 20 | 空数组 |
| S14，含 [1YXR](https://www.d2core.com/d4/planner?bd=1YXR) | 3 | 27 | 空数组 |
| S13，含 [1T0o](https://www.d2core.com/d4/planner?bd=1T0o) | 3 | 14 | 空数组 |
| S12，含 [1QL9](https://www.d2core.com/d4/planner?bd=1QL9) | 2 | 16 | 缺字段 |
| S8、S4、S1 | 6 | 6 | 缺字段 |

[复核数据](../test/baselines/consumables-11.json)记录公开编号、季号、修订、方案数和逐份一致的字段状态。新增记录没有公开更新时间时修订留空。旧目录仅保留键、图标号、名称的 SHA-256 前 16 位和说明中是否明确写明效力已失。

## 反例

- [74415 制作目录](https://cloudstorage.d2core.com/data/d4/74415/crafting_zhCN.json?env=prod&v=2026120301) 中的 8 个 `Consumable` 是赫拉迪姆魔盒调谐棱柱。有些草药说明提及药剂或熏香。两类都不能代替方案里的具体选择。
- [1QL9](https://www.d2core.com/d4/planner?bd=1QL9) 加载了 [73552 药剂目录](https://cloudstorage.d2core.com/data/d4/73552/elixir_zhCN.json?env=prod&v=2026110301)，其 10 套均缺少选择字段。该旧目录有 95 个不同键和 26 个图标。14 个图标重复使用，9 组同图同名，86 个条目的说明明确写明效力已失。其他条目的当前可用性未知。
- 图标 `70441696` 同时对应 `Item_Elixir_MaxLife` 与 `Item_Elixir_MaxLife_1`，两者都显示“坚韧药剂”。当前目录、物品图、完整名称、玩家持有、增益生效和剩余时间必须逐项取证。旧目录不作为本季推荐。

## 运行与复查

[运行时](../src/shared/build_data/consumables.rs)区分字段缺失或 null、空数组、未验证的非空数组和类型异常。对后两类保留原始输入，桌面标为部分导入，上一份完整缓存仍可用。未经证实不生成图标、数量、增益、持续时间或提醒。测试中的非空数组与异常对象为合成反例，不代表网站的真实结构。

```powershell
node test/overlay/check-consumables.cjs
node --test test/desktop/consumables.test.cjs
cargo test --offline --locked -j1 --manifest-path src/desktop/Cargo.toml consumables -- --test-threads=1
```

设置 `D4_IMPORT_REPLAY` 指向 01 样本目录，`D4_IMPORT_EXPORT` 指向桌面选择输出目录后，重新核对原 55 套。

```powershell
cargo test --offline --locked -j1 --manifest-path src/desktop/Cargo.toml public_plans_round_trip_through_desktop_selection -- --ignored --test-threads=1
node test/overlay/check-consumables.cjs $env:D4_IMPORT_REPLAY $env:D4_IMPORT_EXPORT
```

[复查脚本](../test/overlay/check-consumables.cjs)默认离线。另备 `playwright-core` 与 Chromium 后，`node test/overlay/check-consumables.cjs --public 1QL9` 可匿名核对该公开页及其旧目录，改用 `26dw` 可核对 S16 空数组。省略编号会逐一重读 29 个新增链接。修订、状态、目录或键发生变化时复核失败，应另立新样本。

独立调试版桌面测试 29 项通过，6 项忽略。公开导入与 55 次选择另跑通过，Node 合成反例通过。新增 29 份通过公开网页采集，脚本另回读 1QL9 和 26dw。仍需取得真实非空配装，并与相同物品在背包、物品提示和生效状态中的画面对照。

与佣兵导入合并后复跑，桌面 34 通过、6 忽略，含真实快照的 Node 测试 49/49 通过，55 套导出逐份核对通过。
