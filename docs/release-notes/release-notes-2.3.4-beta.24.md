## FileTerm 2.3.4-beta.24

FileTerm 2.3.4-beta.24 修复 RDP 全屏切换后的鼠标输入异常，并改进远程文件预览与下载操作。

**下载地址**

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                                   |
| ------- | --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.4-beta.24` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.24/apps/tauri/web/README.md)                                   |

**安装指南**

[![简体中文安装指南](https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md)

### 2.3.4-beta.24 更新重点

- **RDP 全屏鼠标**：进入或退出全屏时释放远程鼠标按键，鼠标移动不会把画布外的本地按压误传到远端。
- **远程文件预览与下载**：远程文本文件在内置编辑器中读取并保存到服务器。工具栏下载先选择本地目录，右键菜单在本地目录可见时仍可快速下载，并跳过同名文件。
- **文件菜单**：文件区的右键操作不再意外触发 WebView 重载，文件应用菜单和文本编辑菜单保持可用。

### 本版本包含的主要 PR 和问题修复

- [PR #452](https://github.com/St0ff3l/fileterm/pull/452)：修复 RDP 全屏切换后的鼠标输入，并改进远程文件预览与下载。
- [Issue #447](https://github.com/St0ff3l/fileterm/issues/447)：修复 RDP 全屏切换后远端鼠标左键状态残留。
- [Issue #451](https://github.com/St0ff3l/fileterm/issues/451)：明确远程文本文件的预览入口，降低误将文件下载到本地目录的风险。

完整变更记录请查看 [v2.3.4-beta.23 与 v2.3.4-beta.24 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.23...v2.3.4-beta.24)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.4-beta.24

FileTerm 2.3.4-beta.24 fixes mouse input after switching RDP fullscreen and improves remote file preview and download workflows.

**Downloads**

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                                 |
| -------- | -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.24/FileTerm-2.3.4-beta.24-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.4-beta.24` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.24/apps/tauri/web/README.md)                              |

**Installation guides**

[![English Installation Guide](https://img.shields.io/badge/English-Installation_Guide-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md)

### 2.3.4-beta.24 Highlights

- **RDP fullscreen mouse input**: Release remote mouse buttons when entering or leaving fullscreen. Mouse movement no longer forwards a local button press that began outside the remote canvas.
- **Remote file preview and downloads**: Read and save remote text files through the built-in editor. The toolbar asks for a local download folder. The context menu keeps a quick-download option while the local folder is visible and skips files with matching names.
- **File menus**: Right-clicking the file area no longer triggers an unintended WebView reload. File actions and text editing menus remain available.

### Main PRs and issues

- [PR #452](https://github.com/St0ff3l/fileterm/pull/452): Fixes RDP fullscreen mouse input and improves remote file preview and downloads.
- [Issue #447](https://github.com/St0ff3l/fileterm/issues/447): Fixes a stuck remote mouse button after switching RDP fullscreen.
- [Issue #451](https://github.com/St0ff3l/fileterm/issues/451): Clarifies remote text file preview and reduces accidental downloads to a local directory.

See the [comparison between v2.3.4-beta.23 and v2.3.4-beta.24](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.23...v2.3.4-beta.24) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
