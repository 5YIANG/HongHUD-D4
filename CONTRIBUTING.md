# 参与 HongHUD-D4

可以从修正文档、补充回归测试或修复一个可复现的问题开始。较大的功能和架构改动建议先开 Issue 讨论范围。涉及未公开的安全问题时，请勿在公开 Issue 或 PR 中贴出凭据、敏感日志或可被滥用的细节。

## 从 Fork 提交第一个 PR

1. 登录 GitHub，打开 [HongHUD-D4](https://github.com/HongHUD/HongHUD-D4)，点击 **Fork** 创建个人副本。无需组织邀请、上游写权限或任何发布密钥。
2. 在 PowerShell 中将下面的用户名替换为自己的 GitHub 用户名。首次克隆时运行以下命令。

   ```powershell
   git clone https://github.com/YOUR_USERNAME/HongHUD-D4.git
   cd HongHUD-D4
   git remote add upstream https://github.com/HongHUD/HongHUD-D4.git
   ```

3. 每次开始新改动前，确认工作区干净，从上游主线创建分支。示例中的 `origin` 指个人副本，`upstream` 指本仓库。

   ```powershell
   git status --short
   git fetch upstream
   git switch --no-track -c fix/tooltip-position upstream/main
   ```

4. 完成改动和验证后，按需暂存文件，检查差异并推送到个人副本。

   ```powershell
   git add -p
   # 新文件请用 git add -- 文件路径 单独添加
   git diff --cached --check
   git diff --cached
   git commit -m "修正窗口模式下的提示框位置"
   git push -u origin HEAD
   ```

5. 在 GitHub 点击 **Compare & pull request**，确认目标为 `HongHUD/HongHUD-D4:main`。一个 PR 聚焦一个问题。按模板填写验证结果、风险和兼容性说明。提交前请阅读下方的[贡献权利转让条款](#贡献权利转让)。继续修改时推送到同一分支即可。

## 如何验证

文档改动请检查链接、命令和预览。代码改动请在 Windows x64 上使用 Node.js 22 或更新的 LTS、稳定版 Rust 和 Windows 资源编译器。MSVC 用户可在安装了 Windows SDK 的开发者 PowerShell 中运行。完整打包步骤见 [README](README.md#构建与复测)。

在仓库根目录按改动范围运行以下检查。桌面更新测试还需要 PowerShell 7 和 Windows PowerShell。

```powershell
$tests = Get-ChildItem test -Recurse -File -Filter '*.test.cjs'
node --test $tests.FullName
cargo test --locked --manifest-path src/desktop/Cargo.toml
cargo check --locked --tests --manifest-path src/overlay/Cargo.toml
cargo test --locked --manifest-path src/overlay/Cargo.toml --bin HongHUD-Overlay -- matcher::tests
```

涉及识别时，请补充能复现问题的样本或测试，说明分辨率、缩放、窗口模式和预期高亮位置。截图仅保留必要区域，遮盖角色名、聊天和账号信息。请勿提交完整诊断日志、用户配置、密钥、安装包或构建目录。无法运行的测试请注明原因。

## 审查与发布

- 正式 PR 由 @hongge-ai 负责审查。草稿可用于讨论。每次新增提交后重新检查最新差异，等待负责人明确同意该版本，再由维护者使用 **Squash and merge**。不得直接推送主线或启用自动合并。
- 自动检查覆盖桌面测试、悬浮层编译与匹配测试，以及新增依赖的已知漏洞。实机画面和完整 OCR 验证仍需单独进行。检查通过不代表已获合并许可。
- 外部 PR 可能需要维护者先批准运行工作流。批准前应检查工作流、构建脚本、依赖和测试的改动。请勿在有生产凭据的机器上运行不受信任的代码。
- 构建与测试使用 GitHub 托管的临时运行器和只读仓库权限。不得引入生产环境、签名密钥、自托管运行器或发布操作，也不得在高权限工作流中执行外部 PR 代码。

## 贡献权利转让

**提交 PR 即表示你已阅读并同意[《贡献权利转让协议》v1.1](CONTRIBUTION-AGREEMENT.md)，将本人原创贡献的全部可转让著作财产权无偿转让给项目原作者，原作者可商用、闭源发行、许可和转让。你保留署名权。** 公众使用条件见 [LICENSE](LICENSE)，第三方声明见 [NOTICE.md](NOTICE.md)。

- **个人贡献**　使用本人账号提交 PR 即可，无需另行勾选或留言确认。协议也涵盖你随后主动追加到同一 PR 的原创内容。如不同意或不确定权属，请勿提交 PR，可通过 Issue 参与讨论。
- **多人或职务贡献**　列出共同作者及第三方内容的来源和许可。其他权利人的部分须另有书面转让或授权依据，请通过非公开渠道提供证明。不要在公开 PR 中上传内部文件或个人证件。
- **维护者审核**　合并前核对提交账号、提交时适用的协议版本、最终差异及权属。在主分支公布 v1.1 前提交的 PR 仍按提交时的协议核对确认记录（参见 [v1.0](https://github.com/HongHUD/HongHUD-D4/blob/a2afcc5c11a116835f611f0c08df0a405efc8365/CONTRIBUTION-AGREEMENT.md)）。缺少所需确认或书面授权、权属不清时，暂不合并。
