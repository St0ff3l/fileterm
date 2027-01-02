## FileTerm 2.3.6-beta.6

本测试版汇集 GPUI 和 Tauri 桌面端的功能与稳定性改进，并为 GPUI 准备独立安装包。

**下载地址** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md"><img align="texttop" width="93" height="19" alt="简体中文安装指南" src="https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=plastic&labelColor=555" /></a>

| 平台    | 类型                        | Tauri                                                                                                                                                                                                                                                                                | GPUI   |
| ------- | --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------ |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-macos-x64.dmg)                                           | 待发布 |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-windows-arm64-setup.exe)                                  | 待发布 |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-windows-arm64-portable.exe)（需安装 WebView2 Runtime） | 待发布 |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-arm64.deb)                                            | 待发布 |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-arm64.rpm)                                            | 待发布 |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-arm64.AppImage)                                  | 待发布 |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-arm64.pkg.tar.zst)                            | 待发布 |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.6-beta.6` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.6-beta.6/apps/tauri/web/README.md)                                   | —      |

### 2.3.6-beta.6 更新重点

- **GPUI 桌面端**：提供独立的安装身份和数据目录；GPUI 仍处于测试阶段，部分功能和平台行为可能与 Tauri 不同。
- **连接与工作区**：改进设置保存、终端补全、代理和隧道等操作的状态处理。
- **数据与更新**：两个桌面端使用独立数据目录；Arch 用户从本版起可在应用内更新各自的 Pacman 包。确认后需系统授权，安装成功后自动重启。

### 本版本包含的主要 PR 和问题修复

- [GPUI 与 Tauri 桌面端改进及打包准备 (#508)](https://github.com/St0ff3l/fileterm/pull/508)。

完整变更记录请查看 [v2.3.6-beta.5 与 v2.3.6-beta.6 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.6-beta.5...v2.3.6-beta.6)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.6-beta.6

This beta brings GPUI and Tauri desktop improvements together and prepares separate GPUI packages.

**Downloads** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md"><img align="texttop" width="165" height="19" alt="English Installation Guide" src="https://img.shields.io/badge/English-Installation_Guide-0969DA?style=plastic&labelColor=555" /></a>

| Platform | Type                       | Tauri                                                                                                                                                                                                                                                                                 | GPUI         |
| -------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------ |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-macos-x64.dmg)                                         | Not released |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-windows-arm64-setup.exe)                                   | Not released |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-windows-arm64-portable.exe) (requires WebView2 Runtime) | Not released |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-arm64.deb)                                             | Not released |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-arm64.rpm)                                             | Not released |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-arm64.AppImage)                                   | Not released |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.6/FileTerm-2.3.6-beta.6-linux-arm64.pkg.tar.zst)                             | Not released |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.6-beta.6` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.6-beta.6/apps/tauri/web/README.md)                            | —            |

### Highlights

- **GPUI desktop**: Uses a separate installation identity and data directory. GPUI remains experimental, and some features and platform behavior may differ from Tauri.
- **Connections and workspace**: Improves state handling for saved settings, terminal completion, proxies, and tunnels.
- **Data and updates**: The two desktop apps use separate data directories. Starting with this beta, each Arch build can update its own Pacman package in the app. Installation requires system authorization and restarts the app on success.

### Main PRs and issues

- [GPUI and Tauri desktop improvements and packaging preparation (#508)](https://github.com/St0ff3l/fileterm/pull/508).

See the [comparison between v2.3.6-beta.5 and v2.3.6-beta.6](https://github.com/St0ff3l/fileterm/compare/v2.3.6-beta.5...v2.3.6-beta.6) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
