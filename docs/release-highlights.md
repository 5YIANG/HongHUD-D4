# 用带注释的 Tag 发布 Windows 便携版

版本号取自 Tag 名，面向玩家的公告取自同一个 Tag 的完整注释。每次发版只推送一个 Tag，无需提交版本号或修改本文。商店 MSIX 继续使用独立的构建流程。

## 先试构建

在 GitHub Actions 中选择「Release HongHUD-D4」，从 main 手动运行，输入计划使用的版本号。手动运行只生成测试包，不创建 Tag、签名更新清单或发布 Release。下载并解压 `unsigned-windows-x64` 后检查程序版本、启动和更新流程。

## 确认发布后推送 Tag

先在本机 `.local/release-notes.md` 写好 UTF-8 Markdown 公告。首行可以直接写标题，正文列出玩家能看到的变化、使用方式及兼容性提醒。公告会公开显示，请勿写入个人信息、调试记录或密钥。

以下 PowerShell 示例使用 `v1.2.3`。替换为本次版本，确认提交与验收过的版本一致后，再执行打标和推送命令。

```powershell
git fetch origin
git log -1 --oneline origin/main
$tag = 'v1.2.3'
git tag -a $tag origin/main --cleanup=verbatim -F .local/release-notes.md
git show --no-patch $tag
```

`--cleanup=verbatim` 保留以 `#` 开头的 Markdown 标题。检查 Tag 指向和公告无误后，只推送本次标签。

```powershell
git push origin "refs/tags/$tag"
```

## CI 校验与发布

- Tag 必须带非空注释，且直接指向已合入 `origin/main` 的提交。支持带签名的 Tag，签名块不写入公告。构建或审批期间若 Tag 发生变动，发布任务会停止。
- 稳定版使用 `v主版本.次版本.修订号`，三个数字均在 0 到 65535 之间。带 SemVer 预发布后缀或构建信息的版本（例如 `v1.2.3-rc.1`）标记为预发布，不生成稳定更新清单。
- CI 只在临时工作区同步两个 Cargo 包及锁文件中的本项目版本和 Windows 版本资源。Cargo 和文件版本字符串去掉开头的 `v`，Windows 数字版本使用四段数字，末段为 0。应用内显示版本和 ZIP 文件名保留完整 Tag。
- 构建和测试完成后，按 [Windows 便携版更新](server-updates.md) 检查产物和审批发布环境。稳定版沿用签名清单和原有密钥配置。GitHub Release 保留安装说明、英文摘要和自动变更记录。公告不会放入玩家 ZIP。

## 本地检查

在仓库根目录运行 `node --test test/integration/release-tag.test.cjs`。测试使用临时 Git 仓库，不向远端写入 Tag。不要在开发工作区直接运行 `scripts/release/prepare-release.cjs`，该脚本会改写构建输入。
