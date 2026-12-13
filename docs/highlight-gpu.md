# 06 · GPU 识别诊断与运行路径

> **复跑依赖** · [运行脚本](../scripts/gpu-baseline/run.ps1)与[驻留实验](../scripts/gpu-baseline/prepare-resident.ps1)从 `d97d593` 导出隔离副本。先用 `git cat-file -e 'd97d593^{commit}'` 检查本地对象。该提交属于压缩合并前的开发历史，复跑时保留原基点。

2026-12-12。**保留正式 CPU 路径，06 仍待验收。** 本机前台对照中，GPU 原型首件 3391.793 ms 才提交，最后一件出现一次清空后重画。按时且稳定的应亮侧，正式版为 5/5，原型为 1/5。只做了一轮，未取得游戏主交换链帧时间。另对正式扫描器仅切换 ONNX 执行设备，关闭算子跟踪后交替复测两轮，CPU 每轮在时限内完整标出 7/9 侧，CUDA 每轮只有 3/9 侧。两种 GPU 方案都不满足 [02 预算](highlight-baseline.md)。

## 前台游戏实测

在同一机器和玩家背包上依次运行 GPU 常驻原型和正式 CPU 版。简中鼠标、2560×1440、25BM 第 5 套胸甲，沿用 [04 已核对的格位和行](../overlay_native/tests/scene-live.json)。CPU 为 `c1913d6` release，未额外指定核心。GPU 原型沿用下文 `d97d593` 的正式 `finish_scan` 和当前目标的回退词表，按游戏窗口取帧、CuPy 定位和识别，Rust 匹配，独立透明 DComp 层绘制，未启用算子 profiling。两者版本、调度和提交方式均有区别。

[脱敏记录](../scripts/gpu-baseline/live-runs.json)保留两条路径的裁片、行坐标、时间、负载、清空和重画。CPU 按侧提交，GPU 同一帧先后计算两侧，最后一次合并提交。时间从软件观察到悬停开始，GPU 在记录新悬停前先清空前一件。未测鼠标硬件时间或屏幕实际发光时间。

| 动作 | 实际画面，右悬停 + 左已装 | CPU 右 / 左提交 ms | GPU 合并提交 ms |
| --- | --- | --- | --- |
| 1，传奇格 (1945,1015) | 传奇 2 + 2 | 537.174 / 638.068 | 3391.793 |
| 2，稀有格 (2018,1012) | 稀有 0 + 2 | 359.781 / 481.230 | 585.438 |
| 3，直接回传奇格 | CPU 传奇 2 + 2，GPU 仍为稀有 0 + 2 | 373.246 / 482.293 | 426.404，单独记录 |
| 4，空格 (2290,1227) 再回传奇格 | 传奇 2 + 2 | 425.073 / 529.524 | 1105.261，清空后 1503.786 再提交 |

第 3 次鼠标在同一物理位置，目视确认游戏实际显示的物品不同。两次各按当时画面核对，不计为配对。其余三次分别核查 6 侧、10 个应亮行及稀有卡零行。两边最终行位置均符合预期，中心 y 允许 8 px，未观察到多亮。**GPU 最后一次传奇出现闪烁。** 第一次结果在 654.840 ms 判过期未提交。第二次提交后 86.160 ms，由于定位框变化清空，间隔 312.356 ms 后才重画。两个侧受同一次闪烁影响，重画不另算悬停。

| 路径 | 稳定正确 / 应亮 | 成功 P50 / P95 ms | 成功且 >300 ms / 应亮 | 超时侧 | 闪烁侧 |
| --- | --- | --- | --- | --- | --- |
| CPU 冷 | 2/2 | 537.174 / 638.068 | 2/2 · 100% | 0 | 0 |
| GPU 冷 | 0/2 | 无 | 0/2 · 0%，无成功样本 | 2 | 0 |
| CPU 热 | 3/3 | 481.230 / 529.524 | 3/3 · 100% | 0 | 0 |
| GPU 热 | 1/3 | 585.438 / 585.438 | 1/3 · 33.3% | 0 | 2 |

每侧首次正确提交超过 1200 ms 算超时。先提交又清空重画的侧按闪烁排除出成功分位。GPU 冷侧均超时、热侧只有一次稳定成功，不能用慢事件占比下降证明更快。首件 GPU 确认准备扫描 246.274 ms、首次会话初始化 199.517 ms、悬停 / 已装 OCR 各 2591.491 / 343.758 ms、匹配 0.261 / 0.157 ms、合并绘制 2.250 ms。两次切换后识别已明显变快，仍要等待第二侧。

### 抓帧和负载

