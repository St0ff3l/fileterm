## FileTerm 2.3.4-beta.22

FileTerm 2.3.4-beta.22 新增 Windows RDP 键盘独占处理、清晰的下载选项和按平台区分的标签页快捷键。

**下载地址**

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                                   |
| ------- | --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.4-beta.22` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.22/apps/tauri/web/README.md)                                   |

**安装指南**

[![简体中文安装指南](https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md)

### 2.3.4-beta.22 更新重点

- **Windows 远程桌面与快捷键**：RDP 标签页聚焦时独占键盘输入；Windows 使用 ALT+1 至 ALT+8 切换对应标签页，ALT+9 跳到最后一页。macOS 和 Linux 保留各自的数字标签快捷键。
- **文件下载**：新增“下载到当前本地文件夹”，直接保存到左侧当前打开的本地文件夹并跳过同名文件；“下载...”继续用于选择目标位置。
- **浅色主题**：提高浅色界面的文字和终端配色可读性，并调整默认侧栏宽度。

### 本版本包含的主要 PR 和问题修复

- [PR #445](https://github.com/St0ff3l/fileterm/pull/445)：改进浅色主题、Windows RDP 键盘处理、标签快捷键和文件下载体验。
- [Issue #447](https://github.com/St0ff3l/fileterm/issues/447)：Windows RDP 按键独占使用。
- [Issue #446](https://github.com/St0ff3l/fileterm/issues/446)：调整切换标签页的快捷键。
- [Issue #443](https://github.com/St0ff3l/fileterm/issues/443)：改进文件下载逻辑并提供选择下载位置的功能。

完整变更记录请查看 [v2.3.4-beta.21 与 v2.3.4-beta.22 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.21...v2.3.4-beta.22)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.4-beta.22

FileTerm 2.3.4-beta.22 adds focused Windows RDP keyboard input, clearer download options, and platform-specific tab shortcuts.

**Downloads**

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                                 |
| -------- | -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.22/FileTerm-2.3.4-beta.22-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.4-beta.22` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.22/apps/tauri/web/README.md)                              |

**Installation guides**

[![English Installation Guide](https://img.shields.io/badge/English-Installation_Guide-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md)

### 2.3.4-beta.22 Highlights

- **Windows remote desktop and shortcuts**: Focused RDP tabs exclusively handle keyboard input. Windows uses ALT+1 through ALT+8 to select tabs and ALT+9 to select the last tab. macOS and Linux keep their platform-specific number shortcuts.
- **File downloads**: “Download to Current Local Folder” saves directly to the local folder open in the left pane and skips files with the same name. “Download...” remains available for choosing a destination.
- **Light theme**: Improves text and terminal color readability in the light interface and adjusts the default sidebar width.

### Main PRs and issues

- [PR #445](https://github.com/St0ff3l/fileterm/pull/445): Improves the light theme, Windows RDP keyboard handling, tab shortcuts, and file downloads.
- [Issue #447](https://github.com/St0ff3l/fileterm/issues/447): Exclusive keyboard input for Windows RDP.
- [Issue #446](https://github.com/St0ff3l/fileterm/issues/446): Changes tab switching shortcuts.
- [Issue #443](https://github.com/St0ff3l/fileterm/issues/443): Improves file downloads and adds destination selection.

See the [comparison between v2.3.4-beta.21 and v2.3.4-beta.22](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.21...v2.3.4-beta.22) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
