## FileTerm 2.3.4-beta.16

FileTerm 2.3.4-beta.16 增加按钮外观偏好，并改进默认主题色和对话框操作区。

**下载地址**

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                                   |
| ------- | --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-macos-x64.dmg)                                      |
| Windows | Installer                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-windows-arm64-setup.exe)                                |
| Windows | Portable                    | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.4-beta.16` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.16/apps/tauri/web/README.md)                                   |

**安装指南**

[![简体中文安装指南](https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md)

### 2.3.4-beta.16 更新重点

- **按钮外观偏好**：新增全局选项，可在圆角 pill/squircle 按钮与经典 4px 圆角之间切换；偏好保存在应用设置中，并同步到按钮和对话框操作控件。
- **默认主题色**：恢复 v2.3.3 的默认状态色并调整蓝色主色；自定义主题继续通过现有主题配置生效。
- **对话框操作区**：统一确认、表单和命令编辑对话框中的操作按钮尺寸、间距与排版。
- **安全输入与后台会话**：延续 beta.15 之后合入的 MCP/CLI 安全输入对话框、敏感值脱敏和后台会话恢复改进。

### 本版本包含的主要 PR 和问题修复

- [PR #425](https://github.com/St0ff3l/fileterm/pull/425)：改进后台会话恢复，并新增 MCP/CLI 安全输入对话框。
- 当前版本 PR：增加按钮外观偏好、恢复默认主题状态色并统一对话框操作区。

完整变更记录请查看 [v2.3.4-beta.15 与 v2.3.4-beta.16 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.15...v2.3.4-beta.16)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.4-beta.16

FileTerm 2.3.4-beta.16 adds a button-shape preference and refines default theme colors and dialog actions.

**Downloads**

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                                 |
| -------- | -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.16/FileTerm-2.3.4-beta.16-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.4-beta.16` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.16/apps/tauri/web/README.md)                              |

**Installation guides**

[![English Installation Guide](https://img.shields.io/badge/English-Installation_Guide-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md)

### Highlights

- **Button-shape preference**: Choose rounded pill/squircle buttons or the classic 4px corner style globally. The preference is saved with app settings and applied to buttons and dialog actions.
- **Default theme colors**: Restore the v2.3.3 default status palette and refine the blue primary color. Custom themes continue to use the existing theme configuration.
- **Dialog actions**: Align action button sizing, spacing, and typography across confirmation, form, and command-editor dialogs.
- **Secure input and background sessions**: Include the secure MCP/CLI input dialogs, sensitive-value redaction, and background-session recovery improvements merged after beta.15.

### Main PRs and issues

- [PR #425](https://github.com/St0ff3l/fileterm/pull/425): Improves background-session recovery and adds secure MCP/CLI input dialogs.
- Current version PR: Adds the button-shape preference, restores default theme status colors, and aligns dialog actions.

See the [comparison between v2.3.4-beta.15 and v2.3.4-beta.16](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.15...v2.3.4-beta.16) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
