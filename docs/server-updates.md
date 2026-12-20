# Windows 便携版更新

便携版通过 HTTPS 获取签名清单。点击「更新并重启」后，客户端使用内置 RSA 公钥验证签名，下载对应的 ZIP 并核对文件大小和 SHA-256。验证通过后才解压并切换版本。商店版通过 Microsoft Store 更新。

遇到 HTTP 429 时请暂停重试，按服务端提示稍后继续。下载支持断点续传。如需手动更新，请从 [GitHub Releases](https://github.com/HongHUD/HongHUD-D4/releases) 下载并核对校验文件。请勿跳过签名或哈希检查。

## 发布

仅从已合入主线的提交创建[带注释的版本标签](release-highlights.md)，注释正文用作发版公告。推送稳定版标签（例如 `v1.2.3`）后，先检查构建结果、标签指向和发布说明，再审批发布环境。手动构建仅生成测试产物。

公钥通过仓库变量 `UPDATE_PUBLIC_KEY` 注入客户端，私钥只通过受保护环境的 `UPDATE_PRIVATE_KEY` 提供给签名步骤。不要向仓库提交私钥或生产配置。轮换密钥时需要先用旧密钥签发过渡版本。

## 自建更新源

在构建时使用 `HONGHUD_UPDATE_BASE` 指定自己的 HTTPS 地址，例如 `https://updates.example.org/updates`，并配置独立的签名密钥。服务应支持以下只读路径。

| 相对路径 | 响应 |
| --- | --- |
| `latest.json` | 经签名的稳定版清单 |
| `packages/<sha256>.zip` | 对应的完整文件或单段 HTTP Range 响应 |

先验证签名、版本、大小与摘要，待 ZIP 就绪后再原子替换清单。为清单和下载分别设置请求频率、并发与流量预算，限制进程资源，并配置用量告警。