GPU 实测记录 861 次取到帧的调用，含 381 次空位置和 480 次定位，WGC 取帧至设备同步 P95 为 9.967 ms。6 次识别尝试含未配对与过期结果，卡片处理共 76 次显式 `get()`，26,506,268 字节，主机累计阻塞 51.036 ms，单次 BGRA 最大 16.728 ms。定位阶段另计。未保留原始截图或识别全文，无法从这些日志逐像素复核实机画面。CPU 路径记录分窗 WGC 读回，约 5 秒的完整窗口 P95 在 9.636–12.982 ms，计时边界不同。

| 阶段 | 完整采样数 | 游戏 CPU 均值 | 悬浮进程 CPU 均值 | 整卡 GPU 均值 | 整卡显存峰值 MiB |
| --- | --- | --- | --- | --- | --- |
| CPU 版静止 | 9 | 11.015% | 0.467% | 70.778% | 13418 |
| GPU 版静止 | 9 | 11.777% | 0.299% | 72.667% | 13636 |
| CPU 版切换 | 16 | 11.143% | 0.995% | 70.375% | 13458 |
| GPU 版切换 | 17 | 11.627% | 2.903% | 59.294% | 13987 |

静止取首件前 6 秒，切换合并动作 1、2、4 各自进入物品后的 4 秒。只取完全落入这些时段的约 0.6 秒采样间隔。CPU 轨迹无绝对时间，按最后一次进入空闲状态的日志时间和各悬停时长倒推，只用于粗粒度负载对齐。进程 CPU 用 CPU 秒差除以墙钟秒差和 24，GPU 版合计 Python 和 Rust 子进程，未含独立 nvidia-smi。整卡数字含游戏和其他进程，切换时的 529 MiB 峰值差不能单独归因于模型。原型只在两个指定格附近识别，静止时仍以约 14 Hz 取帧，未启用正式引擎的所有功能。

GPU 原型进程与 CPU 版独立负载采集器都正常完成，退出码 0、标准错误为空。CPU 引擎日志有 `overlay_exit`，未直接读取其进程退出码。此次 PresentMon 在 Windows 安全桌面的提权请求超时，未取得游戏主交换链数据，无法报告 P95/P99 或证明不影响玩家帧率。没有将其他交换链或 02 的静止测量代入。

### 独立核验和采集

使用 [check-live.py](../scripts/gpu-baseline/check-live.py) 默认只核验库内记录。第二条从同一次原件复算，加 `--json` 导出脱敏数据。记录中的时间相对首次传奇悬停，负载数组依次是间隔终点毫秒、时长秒、游戏 CPU、悬浮 CPU、整卡 GPU 和显存 MiB。GPU 帧数组依次是相对毫秒、抓帧毫秒，定位帧另附定位毫秒、卡数、定位读回字节数和阻塞毫秒。CPU 读回数组依次为窗口末相对毫秒、窗口长度毫秒、帧数、P95 微秒。

```powershell
python -B scripts/gpu-baseline/check-live.py
python -B scripts/gpu-baseline/check-live.py --live "$env:TEMP/honghud-06-replay-dd9ea96f/live" --cpu "$env:TEMP/honghud-06cpu-20261212"
```

归档了 [采集入口](../scripts/gpu-baseline/live/launch.ps1)、[WGC 与负载采集](../scripts/gpu-baseline/live/measure.py)和 [Rust 胸甲匹配](../scripts/gpu-baseline/live/live.rs)。使用本文的工具链，在新的 `$lab` 执行 `prepare-resident.ps1 -Lab $lab -WithLive`，运行生成的临时目录副本。以下只做空帧自检，不抓游戏。

```powershell
pwsh -NoProfile -File "$lab/live/launch.ps1" -Tag check1 -Offline
```

采集需要本机历史原型及虚拟环境，见下文。用当前核对过的游戏 PID 和 HWND 启动 `-Tag gpu1 -GamePid $gamePid -Hwnd $hwnd -Seconds 90`。不再内置实测时的进程号和句柄。仅对 2560×1440 的指定游戏窗口取帧，失焦或离开指定格位后清空。启动命令等待至退出，另一个终端查看 `$lab/live/gpu1/ready` 后按表中路线操作，首件至少 6 秒、后续各至少 2 秒。创建同目录空文件 `stop` 提前停止。CPU 版按 [02](highlight-baseline.md) 记录引擎轨迹和性能日志，用 `-Tag cpu1 -MonitorOnly -OverlayPid $overlayPid` 及相同游戏参数独立采负载。核验脚本固定了本轮实际物品和重画次数，复跑的画面或事件有变须重新核对。

## 同组装备回放

在 [02 基线机器](highlight-baseline.md)上使用 i7-14650HX、RTX 5060 Ti 16311 MiB、617.42，Windows x64 GNU，release 构建。未控制后台负载。使用[同一份真值与顺序](../overlay_native/tests/equipment-baseline.json)。每个集合、每种执行路径各启动新进程。每组首屏双侧均按冷启动计，后续按热路径计。驱动和文件缓存可能复用。

