## FileTerm 2.3.5

FileTerm 2.3.5 改进了 SSH 登录、凭据保存和 Windows 终端恢复，新增进程详情。

**下载地址** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md"><img align="texttop" width="93" height="19" alt="简体中文安装指南" src="https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=plastic&labelColor=555" /></a>

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                   |
| ------- | --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.5` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.5/apps/tauri/web/README.md)                   |

### 2.3.5 更新重点

- 保存连接时，其他控件保持原有亮度。留空的密码字段保留已有凭据。
- sudo 认证失败后保留已存密码。通过标准输入运行脚本时，脚本内容和提权密码分开传递。
- MCP 和 CLI 能区分网络不可达、连接被拒、交互取消和 SSH 认证失败。取消登录或认证被拒后，FileTerm 会停止自动重连。
- 改进 Windows 终端长时间运行后的输出和恢复。资源监控新增进程详情，可按 CPU 和内存排序。

### 本版本包含的主要 PR 和问题修复

- [进程详情 (#466)](https://github.com/St0ff3l/fileterm/pull/466)
- [凭据保存和 sudo 脚本输入 (#471)](https://github.com/St0ff3l/fileterm/pull/471)
- [Windows 终端恢复 (#472)](https://github.com/St0ff3l/fileterm/pull/472)

完整变更记录请查看 [v2.3.4 与 v2.3.5 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.4...v2.3.5)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.5

FileTerm 2.3.5 improves SSH sign-in, credential storage and Windows terminal recovery, and adds process details.

**Downloads** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md"><img align="texttop" width="165" height="19" alt="English Installation Guide" src="https://img.shields.io/badge/English-Installation_Guide-0969DA?style=plastic&labelColor=555" /></a>

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                 |
| -------- | -------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.5/FileTerm-2.3.5-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.5` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.5/apps/tauri/web/README.md)              |

### 2.3.5 Highlights

- Other controls retain their brightness while a connection is saved. Blank password fields preserve existing credentials.
- Failed sudo authentication keeps the saved password. Scripts supplied on standard input are handled separately from sudo credentials.
- MCP and CLI distinguish unreachable hosts, refused connections, cancelled prompts and rejected SSH logins. Cancelling or failing authentication stops automatic reconnection.
- Windows terminals handle output and recovery better during long sessions. Process details in resource monitoring support sorting by CPU and memory usage.

### Main PRs and issues

- [Process details (#466)](https://github.com/St0ff3l/fileterm/pull/466)
- [Saved credentials and sudo input (#471)](https://github.com/St0ff3l/fileterm/pull/471)
- [Windows terminal recovery (#472)](https://github.com/St0ff3l/fileterm/pull/472)

See the [comparison between v2.3.4 and v2.3.5](https://github.com/St0ff3l/fileterm/compare/v2.3.4...v2.3.5) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
