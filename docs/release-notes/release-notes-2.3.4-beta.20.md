## FileTerm 2.3.4-beta.20

FileTerm 2.3.4-beta.20 改进连接管理与主机工具布局，并增强大文件编辑、嵌入式 FTP 兼容性和 Docker Web 开发预览。

**下载地址**

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                                   |
| ------- | --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.4-beta.20` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.20/apps/tauri/web/README.md)                                   |

**安装指南**

[![简体中文安装指南](https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md)

### 2.3.4-beta.20 更新重点

- **连接管理**：连接卡片和列表支持右键操作与确认删除；可复制已有连接并编辑；名称、类型等排序会记忆选择，并支持手动排序。
- **主机工具与工作区**：改善主机工具展开后的布局，以及窄窗口下终端、文件、监控和 Copilot 面板的空间分配。
- **大文件与 FTP 兼容性**：root 文件编辑改用有界分块读取；FTP 增加 MLSD、LIST、SIZE 及 PASV 地址兼容回退。嵌入式设备上的实际行为仍待用户复测，相关问题 #437 保持开放。
- **Docker Web 开发预览**：新增 `npm run dev:web`，可在本机启动前后端并通过浏览器预览，无需安装 Docker。

### 本版本包含的主要 PR 和问题修复

- [PR #440](https://github.com/St0ff3l/fileterm/pull/440)：改进主机工具与工作区布局、连接管理、Web 预览、远程大文件编辑和嵌入式 FTP 兼容性。
- [Issue #436](https://github.com/St0ff3l/fileterm/issues/436)：支持对较大的远程文本文件进行有界分块读取。
- [Issue #438](https://github.com/St0ff3l/fileterm/issues/438)：增加复制并编辑已有连接的操作。
- [Issue #439](https://github.com/St0ff3l/fileterm/issues/439)：增加可记忆的连接排序方式，包括手动排序。
- Related to [Issue #437](https://github.com/St0ff3l/fileterm/issues/437)：加入若干嵌入式 FTP 兼容回退；仍需在报告者设备上复测，暂不视为已确认解决。

完整变更记录请查看 [v2.3.4-beta.19 与 v2.3.4-beta.20 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.19...v2.3.4-beta.20)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.4-beta.20

FileTerm 2.3.4-beta.20 improves connection management and host tools layout, with better large-file editing, embedded FTP compatibility, and Docker Web development preview.

**Downloads**

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                                 |
| -------- | -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.20/FileTerm-2.3.4-beta.20-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.4-beta.20` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.20/apps/tauri/web/README.md)                              |

**Installation guides**

[![English Installation Guide](https://img.shields.io/badge/English-Installation_Guide-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md)

### 2.3.4-beta.20 Highlights

- **Connection management**: Connection cards and list rows have context actions with confirmed deletion. Existing connections can be copied and edited. Sorting choices, including manual order, are remembered.
- **Host tools and workspace**: Improve the expanded host tools layout and space allocation for terminal, files, monitoring, and Copilot panels in narrow windows.
- **Large files and FTP compatibility**: Use bounded chunked reads for root file editing. Add FTP fallbacks for MLSD, LIST, SIZE, and PASV address handling. Real embedded-device behavior still needs reporter retesting; issue #437 remains open.
- **Docker Web development preview**: Add `npm run dev:web` to start the frontend and backend locally for browser preview without installing Docker.

### Main PRs and issues

- [PR #440](https://github.com/St0ff3l/fileterm/pull/440): Improves host tools and workspace layout, connection management, web preview, large remote-file editing, and embedded FTP compatibility.
- [Issue #436](https://github.com/St0ff3l/fileterm/issues/436): Adds bounded chunked reads for larger remote text files.
- [Issue #438](https://github.com/St0ff3l/fileterm/issues/438): Adds copy-and-edit for existing connections.
- [Issue #439](https://github.com/St0ff3l/fileterm/issues/439): Adds remembered sorting options, including manual ordering.
- Related to [Issue #437](https://github.com/St0ff3l/fileterm/issues/437): Adds embedded FTP compatibility fallbacks; reporter-device retesting is still needed, so this is not marked resolved.

See the [comparison between v2.3.4-beta.19 and v2.3.4-beta.20](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.19...v2.3.4-beta.20) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
