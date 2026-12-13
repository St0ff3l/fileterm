## FileTerm 2.3.4

FileTerm 2.3.4 正式版带来多服务器管理、RDP/VNC 远程桌面和 Docker Web，并改进 SSH、文件传输和桌面界面。

**下载地址**

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                     |
| ------- | --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-macos-x64.dmg)                                           |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-windows-arm64-setup.exe)                                  |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-windows-arm64-portable.exe)（需安装 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-arm64.deb)                                            |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-arm64.rpm)                                            |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-arm64.AppImage)                                  |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-arm64.pkg.tar.zst)                            |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.4` / `latest` / `beta` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.4/apps/tauri/web/README.md) |

**安装指南**

[![简体中文安装指南](https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md)

### 2.3.4 更新重点

- **多服务器管理**。在独立工作区筛选服务器，查看拓扑和运行指标，并批量执行命令模板和查看各主机结果。
- **远程桌面**。新增 RDP 与 VNC 会话，支持调整缩放和画质。RDP 支持剪贴板、音频与共享文件夹，修复了全屏切换时的鼠标按键状态。
- **Docker Web**。通过浏览器访问工作区。Docker Hub 和 GHCR 都提供同时支持 Linux AMD64 和 ARM64 的固定版本镜像，正式版同步更新 `latest` 和 `beta`。
- **SSH 与文件传输**。新增独立隧道、SSH 选路和 TOTP 自动填写，修复 macOS SSH 监控与首条命令，并改善 SFTP 下载、FTP 兼容性和传输恢复。
- **桌面界面**。改进小屏窗口和亮色主题，支持调节界面字号，并在 Windows 便携版升级后保留 MCP 配置路径。

### 本版本包含的主要 PR 和问题修复

- [PR #402](https://github.com/St0ff3l/fileterm/pull/402) 新增多服务器管理工作区。
- [PR #421](https://github.com/St0ff3l/fileterm/pull/421) 新增 Docker Web 浏览器入口。
- [PR #432](https://github.com/St0ff3l/fileterm/pull/432) 为 Docker 镜像加入稳定与预发布频道。
- [PR #435](https://github.com/St0ff3l/fileterm/pull/435) 新增 RDP 和 VNC 远程桌面。
- [PR #457](https://github.com/St0ff3l/fileterm/pull/457) 修复 macOS SSH 监控和首条命令。
- [PR #458](https://github.com/St0ff3l/fileterm/pull/458) 保留 Windows 便携版升级时的 MCP 路径。
- [PR #460](https://github.com/St0ff3l/fileterm/pull/460) 提亮默认亮色主题的选中标签底色。

完整变更记录请查看 [v2.3.3 与 v2.3.4 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.3...v2.3.4)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.4

FileTerm 2.3.4 is a stable release that adds multi-server management, RDP/VNC remote desktop, and Docker Web, with improvements to SSH, file transfers, and the desktop interface.

**Downloads**

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                        |
| -------- | -------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-macos-x64.dmg)                                                |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-windows-arm64-setup.exe)                                          |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-windows-arm64-portable.exe) (requires WebView2 Runtime)        |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-arm64.deb)                                                    |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-arm64.rpm)                                                    |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-arm64.AppImage)                                          |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4/FileTerm-2.3.4-linux-arm64.pkg.tar.zst)                                    |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.4` / `latest` / `beta` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.4/apps/tauri/web/README.md) |

**Installation guides**

[![English Installation Guide](https://img.shields.io/badge/English-Installation_Guide-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md)

### Highlights

- **Multi-server management.** Filter servers in a dedicated workspace, inspect topology and live metrics, and run command templates in batches with per-host results.
- **Remote desktop.** Open RDP and VNC sessions and adjust scaling and image quality. RDP supports clipboard, audio, and shared folders, with a fix for mouse button state when entering or leaving full screen.
- **Docker Web.** Access the workspace from a browser. Docker Hub and GHCR both provide a pinned image for Linux AMD64 and ARM64. This stable release updates `latest` and `beta`.
- **SSH and file transfers.** Use standalone tunnels, SSH route selection, and TOTP autofill. This release restores macOS SSH monitoring, fixes the first-command issue, and improves SFTP downloads, FTP compatibility, and transfer resumption.
- **Desktop interface.** Improved small-window layouts and the light theme, adjustable interface font size, and MCP paths preserved across Windows portable upgrades.

### Main PRs and issues

- [PR #402](https://github.com/St0ff3l/fileterm/pull/402) Add the multi-server management workspace.
- [PR #421](https://github.com/St0ff3l/fileterm/pull/421) Add the Docker Web browser interface.
- [PR #432](https://github.com/St0ff3l/fileterm/pull/432) Add stable and prerelease Docker image channels.
- [PR #435](https://github.com/St0ff3l/fileterm/pull/435) Add RDP and VNC remote desktop.
- [PR #457](https://github.com/St0ff3l/fileterm/pull/457) Restore macOS SSH monitoring and fix the first command.
- [PR #458](https://github.com/St0ff3l/fileterm/pull/458) Preserve MCP paths across Windows portable upgrades.
- [PR #460](https://github.com/St0ff3l/fileterm/pull/460) Lighten the selected tab in the default light theme.

See the [comparison between v2.3.3 and v2.3.4](https://github.com/St0ff3l/fileterm/compare/v2.3.3...v2.3.4) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