[隔离补丁](../scripts/gpu-baseline/experiment.patch)仅在临时副本中增加 CUDA EP、观测与收尾逻辑。两边共用正式 `AffixScanner`、`finish_scan`、预处理、坐标及逐行判分，业务规则仍在 Rust CPU 上运行。CPU 使用随包 ORT，CUDA 使用 onnxruntime-gpu 及 HEURISTIC 卷积搜索，两者均为 1.32.0，二进制不同。下方另测显存常驻的 CuPy 路径。

首张静态可读帧为零点，约 30 ms 一帧、2 ms 轮询，计到扫描器交付全部正确行。每屏截止 1200 ms，超时仍计失败。之后只轮询已在途任务，最晚到本屏起点后 15 s，防止同一次冷启动阻塞下一屏。该回放不包含游戏操作、淡入、WGC、绘制提交及屏幕显示。分位取成功侧最近秩，慢事件按成功且超过 300 ms 计数，分母含所有应亮侧。

## 关闭算子跟踪的两轮对照

12:01，复用下方诊断的 release 可执行文件及各自 ORT 动态库，关闭两边的 ORT profiling。A 为 CPU，B 为 CUDA。每轮前两次运行调参集，后两次运行保留集。第一轮 ABBA，第二轮 BAAB，同一集合的新旧路径各两次。8 个进程退出码均为 0，标准错误为空。[逐侧结果](../scripts/gpu-baseline/timings.jsonl)中 `started` 是进程相对首进程启动的毫秒数。仍有扫描器跟踪、摘要和轮询开销。

| 轮 | 路径 | 完整 / 应亮 | P50 ms | P95 ms | >300 ms / 应亮 | 判错无目标 | 超时 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | CPU 冷 | 3/3 | 257.916 | 264.607 | 0/3 · 0% | 0 | 0 |
| 1 | CUDA 冷 | 0/3 | 无 | 无 | 0/3 · 0%，无成功样本 | 0 | 3 |
| 1 | CPU 热 | 4/6 | 156.366 | 302.475 | 1/6 · 16.7% | 2 | 0 |
| 1 | CUDA 热 | 3/6 | 495.218 | 755.640 | 2/6 · 33.3% | 2 | 1 |
| 2 | CPU 冷 | 3/3 | 181.350 | 182.164 | 0/3 · 0% | 0 | 0 |
| 2 | CUDA 冷 | 0/3 | 无 | 无 | 0/3 · 0%，无成功样本 | 0 | 3 |
| 2 | CPU 热 | 4/6 | 128.368 | 215.432 | 0/6 · 0% | 2 | 0 |
| 2 | CUDA 热 | 3/6 | 425.278 | 644.345 | 2/6 · 33.3% | 2 | 1 |

- 两轮各自命中 CPU 22/27 行、CUDA 6/27 行。每轮两条路径都正确确认无目标 3/3，未观察到误亮或闪烁，手柄仓库均漏 5 行。双方都派发的 11 侧包含迟到结果，逐侧核对裁片、摘要、检测输入、返回行坐标和诊断类别一致。
- CUDA 冷启动旧裤子在 2939.147 / 1757.442 ms 才完成，初始化占 626.886 / 320.670 ms。铁匠悬停侧在 1940.437 / 2513.576 ms 才完成，初始化占 311.989 / 995.378 ms。两轮均未及派发铁匠已装侧，冷启动共 3 侧、13 行未在窗口内亮起。
- 进程热了仍可能超时。CUDA 首次换到头盔时，工作线程分别在 1201.524 / 1295.730 ms 完成，窗口内又少 3 行。对已经出现过的裤子更换威能，CUDA 只需 54.356 / 57.339 ms，CPU 为 140.253 / 96.067 ms。热成功分位未包含超时头盔，不能仅凭最快的重复样本选路径。
- 手柄背包已装侧的派发时刻，CPU 为 156.366 / 128.368 ms，CUDA 为 499.963 / 439.685 ms。第一侧的工作已让 CUDA 第二侧在派发前超过 300 ms。两轮热成功侧的 OCR P95 分别为 CPU 149.180 / 103.258 ms、CUDA 458.890 / 389.814 ms。业务匹配 P95 分别为 0.728 / 0.509 ms、0.702 / 1.070 ms。两个集合中各阶段的分位不可相加，成功样本也不完全相同。

关闭跟踪的回放由同一开关选择 CUDA EP，注册失败即报错。复核了进程次序、无算子日志、可执行文件和 ORT 哈希。实际算子放置来自下方独立的带跟踪诊断，未在这 8 个进程逐节点观测。背景负载、缓存和启动顺序均可能影响结果，不能把两次实验的时间差全归于 profiling。

## 开启算子跟踪的诊断

依次执行 CPU 调参集、CUDA 调参集、CUDA 保留集、CPU 保留集。游戏仍在运行。4 个进程退出码均为 0，标准错误为空。两边均开启 ORT profiling，节点记录、同步和跟踪可能改变耗时，对 GPU 尤其要注意。**本节耗时仅作诊断，不能用作发布性能结论。**

