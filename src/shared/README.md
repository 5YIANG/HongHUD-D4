# 双端共享源码

src/desktop 与 src/overlay 分别保留 Cargo.toml、锁文件和二进制入口。两个 main.rs 通过 Rust 模块路径包含这里的源码。改动后需要验证两端测试和构建。

| 位置 | 职责 |
| --- | --- |
| build_data/ | 游戏配装、职业机制、佣兵、消耗品和装备数据。优先沿用客户端字段、ID 和层级，平台特有转换留在导入端 |
| catalog.json | 导入、图标打包、配装识别共用目录 |
| boss_notice.rs、overlay_states.rs | 双端通知和状态协议。桌面 src/overlay_states.rs 将协议转成面板脚本 |
| diagnostics/、hellwyrm_data.rs | 诊断设置、日志、地图数据 |
| ../build-support/windows_brand.rs | 两端 build.rs 使用的 Windows 资源编译逻辑 |

共享模块不依赖对端 src。测试样例从 test 引入。gear 处理装备模型，affix 处理词缀识别，equipment_replay 验证装备场景。
