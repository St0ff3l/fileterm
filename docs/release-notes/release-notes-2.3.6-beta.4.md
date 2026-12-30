## FileTerm 2.3.6-beta.4

本测试版新增本地与 SSH 远程 Git、SVN 版本控制面板。通过 SSH 传输大量小文件时，可以将它们打包成一条数据流，并按需开启压缩。

**下载地址** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md"><img align="texttop" width="93" height="19" alt="简体中文安装指南" src="https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=plastic&labelColor=555" /></a>

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                               |
| ------- | --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.6-beta.4` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.6-beta.4/apps/tauri/web/README.md)                                 |

### 2.3.6-beta.4 更新重点

- 在文件面板打开版本控制，查看当前主机和路径、文件差异及提交历史。SSH 模式直接操作服务器上的仓库，请在提交前核对主机、路径和选中的文件。
- Git 支持暂存、取消暂存、提交和查看提交图谱。SVN 支持保存连接、浏览仓库、检出工作副本和导出历史版本。请在操作所在的机器上安装对应命令行工具。
- 桌面版普通用户 SSH 会话可右键选择普通传输、TAR 打包或 TAR + GZIP 压缩传输。下载时先选方式，再选位置。打包需要远端支持命令执行和 tar，遇到同名目标会停止，不支持断点续传。
- 在高延迟网络下载大文件，可以在连接设置中试用 SFTP 并发预读。该选项默认关闭。文件面板和版本控制面板可以分别选择 FileTerm 单色图标或 JetBrains 彩色图标。

### 本版本包含的主要 PR 和问题修复

- [版本控制和 SSH 打包传输 (#498)](https://github.com/St0ff3l/fileterm/pull/498)，关联 [#490](https://github.com/St0ff3l/fileterm/issues/490) 和 [#492](https://github.com/St0ff3l/fileterm/issues/492)。
- [文件图标主题 (#495)](https://github.com/St0ff3l/fileterm/pull/495)、[Tauri、Monaco 与终端输出更新 (#494)](https://github.com/St0ff3l/fileterm/pull/494)。
- [SFTP 并发预读、传输记录迁移、Linux 渲染和传统 RDP 改进 (#493)](https://github.com/St0ff3l/fileterm/pull/493)。

[比较 Beta 3 与 Beta 4](https://github.com/St0ff3l/fileterm/compare/v2.3.6-beta.3...v2.3.6-beta.4)

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.6-beta.4

This beta brings Git and SVN to local and SSH workspaces. You can also transfer batches of small files over one SSH stream with optional compression.

**Downloads** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md"><img align="texttop" width="165" height="19" alt="English Installation Guide" src="https://img.shields.io/badge/English-Installation_Guide-0969DA?style=plastic&labelColor=555" /></a>

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                             |
| -------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.6-beta.4/FileTerm-2.3.6-beta.4-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.6-beta.4` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.6-beta.4/apps/tauri/web/README.md)                            |

### 2.3.6-beta.4 Highlights

- Open version control from the file panel to review the host, path, changes and commit history. SSH operations run on the connected server. Check the host, path and selected files before committing.
- Stage, unstage and commit Git changes or browse the commit graph. Save SVN connections, browse repositories, check out working copies and export historical revisions. Install the corresponding command-line client on the machine running the operation.
- In a desktop SSH session with regular user access, right-click to choose a standard transfer, TAR or TAR + GZIP. For downloads, choose the method first and the destination next. Archive transfers require remote command execution and tar. They stop on name conflicts and cannot resume.
- For large downloads over high-latency links, try SFTP read-ahead in connection settings. It is off by default. Choose monochrome FileTerm or colorful JetBrains icons independently for the file and version control panels.

### Main PRs and issues

- [Version control and SSH archive transfers (#498)](https://github.com/St0ff3l/fileterm/pull/498), related to [#490](https://github.com/St0ff3l/fileterm/issues/490) and [#492](https://github.com/St0ff3l/fileterm/issues/492).
- [File icon themes (#495)](https://github.com/St0ff3l/fileterm/pull/495) and [Tauri, Monaco and terminal output updates (#494)](https://github.com/St0ff3l/fileterm/pull/494).
- [SFTP read-ahead, transfer history migration, Linux rendering and legacy RDP improvements (#493)](https://github.com/St0ff3l/fileterm/pull/493).

[Compare Beta 3 and Beta 4](https://github.com/St0ff3l/fileterm/compare/v2.3.6-beta.3...v2.3.6-beta.4)

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