| 路径 | 完整 / 应亮 | P50 ms | P95 ms | >300 ms / 应亮 | 判错无目标 | 超时 |
| --- | --- | --- | --- | --- | --- | --- |
| CPU 冷 | 3/3 | 306.950 | 319.839 | 2/3 · 66.7% | 0 | 0 |
| CUDA 冷 | 0/3 | 无 | 无 | 0/3 · 0%，无成功样本 | 0 | 3 |
| CPU 热 | 4/6 | 181.048 | 341.149 | 1/6 · 16.7% | 2 | 0 |
| CUDA 热 | 4/6 | 561.920 | 1047.449 | 3/6 · 50.0% | 2 | 0 |

- CPU 命中 22/27 行、7/9 侧，CUDA 命中 9/27 行、4/9 侧。两者均正确确认错槽无目标 3/3，误亮、观测到的闪烁各 0。手柄仓库双剑均错误返回 `NoTarget`，两侧分别漏 1、4 行，保留 02 原缺陷。
- CUDA 首屏旧裤子任务在 4292.611 ms 完成，其中初始化 772.855 ms、OCR 3483.872 ms，超时漏 7 行。保留集铁匠悬停侧在 2311.434 ms 完成，其中初始化 383.773 ms、OCR 1894.239 ms，漏 2 行。在途任务占用唯一工作线程，已装侧窗口内未派发，另漏 4 行。迟到结果只供对照，未补计命中。
- 热路径也有单次更快的样本。换威能的裤子为 CUDA 133.751 ms、CPU 160.696 ms。手柄背包的已装侧却从 341.149 ms 增至 1047.449 ms，双卡第二侧从同一帧起算，包含第一侧等待。

## 算子、输入和读回

[逐侧证据](../scripts/gpu-baseline/results.jsonl)每个进程首条存可执行文件及 ORT 的 SHA-256、执行提供程序统计、每次模型输入输出形状，后续记录对应侧。`job.worker` 是工作线程完成时刻，`ready_ms` 是成功结果可用时刻，`job.late` 表示截止后收取，`job: null` 表示无任务记录。11 个双方都完成计算的侧含 2 个迟到侧，裁片坐标、BGRA 字节的 Rust `DefaultHasher` 摘要、检测截取区域及输入尺寸、返回行左上角和诊断类别逐侧一致。摘要仅用于同一程序的配对核对。未逐帧记录整屏或所有 OCR 文本。

| 进程 | 检测调用 / 节点 | 识别调用 / 节点 | 节点实际提供程序 | 检测输出字节 | 识别输出字节 |
| --- | --- | --- | --- | --- | --- |
| CPU 调参 | 4 / 836 | 22 / 2112 | CPUExecutionProvider | 6,856,704 | 170,440,080 |
| CUDA 调参 | 4 / 760 | 22 / 1804 | CUDAExecutionProvider | 6,856,704 | 170,108,592 |
| CUDA 保留 | 7 / 1330 | 35 / 2870 | CUDAExecutionProvider | 2,711,552 | 264,997,032 |
| CPU 保留 | 8 / 1672 | 38 / 3648 | CPUExecutionProvider | 2,998,272 | 283,891,848 |

统计 ORT profile 中所有 `Node` 的 `args.provider`。CUDA 组无 CPU 节点，图融合不同，节点数不可当耗时。每次 `model_run` 取末个 Sigmoid、Softmax 或 BiasSoftmax 的输出尺寸，核对 float 元素数 × 4 和 `output_size`。调参集即使检测输入一致，识别批次宽度仍出现 884 与 872 的差异，输出量也不同。不能据最终坐标一致推定中间结果完全相同。

正式代码用 CPU 张量 `TensorRef::from_array_view` 送入 `Session::run`，CPU 通过 `try_extract_tensor::<f32>` 读取检测图和识别分数。上述数字是逻辑输出量，未实测 PCIe 传输或读回延迟。节点中未出现显式 Memcpy，不能据此断定没有读回。静态回放也未测真实抓屏读回。

## 独立复算与复跑

在仓库根目录执行。以下均无需 GPU。前两条分别复算带跟踪的诊断、关闭跟踪的时间对照。第三条验证隔离补丁。最后两条从本机原件重新提取统计，原件可能随临时目录清理。可加 `--jsonl` 输出脱敏逐侧记录。

```powershell
node scripts/gpu-baseline/check.cjs
node scripts/gpu-baseline/check.cjs --timing
pwsh -NoProfile -File scripts/gpu-baseline/run.ps1 -PrepareOnly
node scripts/gpu-baseline/check.cjs "$env:TEMP/honghud-06-replay-dd9ea96f"
node scripts/gpu-baseline/check.cjs "$env:TEMP/honghud-06-replay-dd9ea96f" --timing
```

