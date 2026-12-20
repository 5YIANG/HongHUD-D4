# HongHUD-D4 版权、品牌与第三方声明 / Copyright, Brand & Third-Party Notice

Copyright © 2026 HongHUD (洪哥). All rights reserved.

按[《贡献权利转让协议》](CONTRIBUTION-AGREEMENT.md)完成转让的原创贡献，其可转让著作财产权归项目原作者。贡献者保留署名权等依法不可转让的权利。公众许可和第三方权利不变。

For original contributions assigned under the [Contribution Assignment Agreement](CONTRIBUTION-AGREEMENT.md), the original project author holds the transferred economic rights. Contributors retain attribution and other non-transferable rights. The public license and third-party rights remain unchanged.

---

## 中文说明

### 1. 源码许可证与禁止商业倒卖
本仓库中由原作者编写的代码采用 **PolyForm Noncommercial License 1.0.0** 许可（全文见根目录 `LICENSE` 文件）：
- 欢迎个人玩家免费下载、使用、自行编译、学习、修改及**免费分享**（须保留原始版权与许可证声明）。
- **未经作者书面授权，禁止任何形式的商业使用与收费分发**，包括但不限于：将官方安装包或自编译包在闲鱼、淘宝、拼多多、发卡网、付费网盘等渠道收费转卖；改名/改图标/套壳后售卖；以及在付费会员群、付费课程或商业工具箱中捆绑提供。
- 官方免费发布渠道仅为 Microsoft Store、GitHub Releases 与官网 `https://honghud.app`。如你在任何渠道付费买到本软件，请第一时间向平台举报并申请退款。
- 如需商业授权或合作，请联系作者获取书面许可。

### 2. 品牌与商标保护
`HongHUD`、`HongHUD-D4`、`洪哥暗黑4助手` 名称以及 `brand/` 目录下的全部 Logo、图标和视觉资产归原作者所有。未经书面授权，任何第三方修改版或非官方分发包不得使用或冒用上述名称与图标，避免误导用户以为其来自官方。

### 3. 工作原理与免责声明
- 本软件仅通过 Windows 画面捕获读取屏幕图像，装备词条 OCR 在本机离线执行，仅在导入公开配装时联网；不读取游戏内存，不注入游戏进程，不模拟键鼠自动操作。
- 本项目为玩家自制的独立第三方工具，与暴雪娱乐（Blizzard Entertainment）及暗黑核（d2core）无任何隶属、赞助或合作关系。请用户自行评估并遵守相关游戏服务协议。

### 4. 第三方组件与资源

- **调谐棱柱**图标取自《暗黑破坏神 IV》客户端图集 `2DInventory_Tuning_Stone`。配方、词缀与图标来源见[核验说明](docs/prisms.md)，相关权利归各自权利人所有。
- **PaddlePaddle PP-OCRv6 tiny 模型与字典**：位于 `data/assets/ocr/`，遵循 Apache-2.0 协议（见 `data/assets/ocr/LICENSE-APACHE`）。
- **ONNX Runtime**：发布包内附带其许可证与第三方声明（见 `licenses/`）。
- **Microsoft WebView2 / Visual C++ 运行库**：版权归 Microsoft Corporation 所有。
- **蠕虫候选点与地形特征**使用 S16 第三方地图数据，原资料标注来源为 [Helltides](https://helltides.com/)。第三方数据权利归各自权利人所有。
- **游戏资源与公开配装数据**来自《暗黑破坏神 IV》客户端（含图像和字体子集）、暴雪官网与暗黑核（d2core）公开页面。面板资源出处见 data/panel-index.json，版权归各自权利人所有。

---

## English Notice

### 1. Source-Available License & No Unauthorized Commercial Distribution
Original source code in this repository is licensed under the **PolyForm Noncommercial License 1.0.0** (see `LICENSE` for the full text):
- Individual users are welcome to download, use, build from source, study, modify, and **share for free** for noncommercial purposes, provided original copyright and license notices are retained.
- **Any commercial use or paid distribution without prior written permission from the author is prohibited**, including but not limited to reselling official or rebuilt packages on marketplaces, repackaging/rebranding for sale, or bundling in paid groups/subscriptions.
- Official free releases are distributed exclusively via the Microsoft Store, GitHub Releases and `https://honghud.app`.
- For commercial licensing or partnership inquiries, please contact the author for written permission.

### 2. Brand & Trademark Rights
The names `HongHUD`, `HongHUD-D4`, `洪哥暗黑4助手`, and all logos/icons in `brand/` belong to the author. Unofficial forks or third-party redistributions may not use these names or marks in a way that implies official endorsement.

### 3. Transparency & Disclaimer
- HongHUD-D4 uses Windows screen capture and local on-device OCR for gear affixes, with network access only when importing public builds. It does not read game memory, inject into game processes, or automate keyboard/mouse inputs.
- This is an independent community project and is not affiliated with, endorsed by, or sponsored by Blizzard Entertainment or d2core. Users are responsible for complying with the applicable game terms of service.

### 4. Third-Party Notices
- **PaddlePaddle PP-OCRv6 tiny**: `data/assets/ocr/`, licensed under Apache-2.0 (`data/assets/ocr/LICENSE-APACHE`).
- **ONNX Runtime**: bundled in release archives with its `LICENSE` and `ThirdPartyNotices.txt` under `licenses/`.
- **Microsoft WebView2 / Visual C++ Redistributable**: Copyright Microsoft Corporation.
- **Hellwyrm candidate locations and terrain features** use third-party S16 map data. The source credits [Helltides](https://helltides.com/). Third-party rights remain with their respective holders.
- **Game assets and public build data** come from the Diablo IV client (including artwork and font subsets), Blizzard's website and public d2core planner pages. See data/panel-index.json for panel asset provenance. All rights remain with their respective owners.
