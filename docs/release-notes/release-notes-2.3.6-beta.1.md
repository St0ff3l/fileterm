## FileTerm 2.3.6-beta.1

FileTerm 2.3.6-beta.1 支持从 Teleport 助手打开临时 SSH 终端，并修复主题导航高亮。

**下载地址** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md"><img align="texttop" width="93" height="19" alt="简体中文安装指南" src="https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=plastic&labelColor=555" /></a>

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                               |
| ------- | --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.6-beta.1` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.6-beta.1/apps/tauri/web/README.md)                                 |

### 2.3.6-beta.1 更新重点

- Teleport 助手可通过 CLI 请求打开临时 SSH 终端。需要在 FileTerm 确认目标，连接不会保存。支持托管空密码和手动输入密码。取消认证时关闭临时标签。具体配置见 [CLI 文档](https://github.com/St0ff3l/fileterm/blob/main/docs/fileterm-cli.md)。
- 临时终端不提供 SFTP、后台会话或外部 Agent 控制。会话票据可能出现在进程参数及助手日志中，分享日志前请脱敏。
- 修复主题预设和自定义主题中的导航与工具栏高亮颜色。
- 增加 Microsoft Store 打包与发布流程。首次上架仍待完成。

### 本版本包含的主要 PR 和问题修复

- [Teleport 临时 SSH 终端 (#479)](https://github.com/St0ff3l/fileterm/pull/479)，关联 [Issue #478](https://github.com/St0ff3l/fileterm/issues/478)
- [主题高亮修复 (#477)](https://github.com/St0ff3l/fileterm/pull/477)
- [Microsoft Store 打包 (#475)](https://github.com/St0ff3l/fileterm/pull/475)
- [WinGet Fork 同步 (#474)](https://github.com/St0ff3l/fileterm/pull/474)

完整变更记录请查看 [v2.3.5 与 v2.3.6-beta.1 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.5...v2.3.6-beta.1)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.6-beta.1

FileTerm 2.3.6-beta.1 supports temporary SSH terminals from the Teleport assistant and fixes theme navigation highlights.

**Downloads** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md"><img align="texttop" width="165" height="19" alt="English Installation Guide" src="https://img.shields.io/badge/English-Installation_Guide-0969DA?style=plastic&labelColor=555" /></a>

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                             |
| -------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.1/FileTerm-2.3.6-beta.1-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.6-beta.1` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.6-beta.1/apps/tauri/web/README.md)                            |

### 2.3.6-beta.1 Highlights

- The Teleport assistant can request a temporary SSH terminal through the CLI. Confirm the target in FileTerm. The connection is not saved. Managed empty-password and manual password login are supported. Cancelling authentication closes the temporary tab. See the [CLI guide](https://github.com/St0ff3l/fileterm/blob/main/docs/fileterm-cli.md) for setup.
- Temporary terminals do not offer SFTP, background sessions or external agent control. Session tickets may appear in process arguments and assistant logs. Redact them before sharing logs.
- Fixed navigation and toolbar highlight colors in theme presets and custom themes.
- Added Microsoft Store packaging and release automation. The first Store submission remains pending.

### Main PRs and issues

- [Teleport temporary SSH terminals (#479)](https://github.com/St0ff3l/fileterm/pull/479), related to [Issue #478](https://github.com/St0ff3l/fileterm/issues/478)
- [Theme highlight fix (#477)](https://github.com/St0ff3l/fileterm/pull/477)
- [Microsoft Store packaging (#475)](https://github.com/St0ff3l/fileterm/pull/475)
- [WinGet fork synchronization (#474)](https://github.com/St0ff3l/fileterm/pull/474)

See the [comparison between v2.3.5 and v2.3.6-beta.1](https://github.com/St0ff3l/fileterm/compare/v2.3.5...v2.3.6-beta.1) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
