## FileTerm 2.3.4-beta.17

FileTerm 2.3.4-beta.17 新增无需打开终端即可独立运行的 SSH 端口转发。

**下载地址**

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                                   |
| ------- | --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-macos-x64.dmg)                                      |
| Windows | Installer                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-windows-arm64-setup.exe)                                |
| Windows | Portable                    | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.4-beta.17` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.17/apps/tauri/web/README.md)                                   |

**安装指南**

[![简体中文安装指南](https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md)

### 2.3.4-beta.17 更新重点

- **独立 SSH 隧道**：为 SSH 隧道选择已保存的 SSH 连接后，可直接启动端口转发，无需打开终端标签页。关闭终端会话不会停止独立运行的隧道。
- **应用启动时自动启动**：可选择让已关联的隧道在 FileTerm 启动时自动连接。遇到主机密钥验证或 MFA 等需要人工输入的认证时，请从隧道列表手动启动。
- **运行状态与错误**：隧道列表显示运行状态和启动失败原因。原有的“随连接启动”仍控制隧道是否在 SSH 终端会话连接时启动。

### 本版本包含的主要 PR 和问题修复

- [Issue #428](https://github.com/St0ff3l/fileterm/issues/428)：支持 SSH 隧道脱离终端会话独立运行和应用启动时自动启动。

完整变更记录请查看 [v2.3.4-beta.16 与 v2.3.4-beta.17 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.16...v2.3.4-beta.17)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.4-beta.17

FileTerm 2.3.4-beta.17 adds standalone SSH port forwarding that runs without opening a terminal session.

**Downloads**

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                                 |
| -------- | -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.17/FileTerm-2.3.4-beta.17-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.4-beta.17` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.17/apps/tauri/web/README.md)                              |

**Installation guides**

[![English Installation Guide](https://img.shields.io/badge/English-Installation_Guide-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md)

### Highlights

- **Standalone SSH tunnels**: Select a saved SSH connection and start port forwarding without opening a terminal tab. Closing a terminal session does not stop an independently running tunnel.
- **Start with FileTerm**: Choose whether an associated tunnel starts automatically when FileTerm launches. If authentication needs a host-key decision or MFA input, start that tunnel manually from the tunnel list.
- **Status and errors**: The tunnel list shows its current state and startup failure details. The existing “start on connect” option still controls tunnels started with an SSH terminal session.

### Main PRs and issues

- [Issue #428](https://github.com/St0ff3l/fileterm/issues/428): Adds SSH tunnels that run independently of terminal sessions and can start with FileTerm.

See the [comparison between v2.3.4-beta.16 and v2.3.4-beta.17](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.16...v2.3.4-beta.17) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
