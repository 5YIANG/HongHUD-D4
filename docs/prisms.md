# 调谐棱柱图标与词缀池核验

适用国服 3.3.1.74542。悬浮层显示与词缀类别或标签匹配的塑形棱柱，不承诺某件装备可以洗出该词缀。部位、职业、品质、既有词缀、配方限制与服务器状态仍可能影响结果。熵能和库勒不在这六类塑形材料内。

## 客户端依据

按 [74542 解析定义](https://github.com/DiabloTools/d4data/blob/889e094f956f30355951c9250c7e079a336f62f2/definitions.json) 和本机 CoreTOC 核对。读取 Recipe（49）中 `X2_Recipe_HoradricCube_AddAffix_*` 的 `arIngredients[].snoItem`，关联 Item（73）的简中名称和图标。记录体不含 16 字节文件头，图标字段在偏移 424（`unk_75d565b`）。从 `2DInventory_Tuning_Stone`（Texture 2576685）按帧切出原始 120×180 RGBA，保存为无损 WebP。运行时按物品 SNO 加载。

| 棱柱 | Item | 帧 | Recipe | 目标选择字段 |
|---|---:|---:|---:|---|
| 侵略 | 2533710 | 3799883745 | 2437286 | eAffixCategory 0 |
| 保护 | 2533715 | 3799883746 | 2437282 | eAffixCategory 1 |
| 资源 | 2533718 | 3799883747 | 2437288 | eAffixCategory 3 |
| 实用 | 2533720 | 3799883748 | 2437292 | gbidAffixSkillTag 2753874022 |
| 多彩 | 2533724 | 3799883749 | 2537726 | gbidAffixTag 1644909378 |
| 娴熟 | 2533727 | 3799883750 | 2537733 | gbidAffixSkillTag 767722777 |

同类替换配方与添加配方的 `tTargetItemAffixSelector` 必须一致。类别、技能标签、词缀标签分别对照 Affix（104）的 `eCategory`、`arAffixSkillTags` 和 `arAffixTags`。保留配方的 `dwExcludedAffixTypes`，未将其解释为某件装备的可用性判定。

简中显示模板取自主线导入目录的暗黑核数据。以其中 new 且未淬炼的装备词缀为范围，仅取本版本核实的 dwFlags 1027、1035、1091。按 SNO、原始键、类别、属性 ID 和参数核对客户端记录。多个 SNO 归一成同一 OCR 文本时必须得到相同的棱柱集合。未识别的文本不显示图标。版本变更须重新核对字段布局和范围。

## 攻略目标与游戏装备

桌面端词条对照、装备详情和浮窗攻略目标卡共用同一份客户端图标与词缀目录。按攻略原始词缀名称匹配，回火后缀和界面语言不改变图标。未知词缀保留原文。

装备词缀行按识别出的名称直接查表，包括回火行和比较值换行的词缀。图标不依赖数值、范围、单位或攻略是否命中。基础属性、威能说明和装备损失列表不作为词缀行。

棱柱与攻略命中行共同决定局部绘制高度。每行按行高绘制全部匹配的棱柱，靠右排列，允许覆盖较长的数值范围末尾。位图和裁剪后的宽高比首次加载后复用。

## 复验

在仓库根目录使用带 Pillow 和 WebP 支持的 Python 3.11+。默认只读，显式加 `--write` 才会更新产物。早于 #31 的工作区需加 `--catalog <主线工作区>/data/import-catalog.json.gz`。

```powershell
python -B -X utf8 scripts/assets/build-prisms.py --client "E:\Games\Diablo IV"
node --test test/overlay/prisms.test.cjs
cargo test --locked --manifest-path src/overlay/Cargo.toml prism
```

将发布版 ONNX Runtime DLL 放在测试可执行文件旁，再运行 `cargo test --locked --manifest-path src/overlay/Cargo.toml prism_real_pair -- --ignored` 回放真实胸甲双卡。1080p、1440p、1600p、2160p 的绘制边界和卡片位移使用构造的 OCR 行验证。

[原始样本](../test/fixtures/prisms-pr30.json) 保留 PR #30 提交 a809497 的 287 条输入，仅作对照。生成器先从配方和词缀独立计算，再逐项比对。74542 共 331 个词缀 SNO、287 个标签，其中 13 个跨池。离线测试校验样本、引用及完整覆盖，客户端复验另逐像素核对图标。
