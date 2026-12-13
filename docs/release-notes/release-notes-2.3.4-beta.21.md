## FileTerm 2.3.4-beta.21

FileTerm 2.3.4-beta.21 改进小屏幕窗口下的表单、连接确认弹窗和导航布局，保持界面字号并让长内容可滚动。

**下载地址**

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                                   |
| ------- | --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.4-beta.21` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.21/apps/tauri/web/README.md)                                   |

**安装指南**

[![简体中文安装指南](https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md)

### 2.3.4-beta.21 更新重点

- **小屏幕适配**：修复连接表单、SSH 登录和主机公钥确认窗口中的字段标题受挤压问题；纵向内容可在窗口内滚动。
- **导航与页面布局**：窗口高度较小时，首页导航也可以滚动访问；界面保留原字号，不会因窗口变小而整体缩小。
- **回归覆盖**：补充小屏尺寸下对设置、终端、编辑器、文件传输、独立页面和连接弹窗的浏览器检查。

### 本版本包含的主要 PR 和问题修复

- [PR #444](https://github.com/St0ff3l/fileterm/pull/444)：改进小屏幕布局并增加多页面回归检查。

完整变更记录请查看 [v2.3.4-beta.20 与 v2.3.4-beta.21 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.20...v2.3.4-beta.21)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.4-beta.21

FileTerm 2.3.4-beta.21 improves forms, connection confirmation dialogs, and navigation in small windows while keeping the interface type size and making long content scrollable.

**Downloads**

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                                 |
| -------- | -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.21/FileTerm-2.3.4-beta.21-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.4-beta.21` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.21/apps/tauri/web/README.md)                              |

**Installation guides**

[![English Installation Guide](https://img.shields.io/badge/English-Installation_Guide-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md)

### 2.3.4-beta.21 Highlights

- **Small-screen layout**: Prevents field labels from being compressed in connection forms, SSH login, and host key confirmation dialogs; long content scrolls within the window.
- **Navigation and pages**: The home navigation remains reachable in short windows. The interface keeps its type size instead of shrinking with the window.
- **Regression coverage**: Adds small-screen browser checks for settings, terminal, editor, file transfer, standalone pages, and connection dialogs.

### Main PRs and issues

- [PR #444](https://github.com/St0ff3l/fileterm/pull/444): Improves small-screen layouts and adds multi-page regression checks.

See the [comparison between v2.3.4-beta.20 and v2.3.4-beta.21](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.20...v2.3.4-beta.21) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