[复算脚本](../scripts/gpu-baseline/check.cjs)检查固定侧序、人工真值漏行编号、超时、负例、算子提供程序、检测尺寸及双方共同派发侧的返回行，输出每模型调用数、节点数、输出字节及侧统计。逐行文字、行框和槽位判分来自 02 的 Rust 回放，脱敏结果本身无法重新 OCR。脚本只覆盖本组每侧至多一次派发、无全图回退的情况。

[复跑脚本](../scripts/gpu-baseline/run.ps1)将固定提交导出至新临时目录，以离线锁定依赖构建并分别放入 CPU 和 CUDA DLL，在同一实验目录保存原始日志和算子 profile。需 PowerShell 7、Git、tar、Node、Rust GNU 和本机缓存的 Cargo 依赖。CPU 目录含随包 `onnxruntime.dll` 和 `onnxruntime_providers_shared.dll`。CUDA 环境为 `onnxruntime-gpu 1.32.0`、`nvidia-cuda-runtime 13.5.76`、`nvidia-cublas 13.11.0.59`、`nvidia-cudnn-cu13 9.29.0.40` 等，使用 site-packages 下的 `onnxruntime/capi` 与 `nvidia` DLL。未随仓库分发运行库。以下是本机已有工具链的用法，临时目录失效时须指定等效环境。

```powershell
$tools = "$env:TEMP/honghud-main-baseline-84ba84a-20261212/tools"
$env:PATH = "$tools;$(rustc --print sysroot)/lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained;$env:PATH"
$env:WINDRES_PREPROCESSOR = "$env:TEMP/honghud-analysis-target/cpp-passthrough.exe"
$env:RUSTFLAGS = "-C dlltool=$tools/dlltool.exe"
$cpu = "$env:TEMP/honghud-affix-identity-fix-84ba84a/target/release/deps"
$old = "$env:TEMP/honghud-gpu-8e28918"
pwsh -NoProfile -File scripts/gpu-baseline/run.ps1 -CpuRuntime $cpu -SitePackages "$old/venv/Lib/site-packages" -WithTimings
```

去掉 `-WithTimings` 只做算子诊断。已有诊断原件、尚未做时间对照时，将 `$lab` 设为该次脚本打印的实验目录，用[回放脚本](../scripts/gpu-baseline/replay.ps1)补做。它在 `bench/timing1` 和 `bench/timing2` 新建记录，不覆盖之前的测量。

```powershell
pwsh -NoProfile -File scripts/gpu-baseline/replay.ps1 -Lab $lab -SitePackages "$old/venv/Lib/site-packages" -Timing
```

## 常驻图像与正式匹配

旧 CuPy 原型的定位、预处理、检测、候选框、识别和 argmax 在 GPU 执行，两个 ORT 模型都用 I/O Binding 直接绑定 GPU 张量。保留 GPU 上的完整 BGRA 帧和 BGR 工作副本。为接入正式规则，显式读回卡片像素供 Rust 选取检测区域、找橙色星标及建立内容校验信息。识别后的文字和相对行框交给独立的 [Rust 桥接测试](../scripts/gpu-baseline/resident.rs)调用原 `finish_scan` 和 02 的 `Observation.observe`。本实验没有复刻扫描器的淡入确认、队列和重试，也没有实现原生 OCR 的下半卡跳读及整图回退。

[逐帧证据](../scripts/gpu-baseline/resident-runs.jsonl)覆盖历史行回放、开启跟踪一轮、关闭跟踪两轮及负载模拟。历史行取原 `resident.json` 的首轮两张 25Cq 图，按 4 个目标重放，返回 7、3、2、0 行。后续每轮均读同一组 8 屏 12 侧，定位由 GPU 独立计算，不用参考坐标引导。每个集合重启 Python 和 Rust 子进程，CUDA 编译缓存可复用。

| 关闭算子跟踪 | 冷完整 / 应亮 | 冷超时 | 热完整 / 应亮 | 热 P50 / P95 ms | 热 >300 ms | 热判错无目标 |
| --- | --- | --- | --- | --- | --- | --- |
| 第 1 轮 | 0/3 | 3 | 4/6 | 224.222 / 503.684 | 2/6 · 33.3% | 2 |
| 第 2 轮 | 0/3 | 3 | 4/6 | 144.729 / 518.573 | 2/6 · 33.3% | 2 |

这条路径以完整静态图已上传为零点，计到 Rust 返回每侧判分，含定位、首次模型加载、读回、管道传输和逐字节校验。另存 Python/CuPy 导入和上传时间。双侧来自同一帧，逐侧处理，即使第一侧超时也计算第二侧。旧裤子分别在 1583.850 / 1389.962 ms 返回，铁匠两侧第 1 轮 1376.475 / 1463.909 ms、第 2 轮 1393.687 / 1480.096 ms。冷侧均无成功分位，超过 300 ms 且成功为 0/3。两轮各有 9/27 行及时命中、3/3 错槽正确、0 误亮。相同的手柄仓库 5 行始终漏亮。和 CPU 扫描器的计时起终点、调度、OCR 实现不同，不能据此直接计算玩家可见加速比。

