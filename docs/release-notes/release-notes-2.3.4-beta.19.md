## FileTerm 2.3.4-beta.19

FileTerm 2.3.4-beta.19 新增 RDP/VNC 远程桌面，并改进远程工作区、连接兼容性和托盘退出操作。

**下载地址**

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                                   |
| ------- | --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.4-beta.19` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.19/apps/tauri/web/README.md)                                   |

**安装指南**

[![简体中文安装指南](https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md)

### 2.3.4-beta.19 更新重点

- **RDP 与 VNC 远程桌面**：新增远程桌面连接、输入控制和会话工具栏，支持调节分辨率、缩放、画质与帧率；RDP 增加剪贴板、音频和共享文件夹重定向。
- **连接兼容性与画面稳定性**：改善 Linux/xrdp 的 TLS 登录协商和分辨率切换；VNC 在完整帧更新后再发布画面，减少逐行刷新的撕裂感。
- **主机工具与工作区**：增加可展开的主机工具侧栏，并改进工作区边缘布局和窗口尺寸调整。
- **托盘退出**：新增「强制退出 FileTerm」菜单项，绕过常规退出确认；仍会保存传输检查点并清理会话，未保存的内置文件编辑仍会单独提示。
- **SSH 兼容性**：改善网络设备 SSH 会话的兼容性。

### 本版本包含的主要 PR 和问题修复

- [PR #435](https://github.com/St0ff3l/fileterm/pull/435)：新增 RDP/VNC 远程桌面、主机工具侧栏与托盘强制退出，并修复桌面连接、安全协商、画面更新和分辨率切换问题。
- [PR #434](https://github.com/St0ff3l/fileterm/pull/434)：改善网络设备 SSH 兼容性。

完整变更记录请查看 [v2.3.4-beta.18 与 v2.3.4-beta.19 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.18...v2.3.4-beta.19)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.4-beta.19

FileTerm 2.3.4-beta.19 adds RDP/VNC remote desktops and improves the remote workspace, connection compatibility, and tray exit controls.

**Downloads**

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                                 |
| -------- | -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.19/FileTerm-2.3.4-beta.19-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.4-beta.19` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.19/apps/tauri/web/README.md)                              |

**Installation guides**

[![English Installation Guide](https://img.shields.io/badge/English-Installation_Guide-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md)

### 2.3.4-beta.19 Highlights

- **RDP and VNC remote desktops**: Add remote desktop connections, input controls, and a session toolbar with resolution, scaling, quality, and frame rate controls. RDP adds clipboard, audio, and shared-folder redirection.
- **Connection compatibility and display stability**: Improve TLS login negotiation and resolution changes with Linux/xrdp. VNC publishes frames after complete updates to reduce scanline tearing.
- **Host tools and workspace**: Add an expandable host tools sidebar and improve workspace edge layout and window resizing.
- **Tray exit**: Add a “Force Quit FileTerm” menu item that skips the standard quit confirmation while preserving transfer checkpoints and session cleanup. Unsaved built-in file edits still prompt separately.
- **SSH compatibility**: Improve SSH session compatibility with network devices.

### Main PRs and issues

- [PR #435](https://github.com/St0ff3l/fileterm/pull/435): Adds RDP/VNC remote desktops, the host tools sidebar, and tray force quit; fixes desktop connection, security negotiation, frame updates, and resolution changes.
- [PR #434](https://github.com/St0ff3l/fileterm/pull/434): Improves SSH compatibility with network devices.

See the [comparison between v2.3.4-beta.18 and v2.3.4-beta.19](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.18...v2.3.4-beta.19) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
