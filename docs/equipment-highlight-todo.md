# 装备卡逐项验收

2026-12-12，08 部分通过。按[来源与目标编号](highlight-coverage.md)核对 [25BM 第 5 套「开荒《旋风斩》」](https://www.d2core.com/d4/planner?bd=25BM&var=5) 的先祖传奇头盔。导出 `25BM-5.json` 的 `build.source.revision` 为 `1797043679434`，从 `build.variants[4].source.gear["0"]` 反查。以下五项各计一次。标题、强度、品质、基础护甲及第 6–8 项分开计数，**词条名命中不表示数值或强化达标**。

## 头盔逐行核对

简中键鼠 2560×1440。[双卡实图](../test/fixtures/equipment/helm-combo.png)左侧已装「主宰的奇观兜帽」，右侧焦点「无惧威压符文小帽」。[单卡实图](../test/fixtures/equipment/helm-equipped.png)重复展示左侧同一件。表中为实图回放，含 09 独立核对的插槽。尚无整件与攻略完全相符的实卡。

| 项目与原键 | 攻略 | 已装 789，单卡与双卡左侧 | 焦点 850，双卡右侧 |
| --- | --- | --- | --- |
| G1 标题 `key` | `Affix_legendary_generic_117` 主宰的威能 | 1 行，传奇头盔，前缀与完整刻印相符 | 0 行 |
| G2 `itemPower`、`quality` | 强度 900，品质 25 | 789 不亮，品质未见 | 850 不亮，品质未见 |
| G3 · 1 `S04_CoreStat_Strength` | 力量 121 | +62 | +87 |
| G3 · 2 `S04_Armor` | 普通护甲 1,225 | 未读到，基础 1,184 不占行 | 未读到，基础 1,275 不占行 |
| G3 · 3 `S04_Life` | 生命上限 1,450 | 未读到 | 威能中的生命上限不计 |
| G3 · 4 `S04_Resistance_All` | 全元素抗性 400，`critLevel=1` | 未读到 | +270，未证实强化 |
| G3 · 5 `Tempered_Generic_Armor_Tier3` | 回火护甲 2,000 | 无对应行 | 无对应行 |
| G5 · 6 `horadric.key` | 赛斯切隆怒火，怒气上限 +11% 与套装条件待核 | 0 行，激活未知 | 0 行，屏障生成 +11% 不计 |
| G4 · 7 `gearEffects.aspect[key]` | 总护甲值增加 100–150%，闪避冷却时间增加 100% | 3 行，实读 100%、区间及 100% 代价 | 0 行 |
| R1 · 8 `sockets[0]`、`[1]` | 策尔、加尔 | 组合标题 1、条件 2、效果 2、溢出 1 | 0 行，损失区“插槽 (2)”不计 |

- [词条与基础值](highlight-equipment.md#基础属性固有行强化与回火)分别为 **已装 1/5、焦点 2/5**。已装的[标题、力量与刻印](../src/overlay/src/equipment_replay/browse.rs)在双卡的行中心 y=149、326、468、500、530，单卡为 203、380、523、554、584。两次各 5 行，另有 6 行符文。初版把下方六行都画成威能，两处合计多画 12 行。[原始失败记录](../test/baselines/equipment-08-browse-initial.jsonl)保留供回归，修后威能止于供品标题前。
- [套装与条件](highlight-equipment.md#威能与套装逐行核对)由 `Talisman_SealAffix_Set_Barbarian_01_MaxFury` 查 `gearEffects.horadric`。目录的 `condition.setKey=Talisman_Barb_01`、`value=2` 只给出门槛。+11% 怒气上限仅通过[合成文字](../src/shared/build_data/gear_effects.rs)验证，不能把 `rolls[0]=1` 当百分数。[同套双手锤](../test/fixtures/equipment/set-damage.png)实读套装名与 +18%[x] 伤害两行，不能代证头盔效果、实际件数、至少一件对应神符或已激活。
- [符文逐行读数](highlight-runes.md)来自 `Rune_Condition_CastRepeatSkill` 与 `Rune_Effect_CritBuff`。卡面显示施放 5 个技能、疲惫 3 秒、标注 1 次，暴击几率提高 **24%**、持续 5 秒、最多提高 10%，溢出获得多层效果。目录基础值 **2%**、冷却 **1 秒** 单列。战斗触发次数与层数未知。[同图换方案](highlight-socket-cards.md)后，25BM 第 3 套仅条件 2 行，25Cq 第 5 套仅效果和溢出共 3 行，第 4 套零行。

## 08 其余验收与缺口

| 项目 | 已有证据 | 仍待核实 |
| --- | --- | --- |
| 强度、固有、强化 | [强度回放](highlight-equipment.md#物品强度)两轮各 10 侧，4 等值、6 不亮。[永恒三件](highlight-equipment.md#永恒装备的强效回火与品质)实机均为 900。实图回放区分品质、强效星、橙字、已嬗变和防御回火 | 橙字不能证明强化等级。25BM 第 1–3 套槽 12「祖父」的固有“不可摧毁”只有目录与合成行，缺实图 |
| 回火、制作候选 | [永恒裤子 F8](highlight-equipment.md#f8-区分同名普通词条和回火)实机 4/5，基础 2,505，+2,524 仅命中回火，普通护甲未读到。[铁匠 4 图](highlight-equipment.md#回火配方的制作候选)回放支持防御生命与护甲，滚动跟行，回退和精造无标记 | 其他配方、强化及附魔预览缺证。候选不能证明能制作、已制作或成品数值 |
| 手套、胸甲、快切 | [实机手套](highlight-equipment.md#连续浏览和威能越界)提交后上边移动 11 像素恢复，无复扫。两件胸甲往返分别为 2+2、0+2。[快切回放](highlight-equipment-performance.md#合入与快切复测)两轮各 26/26，均丢弃 2 份旧回包，850 双卡切 789 单卡首帧无残留 | [青色手套](highlight-socket-cards.md#赛季手套悬停时的闪烁)修后实机 10.9 秒仅一次提交。手套大幅在途跳动仅做构造回放。实机 39 ms 掠过无提交，不能计成功读卡 |
| 连看、回看、排序 | [赛季实机](highlight-equipment.md#整排浏览与真实排序)一排、回看两件及手套头盔共 28 侧 51 行，含 5 个明确零行侧。移位与排序再悬停 8 侧 21 行。主路径 36 侧 72 行，漏亮、错行、超时均 0，旧格撤销 | 7 次前台重入单列。该轮早于 09 插槽集成。[手柄仓库](highlight-equipment.md#手柄仓库双剑)仅实图回放，未验两领域实体手柄导航 |
| F8 收益与损失 | [实机](highlight-equipment.md#整排浏览与真实排序)武器伤害 +85、力量 −2。[胸甲回放](highlight-equipment.md#游戏明示的单侧增减)传奇怒气回复持平、生命 +1,197、全抗 −277，稀有怒气回复 −3、全抗 −277 | [独立铁匠图](highlight-equipment.md#小号红字与双侧确认)全抗 −216 可读，生命 −388 仍漏。留出图只作验收，需另找独立红字样本 |

**下一轮优先在当前版本复测整排和快切**。沿用 [02 计时口径](highlight-baseline.md)，开 `D4_AFFIX_TRACE` 连看整排、快切手套与胸甲，先核错卡、漏行、重试和撤销，再按侧分计首可读至提交和总时延。原排序轮冷首侧 372.868 ms，热 30 个应亮侧 P50 / P95 为 434.465 / 531.334 ms，30/30 超过 300 ms。[提前派发](highlight-equipment.md#08-焦点卡首个可读帧到派发)仅在 24 组合成淡入中 13 组提前一帧，实机收益待测。另优先留取同款主宰头盔和套装面板，分别核实怒气上限、件数不足与足够、对应神符及明确激活状态。没有证据时保持未知。

## 从记录复算

仓库根目录执行。首行包含对旧版多标 12 行的断言。以下只核历史事件，不会启动游戏。

```powershell
node --test test/overlay/check-equipment-browse.test.cjs
node test/overlay/check-equipment-sort.cjs
node test/overlay/check-equipment-opening.cjs
node test/overlay/check-equipment-smith.cjs
node test/overlay/check-equipment-stash.cjs test/baselines/equipment-08-guard.jsonl
```

按 [03 导出](highlight-import.md)将 `D4_IMPORT_EXPORT` 指向含 `gearEffects`、`gearMods` 和 `gearSockets` 的 55 份桌面会话，按 [02 环境](highlight-baseline.md)准备测试程序旁的 `onnxruntime.dll`。在同一目录复跑来源和装备专项。

```powershell
node test/overlay/check-gear-traits.cjs $env:D4_IMPORT_EXPORT
node test/overlay/check-gear-sockets.cjs $env:D4_IMPORT_EXPORT
$env:D4_EQUIPMENT_WGC = (Resolve-Path test/fixtures/equipment).Path
cargo test --release --offline --locked -j1 --manifest-path src/overlay/Cargo.toml --bin HongHUD-Overlay -- item_power_on_real glove_rail_replay equipment_replay::browse:: gear_effects:: affix::comparison::tests:: affix::traits:: affix::sockets:: gear_runes:: affix::fade_replay:: temper:: red_loss_rows_across_scales --include-ignored --test-threads=1 --nocapture
```