- 每轮每屏存解码后原帧 SHA-256。Rust 检查每个 GPU 送回的 BGRA 裁片与同一源图区域逐字节相同。再核对 CPU 参照的侧序、裁片、摘要、检测区域与尺寸、返回行左上角和诊断，12 侧均一致。三轮完整行框也一致。带算子跟踪的一轮检测 / 识别分别记录调参集 760 / 1476、保留集 1520 / 3116 次节点执行，均为 CUDAExecutionProvider。
- 三轮各 96 次显式设备到主机读回，共 14,167,872 字节。候选数量 32、候选框 5,568、卡片像素 14,019,168、检测框 5,008、字符索引 138,096 字节。关闭跟踪的两轮 `get()` 累计阻塞 31.926 / 46.256 ms，含等待先前 GPU 工作的时间。这里只量显式返回的数组，未纳入库内部的同步或隐式复制，也未测总线吞吐。

### 短时负载与异常模拟

独立预热两个调参物品后，按每 30 ms 一次交替产生 60 个输入，最多一个任务执行，等待时只留最新输入。按实际服务完成时刻判断代次，模拟输出端不画窗口。26 个任务实际执行，34 个被更新输入覆盖，25 个过期结果丢弃，最后一帧从预定输入时刻到输出为 124.064 ms。1.894 秒内 Python 进程 CPU 秒差除以墙钟秒差和 24 为 3.884%，未含匹配子进程。CuPy 池的任务间最大保留量 80.910 MiB，未含 ORT、驱动和游戏，不能用作整卡显存峰值。

在检测器建立绑定时注入一次不可用异常，清空模拟输出、重建真实 ORT 会话到头盔三行恢复耗时 390.295 ms。随后模拟窗口代次切换，拒绝上一帧结果，将 2560×1600 单卡切到 1024×576 双卡，重新分配并正确返回 2+4 行。关闭 Rust 子进程、等待正常退出、再次启动后恢复换威能裤子两行。以上验证实验适配层的处理顺序。没有迫使系统驱动失效、重建真实 WGC 窗口或模拟操作系统崩溃。

### 复算与复跑常驻实验

使用 Python 3.12 和 `-B` 时，第一条只读仓库记录，无需 GPU、CuPy 或历史目录。第二条使用历史原件。加 `--jsonl` 可提取逐帧记录。

```powershell
python -B scripts/gpu-baseline/check-resident.py
$lab = "$env:TEMP/honghud-06-replay-dd9ea96f"
python -B scripts/gpu-baseline/check-resident.py $lab
```

重新运行时沿用前述本机工具链和旧原型环境，设 `$lab` 为新的实验目录，要求尚无 `resident` 子目录。构建会导出固定提交，只向副本添加测试入口。[常驻回放](../scripts/gpu-baseline/resident.py)校验旧 Python 文件和 CUDA 核函数摘要后才会使用它们。未随库分发的原型和虚拟环境若已清理，仍可复算保存的记录。

```powershell
pwsh -NoProfile -File scripts/gpu-baseline/prepare-resident.ps1 -Lab $lab
foreach ($run in 'history','profile','repeat1','repeat2','load') {
    pwsh -NoProfile -File scripts/gpu-baseline/run-resident.ps1 -Lab $lab -Prototype $old -Run $run
    if ($LASTEXITCODE) { throw "Failed $run" }
}
python -B scripts/gpu-baseline/check-resident.py $lab
```

## 旧原型退出问题

`honghud-gpu-8e28918/replay-e2e.log` 留有 `Completed 26 replay submissions` 后接 `Windows fatal exception: access violation` 和 `<no Python frame>`，未保留进程退出码。旧 Python 原型在 GPU 常驻图像、CuPy 预处理、ORT I/O 绑定后用子串筛选，裤子还会选中基础护甲。它只回放两张单卡静态图，虽打开 WGC，却未取用抓屏帧。不得拿其提交时间替代正式规则对照。

**已在自有窗口复现并修复本机旧回放子进程的退出崩溃。** [退出探针](../scripts/gpu-baseline/probe-exit.py)校验原型脚本、核函数和 `bridge.dll` 哈希，使用原虚拟环境、CuPy 14.2.0 与 `-X faulthandler`。最初用隐藏窗口无法打开 WGC。略过 WGC 的两轮以 COM 初始化和同一 bridge 代替捕获会话，保留隐藏 DComp 提交、模型和原始全局对象生命周期。后续让父进程在左上角短暂显示自有 80×48 纯黑无边框窗口，分层、鼠标穿透、非激活，独立子进程只对它打开 WGC，子进程结束即销毁。未指向游戏。

