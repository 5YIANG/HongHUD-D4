# 高亮第一阶段试用验收

> **第一阶段历史记录。** 以下构建、提交和缺口按当时版本保留。第二阶段已复核[窗口识别和切窗](highlight-input-realms.md#右侧职业徽记与窗口切换)，[铁匠生命减少 388](highlight-equipment.md#铁匠小字的第二行损失)已通过原图回放，同款实机仍待验。当前进度见[总清单](highlight-roadmap.md)。

2026-12-12 · Windows x64 · 代码 `7de1d4c` · 简中 2560×1440 键鼠 · 正式路径采用 CPU OCR

本轮交给玩家试用。[总清单](highlight-roadmap.md)已验收 01–05、07。06、08–12 保留分项证据和空框，13–16 未开展。阶段收尾不代表整包发布验收。未发布到远程。

## 最大化窗口识别复测

2026-12-12，简中键鼠，25BM 第 5 套。旧包把带标题栏的 2562×1390 整窗交给识别，背包双卡和技能树能停在空闲，巅峰盘会等待确认职业。实测游戏客户区从屏幕 (0, 38) 开始，大小 2560×1351。WGC 在原有逐行复制中跳过左侧 1 像素和顶部 38 像素，偏移来自系统窗口边界。鼠标、浮层和 GDI 使用同一客户区。无边框画面尺寸与客户区一致时直接读取。

- 新包在背包启动后识别为野蛮人，同一件传奇裤子从空闲恢复到 `affixes`。本次实机日志也记录到 `paragon_locked` 和技能树 `locked`。未逐节点验收。
- [窗口样本](../overlay_native/tests/fixtures/class/window-gear.png)仅留测试区域。用打包的 CPU ORT 运行 `item_changes_from_game_tooltips`，两张裤子卡各扫描一次，怒气回复 3 → 4、力量增加 83。生命上限不在这套裤子的目标里。原 1440p 两组胸甲回放也通过。
- `maximized_client_identifies_panels_on_cold_start` 分别从三页启动，另测技能栏独立投票。`wgc_client_coordinates_exclude_chrome_and_reject_stale_frames` 验证窗口、无边框和尺寸不一致的帧。1351 高度的职业页签仅实测野蛮人。无边框和铁匠本次用回放，未切换游戏设置。[铁匠小号红字](highlight-equipment.md#小号红字与双侧确认)仍漏生命上限减少 388。

## 左上角常驻状态

助手开启、游戏在前台且采集正常时，状态栏固定在游戏客户区左上角。通常距左 14、距上 12 个物理像素。标题栏高度由系统提供。高双卡靠近顶部时原位压缩，最窄时简写为“读取”或“对照”。空闲和切页时仅保留状态，不沿用上一页的目标标记。按 F9 隐藏、切出游戏、选角或识别到断线时收起。

2026-12-12 在带标题栏的最大化窗口实测背包未悬停装备与收起背包回城，状态栏均在标题栏下方同一位置显示配装和已识别的野蛮人。常规测试 281 通过，86 按条件忽略。反馈和 DirectWrite 排版专项 8 项通过，含空闲、无目标、双卡窄边和隐藏。

## 换角后重新确认职业

2026-12-12，野蛮人切术士。旧版从装备槽确认野蛮人后停止采样技能栏，错过选角画面就可能一直沿用旧职业。修前用野蛮人装备页接术士技能树，2110 ms 断言仍为野蛮人。修后保持 100 ms 采样间隔，当前帧没有明确槽位布局时重新看技能图标或职业徽记。1 秒内两次一致的新证据能替换旧槽位结论。单次闪动、资源球颜色和画面遮挡不能推翻槽位确认。

回归用例 `missed_lobby_rechecks_skills_and_emblem_after_equipment` 复用同一个识别器，不发送选角、切窗或重置信号。覆盖野蛮人装备页转术士和圣骑士，以及 2560×1351 野蛮人和[术士技能栏](../overlay_native/tests/fixtures/class/window-warlock.png)往返。窗口样本仅保留职业徽记、关闭按钮和技能栏区域。常规测试 282 通过，86 按条件忽略。新版实机启动后在当前术士角色读到 Warlock，状态为 class_mismatch。未实机重复登出换角。角色识别不改用户选定的攻略。术士配野蛮人 25BM 时暂停高亮，换成术士攻略后才应显示术士目标。

## 切窗保留已确认职业

2026-12-12，旧版巅峰盘已定位后切出游戏，日志出现 waiting_game，切回变成 waiting_paragon_class。切换前后台、改变窗口尺寸或重建采集时，保留本次运行已确认的职业，清除未确认的单次采样。助手在后台继续报告已确认职业，隐藏浮层。回到前台重新定位当前页，不复用旧画面上的标记。识别到选角或断线时仍清理角色状态。重新启动助手不会从磁盘恢复旧职业。

常规测试 283 项通过，86 按条件忽略。随后新增巅峰盘遮挡回放，连同职业与桌面会话专项 20 项通过，2 项按条件忽略。用窗口巅峰盘实机留样遮去技能栏与职业徽记，模拟 60 秒后返回，原识别器仍为野蛮人，冷启动对照组为未知。新版在游戏中已确认野蛮人，战斗中未主动切出游戏。

## 建议先试的三组操作

在本机项目根目录双击 `Start-HongHUD-D4.bat` 或直接打开这次生成的 `HongHUD-D4.exe`。换用 ZIP 时先完整解压。关闭助手桌面窗口会退出它启动的浮层。

| 角色和攻略 | 操作 | 预期与限制 |
| --- | --- | --- |
| 永恒圣骑士 [26c7 第 1 套](https://www.d2core.com/d4/planner?bd=26c7&var=1) | 保持六格全空，在背包页启动。临时切换野蛮人攻略再切回 | 能确认职业。错职业撤下标记并提示不符，切回后可悬停读卡。誓约页逐格标记尚未合入。技能树金字 8/15 和空栏的绑定状态仍可能待确认。 |
| 野蛮人 [25BM 第 5 套](https://www.d2core.com/d4/planner?bd=25BM&var=5) | 在背包或铁匠处连续悬停几件，停在双卡上按 F8，戒指按 Alt，最后移到空格。再看战争计划、技能树和技能分配页 | 核对目标与当前、两件装备同名行和数值差异。空格撤销，换套后不应沿用上一套。只观察，无需洗点、换装、分解或改绑。 |
| 永恒术士 [25xA 第 5 套](https://www.d2core.com/d4/planner?bd=25xA&var=5) | 看技能栏、灵魂碎片与已装卡，再切第 1 套 | 攻略主碎片从仪祭者改为战术大师，原有选择保持不变。已装卡 F8 分开显示攻略需求和可见空孔。召唤阿博迪安仍待核，不能当作命令阿博迪安。 |

F9 隐藏或恢复标记。没有高亮不能推断物品可分解。出现串亮、漏亮或等待过久时，反馈角色所属领域、输入方式、攻略号和第几套、页面、上一动作和实际表现即可。桌面设置可选开诊断日志，默认关闭。

## 验收范围

- [来源与导入](highlight-coverage.md)覆盖 10 份公开配装、55 套、8 职业，142 个字段、82 个场景机会、22 类目标。已复核编号、去重和分类。覆盖表描述来源盘点，不能将目录数折算成实机通过率。
- [职业识别](highlight-input-realms.md)可由一个清晰且归属唯一的技能确认，仍需两次观察，间隔至少 100 ms。模板 194 个，目录有 4 个术士命令未覆盖。实机野蛮人、术士，单格隔离另有巫师回放。圣骑士实测为空栏，通过页签或资源球确认。未向游戏发送手柄输入，现有手柄证据仅为回放。赛季和非赛季不能互相替代验收。
- [战争计划](highlight-warplan.md)已验九个分支。职业页仅部分覆盖[野蛮人与术士](highlight-class-mechanics.md)。[佣兵](highlight-mercenary.md)核过部分人选、技能与援兵时机。[技能](highlight-skill-progress.md)与[巅峰](highlight-paragon-preview.md)按可见证据展示，未证明全部职业和缩放。
- [装备](highlight-equipment.md)与[镶嵌](highlight-socket-cards.md)可试用。仍有小号损失数值、部分条件及制作、混合孔等缺口。最近一次[双卡实机 F 轮](highlight-equipment-performance.md#双卡的绘制区域与实机复测)热 6 侧悬停到提交 P50/P95 为 400.952/474.250 ms，整轮 8/8 侧超过 300 ms。该轮为先前同机实验，未复测此包帧率。正式路径未切换到[实验 GPU](highlight-gpu.md)。
- [消耗品](highlight-consumables.md)尚无公开正例，不做在用判断。实体手柄、更多职业专页、装备识别速度与遗漏、同窗口积压帧龄、GPU 满载对照留到下一阶段。优先复现本次玩家试用反馈，再依总清单推进 13–16。

## 收尾复核

| 项目 | 结果 |
| --- | --- |
| 悬浮层 release | 常规 278 通过，86 默认跳过。另跑职业、场景、提交保护 30 项，另跑会话、战争计划、装备及插槽 9 项，均通过。专项含常规重跑，不相加。 |
| 桌面端与脚本 | Rust 常规 37 通过，6 默认跳过。另跑 55 套导出、装备效果、符文、插槽、战争计划 5 项通过。Node 91 项通过，含 Chromium 离线展示 55 套。 |
| 计时边界 | 额外的前台复核计时在游戏位于后台时未能启动。实际切窗瞬间的提交竞态未实机复现。未将缺测计为通过。 |
| 本机测试包 | 使用项目打包脚本构建两端 release，独立压缩并验证 SHA-256。解压至新的中文目录，49 个文件与构建目录逐一比对一致。桌面端第 6 个专项通过，使用隔离缓存及包内引擎，隐藏 WebView2 联网导入 25BM 第 5 套、25Cq 第 4 套，均无导入错误。回执依次为 1、2，游戏在后台，状态 `waiting_game`，结束时测试引擎已退出。未以此替代玩家在前台亲测。 |

25BM 在线修订为 `1797052633440`，01 的样本修订为 `1797043679434`。来源已变化，保留原独立回放答案。在线第 5 套导入 24 个技能节点、12 个装备槽、5 块盘，战争计划 8 个分支。25Cq 第 4 套为 37 个技能节点、9 个装备槽、5 块盘，战争计划 9 个分支。试用时以实际导入的变体为准。

本机产物 `dist/HongHUD-D4-v0.0.5-local-20261212-phase1-x64.zip`，16,549,740 字节，使用系统 WebView2。构建目录由 `dist/last-build.txt` 指向。压缩包及运行文件仅在本机生成，不纳入 Git。

```text
SHA-256  B0FD808C54A7CB46D3E25DBF3E5944F674263C92C76265308A2F4B44E03EF9ED
```

复验可沿用[导入回放](highlight-import.md)和[职业回放](highlight-input-realms.md)的环境变量。先导出全部 55 套会话，再运行依赖这些会话的脚本。前台计时单独运行。

```powershell
node scripts/check-highlight-coverage.cjs
cargo test --locked --offline --manifest-path desktop_native/Cargo.toml -- --include-ignored --test-threads=1
node --test desktop_native/tests/*.test.cjs scripts/*.test.cjs
cargo test --locked --offline --release --manifest-path overlay_native/Cargo.toml
cargo test --locked --offline --release --manifest-path overlay_native/Cargo.toml --bin HongHUD-Overlay -- skill_progress::identity:: character_class:: scene:: window_change_during_draw failed_submission --include-ignored --test-threads=1
cargo test --locked --offline --release --manifest-path overlay_native/Cargo.toml --bin HongHUD-Overlay -- desktop_session::tests::class_mechanics_reach desktop_session::tests::exported_plans_reach equipment_replay::both_25cq_screens_highlight equipment_replay::item_power_on_real_cards warplan::tests::nine_mouse_branches warplan::tests::every_exported_variant warplan::tests::native_frames wrapped_unique_star_recovers empty_socket_cards --ignored --test-threads=1
```
