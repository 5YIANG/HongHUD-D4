# 地狱狂潮蠕虫候选点

## 本地数据

正式 ZIP、离线 ZIP 和商店包均内置地图。首次安装后小地图和大地图标记默认开启，无需下载或转换数据。升级保留已有开关偏好。若设置提示数据不可用，请重新完整解压或修复安装后重启助手。地图不可用时其他功能仍可使用。

## 自定义数据（可选）

如需覆盖内置版本，关闭助手，将你有权使用的兼容文件 `zones.json` 和 `terrain.bin` 放在 `%LOCALAPPDATA%\HongHUD-D4\hellwyrm` 下并重新启动。移走该目录并重启可恢复内置数据。

如果你已获得使用许可并持有相应的 S16 本地导出文件，可以用 Python 3.10+、Pillow、NumPy 运行下面的离线转换。输入目录包含 `map-display.c37296e3.json` 和脚本列出的七张 WebP。脚本核对输入的 SHA-256，输出目录必须尚不存在。

```powershell
python scripts/prepare_hellwyrm.py "D:\map-cache" "$env:LOCALAPPDATA\HongHUD-D4\hellwyrm"
```

参考数据源为[不白给互动地图](https://bubaigei.com/d4/map/) S16 版本 20261207，页面标注来源为 [Helltides](https://helltides.com/)。本机验证使用了 7 个区域、269 个候选点。各区域按 `zones.json` 数组顺序排列，`origin` 为裁剪框的左上角，`size` 为宽高，`points` 与 `waypoints` 为底图像素坐标，`name` 为显示名称。`terrain.bin` 按区域依次保存二值地形，逐行排列，每字节低位在先，每区补齐到整字节。请勿将第三方数据或截图加入提交。

## 集成到安装包

两个发布工作流均配置 Python 3.14，安装 `scripts/requirements-hellwyrm.txt` 中的固定版本。默认构建通过 `scripts/release_hellwyrm.py` 在临时目录获取上述 S16 数据，校验 8 个源文件后转换，再校验两份输出的 SHA-256。下载失败或版本变化会中止构建。更新数据源时需重新核对来源、许可、区域和点位，并同步更新校验值。

本地可先运行 `python -m pip install --only-binary=:all: -r scripts/requirements-hellwyrm.txt`，再执行 `./scripts/Build-HongHUD.ps1`。也可用 `-HellwyrmAtlas D:\authorized-atlas` 指定具备分发权的预处理目录，跳过地图下载和 Python 转换。

构建将 `zones.json` 和 `terrain.bin` 放入 `data/hellwyrm`，再调用随包悬浮层生成两个尺度的索引。ZIP 和 MSIX 封包后逐一比对四个文件与构建目录中的哈希。安装包不含转换环境、底图或原始点位文件。

桌面端和悬浮层共用格式校验，优先选择有效的用户数据，其次尝试安装包内的数据。两个目录的文件不会混用。两份数据都无效时禁用开关。替换数据后需重启。请在发布前对指定数据运行下列专项测试。

启动时若两项开关均关闭，悬浮层会推迟加载地图和启动搜索线程。后台搜索按需读取对应尺度的 `terrain-3.idx` 或 `terrain-2.idx`。校验项包含地形、点位、尺度和索引内容。索引缺失、损坏或与本地数据不匹配时，在内存中重建，不写入安装目录。每个特征键只保留搜索实际访问的前 100 个候选。用 `cargo test --release --locked --manifest-path overlay_native/Cargo.toml --bin HongHUD-Overlay -- compact_index_preserves_search_order --nocapture` 核对顺序、桶内存和构建耗时。可设置 `D4_HELLWYRM_ATLAS` 指向预处理目录，否则使用合成数据。

## 游戏内验证

选择攻略，保持默认 HUD 和北向地图。切回前台，先观察小地图，再打开大地图拖动、缩放并重新打开。金圈表示候选点。小地图定位成功但视野内无候选时，边缘箭头指向最近候选点。F9 应同步隐藏标记，切到别的窗口应清除旧位置。世界 Boss 提醒和小地图标记同时出现时，提醒向左避让。

一次只匹配一个区域。遮挡、非默认缩放和地形特征不足可能导致无法定位。小地图在活动结束后仍可能显示候选点，无法确认实际刷新、击杀或活动时间。

## 开发与验证


地图跟踪复用原悬浮层的空闲采样调度。移动时小地图目标间隔为 32 毫秒，大地图为 24 毫秒，拖动或缩放大地图时为 16 毫秒。连续四次地形稳定后，小地图放宽到 64 毫秒，大地图放宽到 96 毫秒。只在大地图激活时通过 Windows 原始输入检测滚轮标志，触发短时加速，不记录输入内容。采样间隔不等于显示延迟。

每次先检查场景和地形变化。静止时沿用已验证位置，约每 400 毫秒复核一次，发生遮挡或切换窗口时清除。重新开图时，助手会用当前画面复核同一视图最近 30 秒内的位置。连续搜索失败时退避 120 到 960 毫秒，画面明显变化时可立即重试。地图标记复用巅峰盘的 DirectComposition 合成路径，设备不可用时回退到分层窗口。

- 桌面端将 `hellwyrm_minimap` 和 `hellwyrm_world` 随其他偏好写入 `%LOCALAPPDATA%\HongHUD-D4\settings.json`。原有后台线程读取设置，关闭诊断日志后仍可更新。更改选项不会切换配装、启动新进程或重置 F9 状态。
- 右上角小地图按客户区高度换算边界。地狱狂潮期间用亮路面估算暗红地形的分界，优先搜索两种常见比例，再回退到多尺度搜索。凯基斯坦底图保留低饱和海岸轮廓。
- 开启性能诊断后，可在汇总计数中查看 `hellwyrm_mini_points_presented`、`hellwyrm_mini_arrow_presented` 和 `hellwyrm_world_points_presented`。它们统计含有相应标记且提交成功的画面，不记录截图和坐标。`hellwyrm_still_reused` 和 `hellwyrm_track` 分别表示复用和跟踪次数，`hellwyrm_gpu` 与 `hellwyrm_dc` 表示提交所用的合成路径。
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
