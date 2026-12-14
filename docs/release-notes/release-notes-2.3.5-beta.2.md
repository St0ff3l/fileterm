## FileTerm 2.3.5-beta.2

FileTerm 2.3.5-beta.2 改进 MCP 交互与资源监控，并更新应用图标和隐私说明。

**下载地址**

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                               |
| ------- | --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.5-beta.2` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.5-beta.2/apps/tauri/web/README.md)                                 |

**安装指南**

[![简体中文安装指南](https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md)

### 2.3.5-beta.2 更新重点

- **MCP 交互**：修复授权连接的安全输入与长时间等待，改进权限检查和后台交互。完全访问跳过逐次审批，只读和受限访问仍受授权范围约束。
- **资源监控**：修复滚动时提示残留，改善 Windows 指标排版，点击指标可查看系统详情。
- **应用图标与隐私**：改进原生玻璃图标，旧版经典默认图标升级后切换为白色液态玻璃，发布桌面版隐私政策。

### 本版本包含的主要 PR 和问题修复

- [PR #465](https://github.com/St0ff3l/fileterm/pull/465)：修复 MCP 交互并完善资源监控。
- [Issue #464](https://github.com/St0ff3l/fileterm/issues/464)：资源监控提示与显示问题。
- [PR #462](https://github.com/St0ff3l/fileterm/pull/462)：改进原生玻璃图标。
- [PR #463](https://github.com/St0ff3l/fileterm/pull/463)：发布桌面隐私政策。

完整变更记录请查看 [v2.3.5-beta.1 与 v2.3.5-beta.2 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.5-beta.1...v2.3.5-beta.2)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.5-beta.2

FileTerm 2.3.5-beta.2 improves MCP interaction and resource monitoring, and updates app icons and privacy information.

**Downloads**

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                             |
| -------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5-beta.2/FileTerm-2.3.5-beta.2-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.5-beta.2` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.5-beta.2/apps/tauri/web/README.md)                            |

**Installation guides**

[![English Installation Guide](https://img.shields.io/badge/English-Installation_Guide-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md)

### 2.3.5-beta.2 Highlights

- **MCP interaction**: Fix secure input and long waits for authorized connections, and improve permission checks and background interaction. Full access skips per-request approval while read-only and restricted access remain subject to their authorization scope.
- **Resource monitoring**: Dismiss stale tooltips on scrolling, improve Windows metric typography, and open system details from metrics.
- **App icons and privacy**: Refine native glass icons, migrate the legacy classic default to white Liquid Glass, and publish the desktop privacy policy.

### Main PRs and issues

- [PR #465](https://github.com/St0ff3l/fileterm/pull/465): Fix MCP interaction and improve resource monitoring.
- [Issue #464](https://github.com/St0ff3l/fileterm/issues/464): Resource monitoring tooltip and display issues.
- [PR #462](https://github.com/St0ff3l/fileterm/pull/462): Refine native glass icons.
- [PR #463](https://github.com/St0ff3l/fileterm/pull/463): Publish the desktop privacy policy.

See the [comparison between v2.3.5-beta.1 and v2.3.5-beta.2](https://github.com/St0ff3l/fileterm/compare/v2.3.5-beta.1...v2.3.5-beta.2) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
