## FileTerm 2.3.4-beta.25

FileTerm 2.3.4-beta.25 改进 macOS SSH 监控与终端兼容性，并修复远程操作与传输问题。

**下载地址**

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                                   |
| ------- | --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.4-beta.25` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.25/apps/tauri/web/README.md)                                   |

**安装指南**

[![简体中文安装指南](https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md)

### 2.3.4-beta.25 更新重点

- **macOS SSH**：恢复负载、CPU、内存、交换空间、网络和挂载卷监控，按 APFS 共享容量计算磁盘占用，并修复首次命令进入续行提示的问题。
- **远程操作与传输**：改进传输恢复、远程文件操作和编辑器保存的稳定性。
- **Docker Web**：修复未授权请求的冒烟测试并改进镜像构建与安装检查。

### 本版本包含的主要 PR 和问题修复

- [Issue #456](https://github.com/St0ff3l/fileterm/issues/456)：修复远端 macOS 系统信息与首次命令。
- [PR #455](https://github.com/St0ff3l/fileterm/pull/455)：加固远程操作与传输恢复。
- [PR #454](https://github.com/St0ff3l/fileterm/pull/454) 和 [PR #453](https://github.com/St0ff3l/fileterm/pull/453)：改进 Docker Web 测试与构建。

完整变更记录请查看 [v2.3.4-beta.24 与 v2.3.4-beta.25 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.24...v2.3.4-beta.25)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.4-beta.25

FileTerm 2.3.4-beta.25 improves macOS SSH monitoring and terminal compatibility, and fixes remote operations and transfer recovery.

**Downloads**

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                                 |
| -------- | -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.25/FileTerm-2.3.4-beta.25-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.4-beta.25` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.25/apps/tauri/web/README.md)                              |

**Installation guides**

[![English Installation Guide](https://img.shields.io/badge/English-Installation_Guide-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md)

### 2.3.4-beta.25 Highlights

- **macOS SSH**: Restore load, CPU, memory, swap, network and mounted volume monitoring. Calculate APFS disk usage using shared container capacity and fix the continuation prompt on the first command.
- **Remote operations and transfers**: Improve transfer recovery, remote file operations and editor saves.
- **Docker Web**: Fix the unauthorized request smoke test and improve image builds and installation checks.

### Main PRs and issues

- [Issue #456](https://github.com/St0ff3l/fileterm/issues/456): Fix macOS remote system metrics and the first terminal command.
- [PR #455](https://github.com/St0ff3l/fileterm/pull/455): Harden remote operations and transfer recovery.
- [PR #454](https://github.com/St0ff3l/fileterm/pull/454) and [PR #453](https://github.com/St0ff3l/fileterm/pull/453): Improve Docker Web tests and builds.

See the [comparison between v2.3.4-beta.24 and v2.3.4-beta.25](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.24...v2.3.4-beta.25) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
