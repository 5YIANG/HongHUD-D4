# 地狱狂潮蠕虫候选点

## 本地数据

仓库和安装包不包含地图素材或点位。没有数据时，地图选项不可用，助手照常提供其他功能。程序不会下载地图。

仅使用你有权使用的数据。关闭助手，将兼容的 `zones.json` 和 `terrain.bin` 放在 `%LOCALAPPDATA%\HongHUD-D4\hellwyrm` 下并重新启动。设置中的小地图和大地图开关默认开启。数据格式不正确时，悬浮层跳过地图识别。打开诊断后可查看 `hellwyrm_unavailable`。

如果你已获得使用许可并持有相应的 S16 本地导出文件，可以用 Python 3.10+、Pillow、NumPy 运行下面的离线转换。输入目录包含 `map-display.c37296e3.json` 和脚本列出的七张 WebP。脚本核对输入的 SHA-256，输出目录必须尚不存在。

```powershell
python scripts/prepare_hellwyrm.py "D:\map-cache" "$env:LOCALAPPDATA\HongHUD-D4\hellwyrm"
```

参考数据源为[不白给互动地图](https://bubaigei.com/d4/map/) S16 版本 20261207，页面标注来源为 [Helltides](https://helltides.com/)。本机验证使用了 7 个区域、269 个候选点。各区域按 `zones.json` 数组顺序排列，`origin` 为裁剪框的左上角，`size` 为宽高，`points` 与 `waypoints` 为底图像素坐标，`name` 为显示名称。`terrain.bin` 按区域依次保存二值地形，逐行排列，每字节低位在先，每区补齐到整字节。请勿将第三方数据或截图加入提交。

## 游戏内验证

选择攻略，保持默认 HUD 和北向地图。切回前台，先观察小地图，再打开大地图拖动、缩放并重新打开。金圈表示候选点。小地图定位成功但视野内无候选时，边缘箭头指向最近候选点。F9 应同步隐藏标记，切到别的窗口应清除旧位置。世界 Boss 提醒和小地图标记同时出现时，提醒向左避让。

一次只匹配一个区域。遮挡、非默认缩放和地形特征不足可能导致无法定位。小地图在活动结束后仍可能显示候选点，无法确认实际刷新、击杀或活动时间。

## 开发与验证


在原悬浮层的空闲模式下，地图跟踪将小地图的目标采样间隔设为 32 毫秒，大地图为 24 毫秒，按下鼠标拖动大地图时为 16 毫秒。采样间隔不等于显示延迟。重新开图时，助手会用当前画面复核同一视图最近 30 秒内的位置。画面明显变化时可以跳过 120 毫秒的搜索等待。

- 桌面端将 `hellwyrm_minimap` 和 `hellwyrm_world` 随其他偏好写入 `%LOCALAPPDATA%\HongHUD-D4\settings.json`。原有后台线程读取设置，关闭诊断日志后仍可更新。更改选项不会切换配装、启动新进程或重置 F9 状态。
- 右上角小地图按客户区高度换算边界。地狱狂潮期间用亮路面估算暗红地形的分界，优先搜索两种常见比例，再回退到多尺度搜索。凯基斯坦底图保留低饱和海岸轮廓。
- 开启性能诊断后，可在汇总计数中查看 `hellwyrm_mini_points_presented`、`hellwyrm_mini_arrow_presented` 和 `hellwyrm_world_points_presented`。它们统计含有相应标记且提交成功的画面，不记录截图和坐标。
- [图层](../overlay_native/src/hellwyrm.rs) 在原项目捕获的画面内定位，后台仅复制所需地图区域。[地形匹配](../overlay_native/src/hellwyrm/terrain.rs) 使用多尺度描述子和传送点辅助判断。结果在当前画面上复核后交由原 Direct2D 悬浮层绘制。切到其他窗口、打开装备页或关闭图层会使旧结果失效。
- 构建使用项目原打包脚本。自动测试包括设置写入与重载、两种地图的投影、移动、裁剪、遮挡和失焦清理。实景回放为[攻略截图](https://www.gamersky.com/handbook/202306/1603050.shtml)，反例为[带红色装饰的截图](https://www.gamersky.com/handbook/202607/2166115.shtml)。参考图不随包分发，截图回放未覆盖全部实机条件。

```powershell
./scripts/Build-HongHUD.ps1
cargo test --locked --manifest-path desktop_native/Cargo.toml --bin HongHUD-D4
cargo test --locked --manifest-path overlay_native/Cargo.toml --bin HongHUD-Overlay
cargo test --locked --manifest-path overlay_native/Cargo.toml --bin HongHUD-Overlay -- offscreen_hellwyrm_rings --ignored
```

默认单元测试使用确定性生成的地形，无需任何外部素材。用本地实景回放替代合成地形时，设置以下三个环境变量。

- `D4_HELLWYRM_ATLAS` 指向本地 S16 转换输出目录。
- `D4_HELLWYRM_REPLAY` 指向七张对应版本的 WebP、`world-real.jpg`、`mini-real.jpg` 和六张反例所在的目录。
- `D4_MINI_CASES` 是用分号分隔的测试用例。每项写成 `路径|[区域索引,地图中心X,地图中心Y,比例]`，无地图反例写作 `路径|empty`。使用 1920×1080 游戏客户区右上角 400×300 原尺寸图。区域索引从 0 开始，中心坐标以底图像素计，比例为屏幕像素与底图像素之比。局部回放从无位置提示的状态开始，校验区域、位置、候选点或箭头，以及 Direct2D 实际绘制和隐藏后的像素。样本仅保存在本机。

运行 `cargo test --locked --manifest-path overlay_native/Cargo.toml --bin HongHUD-Overlay -- hellwyrm --include-ignored --test-threads=1`。
