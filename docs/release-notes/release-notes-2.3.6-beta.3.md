## FileTerm 2.3.6-beta.3

本测试版改进连接备份恢复，增加终端回看和鼠标操作设置，并补充 Linux 窗口卡死诊断。

**下载地址** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md"><img align="texttop" width="93" height="19" alt="简体中文安装指南" src="https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=plastic&labelColor=555" /></a>

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                               |
| ------- | --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.6-beta.3` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.6-beta.3/apps/tauri/web/README.md)                                 |

### 2.3.6-beta.3 更新重点

- S3 和 WebDAV 备份支持恢复连接文件夹、嵌套结构、空文件夹和手动排序。旧备份按已保存的分组名恢复，无法补回未记录的空文件夹或完整层级。
- 终端支持设置回看行数、选中复制和右键粘贴。调小回看行数会立即丢弃较早内容，不限行数会增加内存占用。
- 右键粘贴开启时可使用 Shift + 右键打开菜单，网络设备的多行粘贴确认仍然生效。
- 备份包含连接凭据和密钥，使用会话安全中设置的密码加密。恢复前请确认目标和合并或覆盖模式。
- Linux 在「设置 → 外观与布局」新增渲染模式。默认由 WebKitGTK 自动选择，也可以试用共享内存或兼容模式。设置仅保存在本机，完全退出并重新启动后生效。
- Linux 新增窗口心跳和 WebKit 进程状态记录，方便排查 [#483](https://github.com/St0ff3l/fileterm/issues/483) 中的卡死现象。复测时可打开「设置 → 日志 → 性能与卡顿」查看详细记录。

### 本版本包含的主要 PR 和问题修复

- [连接备份、终端设置和 Linux 卡死诊断 (#488)](https://github.com/St0ff3l/fileterm/pull/488)，关联 [Issue #486](https://github.com/St0ff3l/fileterm/issues/486) 和 [Issue #481](https://github.com/St0ff3l/fileterm/issues/481)

完整变更记录请查看 [v2.3.6-beta.2 与 v2.3.6-beta.3 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.6-beta.2...v2.3.6-beta.3)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.6-beta.3

This beta improves connection backup restoration, adds terminal scrollback and mouse settings, and expands Linux diagnostics for unresponsive windows.

**Downloads** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md"><img align="texttop" width="165" height="19" alt="English Installation Guide" src="https://img.shields.io/badge/English-Installation_Guide-0969DA?style=plastic&labelColor=555" /></a>

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                             |
| -------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.3/FileTerm-2.3.6-beta.3-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.6-beta.3` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.6-beta.3/apps/tauri/web/README.md)                            |

### 2.3.6-beta.3 Highlights

- S3 and WebDAV backups restore connection folders, nested folders, empty folders, and manual ordering. Older backups restore saved group names but cannot recover empty folders or hierarchy that was never recorded.
- Configure terminal scrollback, copy on selection, and right-click paste. Reducing the limit immediately discards older lines. Unlimited scrollback can increase memory use.
- Use Shift + right-click to open the menu when right-click paste is enabled. Multiline paste confirmation remains available for network devices.
- Backups contain connection credentials and keys encrypted with the password set in Session Security. Check the destination and merge or overwrite mode before restoring.
- On Linux, choose Automatic (the WebKitGTK default), Shared memory or Compatibility mode under Settings → Appearance & Layout. The setting applies only to this device. Quit completely and reopen FileTerm to apply it.
- Linux now logs window heartbeats that stall and changes in WebKit process responsiveness to help diagnose [#483](https://github.com/St0ff3l/fileterm/issues/483). Enable detailed performance logging under Settings → Logs when reproducing the issue.

### Main PRs and issues

- [Connection backups, terminal settings and Linux diagnostics (#488)](https://github.com/St0ff3l/fileterm/pull/488), related to [Issue #486](https://github.com/St0ff3l/fileterm/issues/486) and [Issue #481](https://github.com/St0ff3l/fileterm/issues/481)

See the [comparison between v2.3.6-beta.2 and v2.3.6-beta.3](https://github.com/St0ff3l/fileterm/compare/v2.3.6-beta.2...v2.3.6-beta.3) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
