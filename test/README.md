# 回归测试入口

从仓库根目录运行。desktop 和 overlay 分别验证桌面与悬浮层，integration 验证跨端导入与工作区选择，performance 保存性能回放，Rust 模块单测跟随源码。普通贡献检查不依赖游戏客户端。

| 范围 | 入口与输入 |
| --- | --- |
| 攻略库拖拽 | 本机可用 playwright-core 和 Chromium 时，设置 `$env:D4_SHELF_DRAG='1'` 并执行 `node --test test/desktop/shelf_drag.test.cjs`。桌面端 Rust 单测另用独立进程验证重启后的顺序和收藏状态。 |
| 自动化 | 下方 Node 和 Rust 命令。贡献 CI 校验资源和桌面端、编译悬浮层测试并执行 matcher，发布流程准备 DLL 后扩大覆盖 |
| 固定样例 | fixtures/ 保存识别截图与结构化输入。双端 Rust 单元测试也会编译引用这里的文件 |
| 历史基线 | baselines/ 保存标注、轨迹与指标。08、09、11 等沿用历史任务或采样批次编号，不能作为当前游戏版本使用。用文件名在 docs 和 test 内检索采样条件 |
| 离线回放 | node test/overlay/check-equipment-baseline.cjs、node test/overlay/check-warplan.cjs。独立 check 脚本的可选参数见相应文件头，部分需要外部记录 |
| 实机与外部输入 | 先按 docs/highlight-* 中对应场景准备采样、游戏数据或导入快照，再单独指定测试名及 --ignored。避免对全部忽略项批量执行 |

```powershell
$tests = Get-ChildItem test -Recurse -File -Filter '*.test.cjs'
node --test $tests.FullName
node scripts/assets/panel-assets.mjs --check
./test/integration/Test-ReleasePayload.ps1
cargo test --locked --manifest-path src/desktop/Cargo.toml
cargo test --locked --manifest-path src/overlay/Cargo.toml
```

悬浮层完整测试需按[发布流程](../.github/workflows/release.yml)准备 ONNX Runtime DLL。
更新基线时保留旧批次，新增脱敏输入、人工标注和对应校验，记录游戏构建号、分辨率、采样步骤与误差。不要用待测输出自动覆盖期望结果。
