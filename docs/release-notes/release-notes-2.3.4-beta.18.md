## FileTerm 2.3.4-beta.18

FileTerm 2.3.4-beta.18 为 Docker Web 增加滚动镜像频道，并更新一项安全依赖。

**下载地址**

| 平台    | 类型                        | 下载                                                                                                                                                                                                                                                                                   |
| ------- | --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | DMG                         | [Apple 芯片](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-macos-x64.dmg)                                         |
| Windows | 安装版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-windows-arm64-setup.exe)                                |
| Windows | 便携版                      | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-windows-arm64-portable.exe)（需要 WebView2 Runtime） |
| Linux   | DEB                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-arm64.deb)                                          |
| Linux   | RPM                         | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-arm64.rpm)                                          |
| Linux   | AppImage                    | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-arm64.AppImage)                                |
| Linux   | Arch                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-arm64.pkg.tar.zst)                          |
| Linux   | Docker Web（AMD64 / ARM64） | `v2.3.4-beta.18` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [部署说明](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.18/apps/tauri/web/README.md)                                   |

**安装指南**

[![简体中文安装指南](https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md)

### 2.3.4-beta.18 更新重点

- **Docker Web 滚动频道**：Docker Hub 与 GHCR 在发布固定版本镜像 `v2.3.4-beta.18` 的同时，将 `beta` 指向本次预发布；预发布不会移动 `latest`。
- **固定版本与架构**：可继续用版本 tag 固定部署和回滚。每个 tag 都是包含 Linux AMD64 与 ARM64 的单一多架构镜像，Docker 会自动选择匹配的架构。
- **安全依赖更新**：将 `curve25519-dalek` 更新到 5.1.0，使用 [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) 的修复版本。
- **部署文档**：更新 Docker Web 示例到 beta18，并说明固定版本、`beta` 与 `latest` 的跟随规则。本次更新集中在 Docker Web 发布和部署；桌面端没有新增用户功能。

### 本版本包含的主要 PR 和问题修复

- [PR #432](https://github.com/St0ff3l/fileterm/pull/432)：为 Docker Hub 与 GHCR 增加滚动镜像频道；预发布更新 `beta`，正式版更新 `latest` 和 `beta`，并同步更新部署文档。
- [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html)：将 `curve25519-dalek` 更新到修复版本 5.1.0。

完整变更记录请查看 [v2.3.4-beta.17 与 v2.3.4-beta.18 的比较](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.17...v2.3.4-beta.18)。

### 反馈与支持

> &bull;&nbsp;遇到问题请前往 [GitHub Issues](https://github.com/St0ff3l/fileterm/issues) 提交反馈，并附上操作系统、FileTerm 版本、连接类型、复现步骤和脱敏日志；不要提交密码、私钥或 token。\
> &bull;&nbsp;也可以加入微信群交流：请打开仓库 [README 的“社区交流”部分](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81) 扫描二维码进微信群，也可加入 QQ 群 534418986。

---

## FileTerm 2.3.4-beta.18

FileTerm 2.3.4-beta.18 adds rolling Docker image channels for Docker Web and updates a security dependency.

**Downloads**

| Platform | Type                       | Downloads                                                                                                                                                                                                                                                                                 |
| -------- | -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS    | DMG                        | [Apple silicon](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-macos-arm64.dmg) · [Intel](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-macos-x64.dmg)                                         |
| Windows  | Installer                  | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-windows-x64-setup.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-windows-arm64-setup.exe)                                   |
| Windows  | Portable                   | [x64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-windows-x64-portable.exe) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-windows-arm64-portable.exe) (requires WebView2 Runtime) |
| Linux    | DEB                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-x86_64.deb) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-arm64.deb)                                             |
| Linux    | RPM                        | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-x86_64.rpm) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-arm64.rpm)                                             |
| Linux    | AppImage                   | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-x86_64.AppImage) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-arm64.AppImage)                                   |
| Linux    | Arch                       | [x86_64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-x86_64.pkg.tar.zst) · [ARM64](https://github.com/St0ff3l/fileterm/releases/download/v2.3.4-beta.18/FileTerm-2.3.4-beta.18-linux-arm64.pkg.tar.zst)                             |
| Linux    | Docker Web (AMD64 / ARM64) | `v2.3.4-beta.18` · [Docker Hub](https://hub.docker.com/r/st0ff3l/fileterm/tags) · [GHCR](https://github.com/St0ff3l/fileterm/pkgs/container/fileterm) · [Deployment guide](https://github.com/St0ff3l/fileterm/blob/v2.3.4-beta.18/apps/tauri/web/README.md)                              |

**Installation guides**

[![English Installation Guide](https://img.shields.io/badge/English-Installation_Guide-0969DA?style=for-the-badge&labelColor=555)](https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md)

### Highlights

- **Docker Web rolling channel**: Docker Hub and GHCR publish the pinned `v2.3.4-beta.18` image and move `beta` to this pre-release. Pre-releases do not move `latest`.
- **Pinned versions and architectures**: Continue using a version tag for reproducible deployments and rollbacks. Every tag is one multi-platform image containing Linux AMD64 and ARM64; Docker selects the matching architecture automatically.
- **Security dependency update**: Update `curve25519-dalek` to 5.1.0, the patched version for [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html).
- **Deployment guide**: Update Docker Web examples to beta18 and explain how pinned versions, `beta`, and `latest` behave. This update focuses on Docker Web publishing and deployment; it adds no desktop user features.

### Main PRs and issues

- [PR #432](https://github.com/St0ff3l/fileterm/pull/432): Adds rolling image channels to Docker Hub and GHCR. Pre-releases update `beta`; stable releases update both `latest` and `beta`, with matching deployment guide updates.
- [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html): Update `curve25519-dalek` to patched version 5.1.0.

See the [comparison between v2.3.4-beta.17 and v2.3.4-beta.18](https://github.com/St0ff3l/fileterm/compare/v2.3.4-beta.17...v2.3.4-beta.18) for the complete change set.

### Feedback & Support

> &bull;&nbsp;For problems, open a [GitHub Issue](https://github.com/St0ff3l/fileterm/issues) with the operating system, FileTerm version, connection type, reproduction steps, and redacted logs. Do not submit passwords, private keys, or tokens.\
> &bull;&nbsp;Join the community through the [README community section](https://github.com/St0ff3l/fileterm#%E7%A4%BE%E5%8C%BA%E4%BA%A4%E6%B5%81).