| 试验 | 每图轮数 | 完成提交 | 退出码 | 标准错误 |
| --- | --- | --- | --- | --- |
| 隐藏窗口，原 WGC | 1 | 0 | 1 | RuntimeError，Cannot open WGC session |
| 隐藏窗口，略过 WGC | 1 | 2 | 0 | 空 |
| 隐藏窗口，略过 WGC | 13 | 26 | 0 | 空 |
| 角落小窗，原 WGC 加线程记录 | 1 | 2 | 3221225477 | access violation |
| 角落小窗，原版未改动 | 13 | 26 | 3221225477 | access violation |
| 角落小窗，保留捕获模块 | 1 | 2 | 0 | 空 |
| 角落小窗，保留捕获模块 | 13 | 26 | 0 | 空 |

### 故障定位

- 一次单独的 `capture_open → capture_close` 退出 0。完整回放打印全部提交后退出 `0xC0000005`。加线程记录后确认同一线程创建 WGC、创建 DComp、关闭 DComp、关闭 WGC，再进入 Python 的 atexit。原 bridge 的 DComp 先销毁窗口再释放成员，捕获状态析构时先关 session 再关 frame pool，状态释放后才调用 CoUninitialize。此回放没有调用 capture_frame，所以没有在途 CUDA 映射。
- 两次额外的单轮原生诊断均崩溃。测试子进程的异常记录显示访问类型为执行，实际故障在另一原生线程上。第二次在释放前记录本进程各模块范围，故障时地址已不属于加载中的模块，按先前范围映射回 `GraphicsCapture.dll+0x10c7c`，本机版本 10.0.26100.10248。栈从诊断回调往下依次是 `ntdll.dll+0xc6e06`、`+0xc65a5`、`+0x16a48e`、先前的捕获模块地址。没有更深的有效栈，无法区分具体异步回调。单看 Python 报出的主线程和 `<no Python frame>` 会误判线程。
- 改动仅限旧回放子进程。在成功打开 WGC 后用 `GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN)` 保留已加载的 `GraphicsCapture.dll` 至该进程退出。WGC、DComp、COM 仍按原顺序释放。修复前后按顺序取 `case, trial, cards, matches`，键排序后以紧凑 UTF-8 JSON 计算 SHA-256。2 次提交均为 `44725db55ee5565bd863ed3f5e024e9706816eba8cf86cf103bf2b7862bfe618`，26 次均为 `fa88c67d997b058143a49700e4c96ce848945b49f6a3b24602f577e44bd5666a`。
- 该修复让进程存活期间无法卸载这个实现模块。它依赖本机模块名，仅应用于隔离的实验副本。未改正式引擎或历史原件，也未证明不同系统版本、实际取帧和长时间运行下同样稳定。

### 复核与复跑

隐藏窗口的原记录在 `%TEMP%/honghud-06-replay-dd9ea96f/exit/*.result.json`。角落小窗原件在 `%TEMP%/honghud-06-wgc-4e01337f` 下各试验的 `result.json`、`replay.err` 与 `trials.json`。其中 `wgc-owner-1`、`wgc-original-13` 是两组失败，`wgc-pin-1`、`wgc-pin-13` 是两组修复，`wgc-observe-2` 为带模块范围的额外诊断。原生诊断只用于归因，复跑脚本不安装异常回调。

以下可将 `$lab` 指向上一步输出的实验目录。加 `--prepare-only` 只生成探针脚本。第一条 Python 命令复跑隐藏窗口对照。第二条显式启用角落小窗，各跑原版及修复版 1、13 轮，原版子进程可能崩溃。脚本保留每次退出码和日志，检查修复版退出、提交数与输出摘要。探针依赖原临时目录中未随仓库分发的历史文件。

```powershell
$lab = "$env:TEMP/honghud-06-replay-dd9ea96f"
& "$old/venv/Scripts/python.exe" scripts/gpu-baseline/probe-exit.py $old "$lab/src"
& "$old/venv/Scripts/python.exe" scripts/gpu-baseline/probe-exit.py $old "$lab/src" --corner
```

## 离屏自有窗口的真实取帧和重启

2026-12-12，原型的 [WGC 探针](../scripts/gpu-baseline/probe-window.py) 只对本进程拥有的两个小窗口取帧。窗口位于虚拟桌面左上角外 1024 像素，置底、禁止激活、鼠标穿透。每次更新只从内存写入四块自制颜色，不读取桌面或游戏。首轮准备时系统默认 DPI 将 160×96 映射为 200×120，尺寸校验拒绝了该轮。以下两轮均只在自有测试线程临时启用每显示器 DPI 感知，结束时恢复。

