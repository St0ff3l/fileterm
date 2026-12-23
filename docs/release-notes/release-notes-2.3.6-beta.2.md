## FileTerm 2.3.6-beta.2

本测试版改善 Linux 桌面兼容性、终端渲染和跨平台交互体验，并更新桌面下载线路。

**下载地址** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md"><img align="texttop" width="93" height="19" alt="简体中文安装指南" src="https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=plastic&labelColor=555" /></a>

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                               |
| ------- | --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.6-beta.2` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.6-beta.2/apps/tauri/web/README.md)                                 |

### 2.3.6-beta.2 更新重点

- 改善 Linux 窗口兼容性和 WebKitGTK 渲染表现，减少终端与侧栏的重复布局计算。
- 修复切换会话时终端闪烁，保留底部面板加载动效，并修复发布版动画时长。
- 支持经过校验的桌面更新下载线路和失败切换，调整下载线路界面。
- 修复 Linux 原生安装包重复桌面入口，改进 macOS 和 Linux 更新模式处理。

### 本版本包含的主要 PR 和问题修复

- [桌面兼容性和渲染改进 (#484)](https://github.com/St0ff3l/fileterm/pull/484)，关联 [Issue #483](https://github.com/St0ff3l/fileterm/issues/483)
- [桌面更新下载线路 (#482)](https://github.com/St0ff3l/fileterm/pull/482)

完整变更记录请查看 [v2.3.6-beta.1 与 v2.3.6-beta.2 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.6-beta.1...v2.3.6-beta.2)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.6-beta.2

This beta improves Linux desktop compatibility, terminal rendering, and cross-platform interactions, and updates desktop download routes.

**Downloads** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md"><img align="texttop" width="165" height="19" alt="English Installation Guide" src="https://img.shields.io/badge/English-Installation_Guide-0969DA?style=plastic&labelColor=555" /></a>

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                             |
| -------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.2/FileTerm-2.3.6-beta.2-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.6-beta.2` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.6-beta.2/apps/tauri/web/README.md)                            |

### 2.3.6-beta.2 Highlights

- Improve Linux window compatibility and WebKitGTK rendering, and reduce repeated terminal and sidebar layout work.
- Fix terminal flicker when switching sessions, retain the file panel loading animation, and correct animation durations in production builds.
- Support verified desktop update routes and download failover, with an updated route interface.
- Fix duplicate desktop entries in Linux native packages and improve update mode handling on macOS and Linux.

### Main PRs and issues

- [Desktop compatibility and rendering improvements (#484)](https://github.com/St0ff3l/fileterm/pull/484), related to [Issue #483](https://github.com/St0ff3l/fileterm/issues/483)
- [Desktop update routes (#482)](https://github.com/St0ff3l/fileterm/pull/482)

See the [comparison between v2.3.6-beta.1 and v2.3.6-beta.2](https://github.com/St0ff3l/fileterm/compare/v2.3.6-beta.1...v2.3.6-beta.2) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
