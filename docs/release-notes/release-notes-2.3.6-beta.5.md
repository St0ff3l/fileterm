## FileTerm 2.3.6-beta.5

本测试版改进了 Windows 上的 SVN 登录和连接失败提示，并优化了高延迟网络中部分 SFTP 服务器的下载预读。

**下载地址** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md"><img align="texttop" width="93" height="19" alt="简体中文安装指南" src="https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=plastic&labelColor=555" /></a>

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                               |
| ------- | --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.6-beta.5` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.6-beta.5/apps/tauri/web/README.md)                                 |

### 2.3.6-beta.5 更新重点

- SVN 传递密码后直接关闭输入流，避免换行符影响认证。重新粘贴等价仓库地址会保留刚输入的密码，更换仓库或用户名时会清空密码。
- 连接失败提示移到操作按钮上方。SVN 拒绝密码时，提示会保留错误码，便于反馈。
- 通过 VPN 下载大文件时，可以在「设置 → 连接默认值」开启「SFTP 并发预读」。该选项默认关闭，开启后会根据服务器单次读取上限调整分块，最多预读 2 MiB。开始或继续下载时生效。

### 本版本包含的主要 PR 和问题修复

- [SVN 认证、连接失败提示和 SFTP 预读优化 (#502)](https://github.com/St0ff3l/fileterm/pull/502)，关联 [#501](https://github.com/St0ff3l/fileterm/issues/501) 和 [#492](https://github.com/St0ff3l/fileterm/issues/492)。
- [将自动打包移到发布阶段 (#499)](https://github.com/St0ff3l/fileterm/pull/499)。

[比较 Beta 4 与 Beta 5](https://github.com/St0ff3l/fileterm/compare/v2.3.6-beta.4...v2.3.6-beta.5)

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.6-beta.5

This beta improves SVN sign-in on Windows, makes connection errors easier to read and tunes SFTP read-ahead for servers with small read limits.

**Downloads** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md"><img align="texttop" width="165" height="19" alt="English Installation Guide" src="https://img.shields.io/badge/English-Installation_Guide-0969DA?style=plastic&labelColor=555" /></a>

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                             |
| -------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.5/FileTerm-2.3.6-beta.5-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.6-beta.5` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.6-beta.5/apps/tauri/web/README.md)                            |

### 2.3.6-beta.5 Highlights

- FileTerm now closes the input stream after sending the SVN password. Pasting an equivalent repository URL keeps the password you just entered. Changing the repository or username clears it.
- Connection errors appear above the action buttons. If SVN rejects the password, the message includes the error code so you can report it.
- For large downloads over a VPN, try SFTP read-ahead under Settings → Connection Defaults. It stays off by default. When enabled, it adapts to the server’s read limit and keeps up to 2 MiB in flight. Start or resume a download to apply the setting.

### Main PRs and issues

- [SVN authentication, connection errors and SFTP read-ahead (#502)](https://github.com/St0ff3l/fileterm/pull/502), related to [#501](https://github.com/St0ff3l/fileterm/issues/501) and [#492](https://github.com/St0ff3l/fileterm/issues/492).
- [Run automated packaging at release time (#499)](https://github.com/St0ff3l/fileterm/pull/499).

[Compare Beta 4 and Beta 5](https://github.com/St0ff3l/fileterm/compare/v2.3.6-beta.4...v2.3.6-beta.5)

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