两个进程依次运行，第二个从新的序号区间开始。沿用已校验的历史 `live-gpu.py`、`bridge.dll` 和上述保留捕获模块的退出修复。每次正常取帧经过 WGC、双缓冲帧池、D3D11 复制、CUDA 映射与解映射、CuPy BGRA 和连续 BGR 两个缓冲区。每个象限分别读取一个坐标的 4 和 3 字节，共 28 字节，核对方向、序号、反码与颜色。这里测量的是测试进程等待可用帧的时间，含轮询及读回校验，未运行 OCR、匹配或浮层提交。

| [两轮日志](../scripts/gpu-baseline/window-runs.jsonl) | 第一进程 | 第二进程 |
| --- | ---: | ---: |
| 停读期间连续更新 12 次，逐次等待 DWM 刷新 | 195.134 ms | 192.295 ms |
| 恢复读取的顺序，按提交次序计数 | 第 2 张 → 第 12 张 | 第 2 张 → 第 12 张 |
| 恢复读取到最后一次更新，无重发 | 22.235 ms | 27.383 ms |
| 同一窗口从 160×96 改为 224×132 | 24.844 ms | 34.226 ms |
| 更新后销毁窗口，仍从旧会话读到的帧 | 1 张 | 1 张 |
| 新建不同句柄，重建采集并读到 128×88 新帧 | 13.350 ms | 15.270 ms |
| 有在途映射时再次取帧 | 拒绝，-2 | 拒绝，-2 |
| 带映射直接关闭会话，再开同一窗口读到新帧 | 25.910 ms | 23.151 ms |
| 子进程退出码，标准错误长度 | 0，0 字节 | 0，0 字节 |

**积压后第一次拿到的帧可能已经过时。** 两次都晚了 10 次更新。窗口销毁后也能读到最后排队的图像。探针丢弃旧会话读数，主动重建会话后才接受新窗口帧。历史桥接只取帧池中当下可用的最后一帧，无法保证它就是窗口的最新画面。不能以一次取帧或图形位置不变证明结果仍有效，仍须在提交前核对窗口身份、代次、内容与结果年龄。

[离线复算](../scripts/gpu-baseline/check-window.py)只需 Python 标准库。重采另需本机历史原型、原虚拟环境及可用的 NVIDIA 设备，运行后生成独立目录和日志。探针不接受目标窗口参数。

```powershell
$old = "$env:TEMP/honghud-gpu-8e28918"
& "$old/venv/Scripts/python.exe" scripts/gpu-baseline/check-window.py
$run = Join-Path $env:TEMP ("honghud-wgc-" + [guid]::NewGuid())
& "$old/venv/Scripts/python.exe" scripts/gpu-baseline/probe-window.py $old $run > "$run.jsonl"
if ($LASTEXITCODE) { throw 'WGC test failed' }
& "$old/venv/Scripts/python.exe" scripts/gpu-baseline/check-window.py "$run.jsonl"
```

## 剩余验收

1. 自有小窗验证了采集层积压、变尺寸、重建和短时重启，并发现旧帧仍可读。还需在游戏全链路确认旧结果不会提交，验证窗口重建后的自动恢复、设备失效和长时间稳定性。
2. 此次实机仅有一组物品和一轮先 GPU 后 CPU 的切换记录。需补第二轮及反序验证，复核每帧输入、算子、真实读回和提交，测静止与满载的游戏主交换链帧间隔、CPU/GPU、显存、队列及结果年龄。
3. 02 规定新增超时即回退，热回放 P95 复查线为 347.631 + 62.548 = 410.179 ms。此次两轮关闭 profiling 的静态对照均未通过。后续候选仍需热实机两轮 P95 均低于 502.952 ms，慢事件比例不升，并通过 [02 的正确性与帧时间等预算](highlight-baseline.md)。

## 提交前复核前台窗口

2026-12-12，阶段收尾。正式 CPU 版在 `EndDraw` 成功之后、`UpdateLayeredWindow` 或巅峰盘 `Present` 之前复核前台、窗口句柄、位置和尺寸。只有本轮确实需要重绘时才多查一次。发生变化立即取消本帧、隐藏旧层，不计成功提交，也不报绘图失败。纯移动重画，失焦、换窗口和变尺寸额外强制重新附着，即使下一轮已经切回原窗口也不能续用这次采集。

`cargo test --release --locked --offline --manifest-path overlay_native/Cargo.toml --bin HongHUD-Overlay -- window_change_during_draw failed_submission character_class:: skill_progress::identity:: scene:: --include-ignored --test-threads=1` 30 项通过，包括模拟失焦后马上切回、移动、改尺寸、换句柄和原失败重试。常规 release 278 通过，86 项按默认跳过。实机观察圣骑士重新获得前台后背包正常识别，切出后 `waiting_game` 且职业为空。没有复现恰好提交的瞬间切走，尚未限制同一窗口的积压帧龄。单独的 `foreground_recheck_cost --ignored --nocapture` 因游戏在后台未能启动计时，暂不报告开销。不据此验收 06。
