# 手动同步夸克网盘

只在 Windows 本机运行。无需常驻、定时任务、GitHub Secrets 或网盘 CI。发布新版本后，等待 GitHub Release 正式公开，再双击 `scripts\release\Sync-Quark.cmd`，或在仓库根目录运行以下命令。

```powershell
node scripts/release/sync-quark.cjs --check
node scripts/release/sync-quark.cjs
```

第一条仅核验，第二条上传缺少的文件并检查官网原分享链接。两条命令均只运行一次。需要看输出时可使用双击入口，结束后按任意键关闭窗口。

## 离线测试

在仓库根目录运行 `node --test test/integration/quark.test.cjs`。测试不需要夸克授权，也不会上传文件。

## 本机准备

使用 Node.js 24 和 Windows 自带的 curl.exe。把[夸克官方 1.0.20 安装包](https://pdds.quark.cn/download/stfile/uu66xuuuuuvyuw8wx/quarkclouddrive-1.0.20.zip)解压到 `%LOCALAPPDATA%\HongHUD-Release\Quark-1.0.20`。原始 ZIP 的 SHA-256 为 `4E57E4328C80CF539CAF518D6E773B4EFEE4A096F9822BF46ACD0201762CFC24`。脚本会核对 CLI 主文件的哈希。使用本机 Codex 的夸克授权。首次使用或授权失效时执行 `node scripts/release/sync-quark.cjs --login` 在浏览器授权。授权数据留在本机，勿提交到仓库。

如需独立使用，把 `Sync-Quark.cmd` 与 `sync-quark.cjs` 一起复制到 `%LOCALAPPDATA%\HongHUD-Release`，无需保留仓库工作区。两个脚本应一起更新。

## 同步规则

- 下载最新正式版的 latest.json，验证桌面更新签名后，按清单中的稳定版本号下载 ZIP 和 .sha256。不会运行安装包。
- 仅向与官网原分享匹配的「洪哥暗黑4助手-HongHUD」目录上传。检测到同名目录、文件大小冲突或验签失败则停止。
- 跳过同名同大小文件，保留旧版本。部分上传失败后可重新运行。不要同时启动多个实例。
- 完成时核对分享目录的文件名和大小，不会再次下载网盘文件。临时下载目录在脚本结束时清理。
