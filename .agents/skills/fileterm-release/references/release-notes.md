# Release 自定义正文模板

## 2. 发布说明正文格式

推荐结构：中文正文、英文正文、GitHub 官方生成区。中文和英文都属于自定义正文，英文版本紧跟在中文版本后面；官方生成区必须由 GitHub 在最后追加。

每份 Release 正文在一句话简介后放一个紧凑下载区，中英文各用一张并排对照表：`平台 | 类型 | Tauri | GPUI`，左侧 Tauri、右侧 GPUI：macOS、Windows、Linux 依次排列，每个平台/包类型各占一行，同一行的架构链接在“下载”列并排显示。文件名必须与 `.github/workflows/release.yml` 一致；`<version>` 使用不带 `v` 的版本号，tag 路径使用 `v<version>`。Tauri Windows 便携版注明需要 WebView2 Runtime，不写成内置 WebView2；GPUI 的依赖以实际产物为准。GPUI 尚未发布的产物只写“待发布”或“Not released”，不创建猜测的下载链接；只有验证该版本 Release 中存在相应资产后才填写直链。Docker Web 只属于 Tauri / Web 一侧，GPUI 列写 `—`。Linux 的 DEB、RPM、AppImage、Arch 分行列出，每种只列实际发布的架构。桌面包之后，在同一张表格末尾增加一行 Docker Web，标明 Linux AMD64 / ARM64 共用的单一多架构版本 tag，并在下载列放置 Docker Hub、GHCR 和对应 tag 的部署说明链接。Docker Hub 与 GHCR 是同一镜像的两个 registry，不要把架构写成两个独立版本 tag 或下载包，也不要把 Docker 信息另写在表格外。在表格上方的“下载地址”或“Downloads”右侧同行放对应语言的安装指南徽章，中间用两侧各带一个空格的中点 `·` 分隔，使用 `style=plastic`、`align="texttop"` 和 `height="19"`，中文宽度 93，英文宽度 165。保留更新重点的三级标题。徽章统一使用中性深灰标签和标准 GitHub 蓝 `#0969DA`，链接固定指向 `main` 上维护的对应语言安装指南：

```md
<a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md"><img align="texttop" width="93" height="19" alt="简体中文安装指南" src="https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=plastic&labelColor=555" /></a>

<a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md"><img align="texttop" width="165" height="19" alt="English Installation Guide" src="https://img.shields.io/badge/English-Installation_Guide-0969DA?style=plastic&labelColor=555" /></a>
```

撰写每个版本正文时，将上面的两个入口分别放入对应语言区域，不要在任一区域同时放置两个徽章。不要替换为本地文件路径、短链接或特定版本的分支链接。README 的中英文安装指南徽章与下载链接放在同一行。

以下标题属于固定格式，必须原样保留，不得改写成“相关 Pull Request”“本版本包含的主要 PR”或其他近义标题：中文使用 `### 本版本包含的主要 PR 和问题修复`、`### 反馈与支持`，英文使用 `### Main PRs and issues`、`### Feedback & Support`。

`### 反馈与支持` 以及其下的两段中文正文、空行和链接组成一个固定块，必须整体复制，不得改写、拆分、改成列表或替换链接。第一条末尾的反斜杠是 Markdown 硬换行标记，必须保留，确保 GitHub Release 中两条反馈分行显示：

```md
### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。
```

```md
## FileTerm <version>

一句话版本简介。

**下载地址** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md"><img align="texttop" width="93" height="19" alt="简体中文安装指南" src="https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=plastic&labelColor=555" /></a>

| 平台    | 类型                        | Tauri                                                                                                                                                                                                                                                                    | GPUI   |
| ------- | --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------ |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-macos-x64.dmg)                                           | 待发布 |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-windows-arm64-setup.exe)                                  | 待发布 |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-windows-arm64-portable.exe)（需安装 WebView2 Runtime） | 待发布 |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-arm64.deb)                                            | 待发布 |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-arm64.rpm)                                            | 待发布 |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-arm64.AppImage)                                  | 待发布 |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-arm64.pkg.tar.zst)                            | 待发布 |
| Linux   | Docker Web（AMD64 / ARM64） | `v<version>` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v<version>/apps/tauri/web/README.md)                             | —      |

### <version> 更新重点

- **功能主题**：用户能感知的变化和边界。
- **稳定性/兼容性**：平台或核心链路变化。
- **安全与隐私**：数据发送、权限、凭据和人工确认边界。

### 本版本包含的主要 PR 和问题修复

- [PR #123](https://github.com/St0ff3l/fileterm/pull/123)：简要说明。
- [Issue #456](https://github.com/St0ff3l/fileterm/issues/456)：简要说明。

完整变更记录请查看 [v<old> 与 v<version> 的比较](https://github.com/St0ff3l/fileterm/compare/v<old>...v<version>)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm <version>

One-sentence release summary in English.

**Downloads** · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md"><img align="texttop" width="165" height="19" alt="English Installation Guide" src="https://img.shields.io/badge/English-Installation_Guide-0969DA?style=plastic&labelColor=555" /></a>

| Platform | Type                       | Tauri                                                                                                                                                                                                                                                                     | GPUI         |
| -------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------ |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-macos-x64.dmg)                                         | Not released |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-windows-arm64-setup.exe)                                   | Not released |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-windows-arm64-portable.exe) (requires WebView2 Runtime) | Not released |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-arm64.deb)                                             | Not released |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-arm64.rpm)                                             | Not released |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-arm64.AppImage)                                   | Not released |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v<version>/FileTerm-<version>-linux-arm64.pkg.tar.zst)                             | Not released |
| Linux    | Docker Web (AMD64 / ARM64) | `v<version>` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v<version>/apps/tauri/web/README.md)                      | —            |

### Highlights

- **Feature theme**: Describe the user-visible change and its boundaries.
- **Stability and compatibility**: Describe platform or core workflow changes.
- **Security and privacy**: Describe data scope, permissions, credentials, and confirmation boundaries.

### Main PRs and issues

- [PR #123](https://github.com/St0ff3l/fileterm/pull/123): Short description.
- [Issue #456](https://github.com/St0ff3l/fileterm/issues/456): Short description.

See the [comparison between v<old> and v<version>](https://github.com/St0ff3l/fileterm/compare/v<old>...v<version>) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
```

链接要求：

- 下载入口直链指向当前 tag 下的对应资产；`<version>` 在文件名中不带 `v`、在下载路径中带 `v`。发布验收时确认资产文件名与实际链接一致。
- GitHub Issues 使用完整可点击链接：`[GitHub Issues](https://github.com/St0ff3l/fileterm/issues)`。
- PR 使用 `/pull/<number>`，Issue 使用 `/issues/<number>`。
- 版本对比使用 `/compare/v<old>...v<new>`，例如：
  `[Full Changelog](https://github.com/St0ff3l/fileterm/compare/v2.1.6...v2.2.0-beta.1)`。
- README 社区入口固定使用 `https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81`，并确认锚点与 README 标题一致。
- 发布正文中的链接必须是 Markdown 链接，不要只写裸 URL，也不要把本地文件路径写入 release notes。
- 中文正文之后必须紧跟英文正文；英文正文应翻译相同的功能范围、安全边界和反馈信息，不要新增未在中文正文确认的功能。

禁止在自定义正文中添加：

- `### Contributors`、贡献者用户名列表或头像 URL。
- 手写 `What's Changed`、`New Contributors`、`Full Changelog` 区域。
- 与本版本无关的 MCP CLI、内部试验或未发布功能；除非用户明确要求写入。
