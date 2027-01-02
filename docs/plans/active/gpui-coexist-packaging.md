# GPUI 共存打包研究

## 目标和现状

为 GPUI 提供可与现有 Tauri 版同时安装、运行和卸载的独立桌面包。目前已准备独立 GPUI 构建、打包和发布作业，六平台架构试包正在 CI 中验证；尚未完成安装、共存、升级和卸载的实机验收。Docker Web 继续使用现有 Tauri / Web 代码，不新增 GPUI 容器。

- [发布工作流](../../../.github/workflows/release.yml)原先只打 Tauri：macOS arm64 / x64、Windows x64 / ARM64、Linux x86_64 / ARM64，Linux 另有 Arch 包。现已新增 GPUI 独立作业与仅试包的手动入口，试包和实际安装尚待验证；正式发布任务依赖 GPUI 和 Tauri 的构建任务，并创建 GitHub Release、生成更新数据及触发 Docker。GPUI 继续在 [CI](../../../.github/workflows/ci.yml) 做三平台测试。
- GPUI 现有应用标识 `com.fileterm.gpui`，Tauri 是 `com.fileterm.desktop`。GPUI 正常安装使用各自的数据和配置目录；Windows 便携模式在 `config/gpui` 下存放 GPUI 数据。`FILETERM_DATA_DIR` 和 `FILETERM_MCP_RUNTIME_FILE` 是显式覆盖，若指到同一位置可能破坏隔离，不应在共存包中默认设置。[源码](../../../apps/gpui/src/store.rs) · [存储路径](../../../crates/fileterm-runtime/src/storage/paths.rs) · [MCP 路径](../../../crates/fileterm-runtime/src/services/mcp/protocol.rs)
- GPUI 与 Tauri 共用签名清单，按运行端、架构与安装格式选择独立目标。GPUI 覆盖 macOS 应用包、Windows 安装版和便携版、Linux AppImage、DEB 和 RPM。无法识别安装来源时使用发布页。WinGet 和 Microsoft Store 继续仅发布 Tauri。仍需验证真实安装、升级和回退。[更新选择](../../../crates/fileterm-runtime/src/services/updates/native.rs) · [安装](../../../crates/fileterm-runtime/src/services/updates/native/install.rs)
- 根 `package.json` 为版本源，GPUI 显示的版本来自共享 runtime crate 的版本；打包应复用同步后的版本，不另外维护版本号。[版本约定](../../quality/git-branch-release-convention.md)

## 推荐方案

1. **独立试包流程**：新增仅手动触发、只上传 Actions artifacts 的 GPUI workflow；固定一个 commit SHA，使用 `apps/gpui/rust-toolchain.toml` 和现有 `npm run build:gpui` 的资源生成步骤。先不创建 tag、GitHub Release 或改动现有 Tauri 发布任务。分平台、架构缓存，避免试包干扰正在发布的版本。
2. **独立安装身份**：产品显示名用 `FileTerm GPUI`，macOS 使用 `FileTerm GPUI.app` 和 `com.fileterm.gpui`；Windows 使用独立程序目录、快捷方式、卸载注册项和安装标识；Linux 使用独立包名、可执行文件、桌面入口、图标和卸载清单。上述名称是实施建议，需与现有运行时代码和系统实际行为验证一致，不复用 Tauri 的程序目录或卸载项。
3. **分平台产物**：macOS 为 arm64 / x64 独立 `.app` 与 DMG；Windows 为 x64 / ARM64 的安装包和便携版；Linux 先支持 x86_64 / ARM64 的 AppImage、DEB / RPM，再确认 Arch 与基线依赖。各项仅在对应平台真正构建和安装测试通过后进入下载表；暂不假设所有架构都有可用 runner 或可运行产物。Windows 便携版建议沿用运行时代码已识别的 `FileTerm-<version>-windows-<arch>-gpui-portable.exe`。其余资产名带 `gpui` 并与现有 Tauri 资产区分。
4. **签名与升级分离**：区分操作系统签名 / Apple 公证和应用更新包签名。macOS 的 Developer ID、公证及 stapling 应按实际证书与能力配置，不声称当前已有；详见 [Apple 公证说明](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)。Windows 签名按现有证书策略评估。GPUI 更新清单仅指向同端、同架构、同安装类型的已验证资产，不能覆盖或误识别 Tauri 的更新；安装版升级先使用各自安装器，便携更新先验证既有签名与回退流程。
5. **正式发布整合**：试包和共存验收通过后，再在版本快照中将 GPUI 构建作为独立作业并入现有一次性发布的资产收集，保留现有 tag、Tauri、Docker 渠道和自动生成区。现有 release job 会删除同 tag 的既有 GitHub Release 后重建；不能把它当作单独补传 GPUI 的安全入口。若需要单独补包，应另行设计不删除 Release、校验资产名及重复运行的发布步骤，并在实际发布前核对当前远端状态。

## 优化顺序

- 先在 CI 记录同一 commit / Rust 版本 / runner 的冷、热构建时间、峰值磁盘、未压缩二进制与安装包大小、启动耗时和测试结果；与 Tauri 分别测量，不能拿 debug 二进制推算安装包。
- 优先复用按平台和架构隔离的 Cargo 缓存及锁文件，区分编译、资源生成、打包、签名和上传耗时；只缓存依赖和构建结果，不缓存密钥。排查构建脚本输入变化导致不必要重编译。
- 目前 GPUI 将字体、图标和离线 Fig 数据嵌入二进制；本机字体目录约 46 MiB，一份生成的 `fig.data` 约 12 MiB，debug 可执行文件约 339 MiB，均不是 release 包体积。先测 release 构成与重复资源，再评估资源去重、压缩和按需加载，保持离线可用及所有现有字体 / 补全能力。
- 对 `strip`、LTO、`codegen-units` 等只在 CI 副本中逐项比较体积、启动、构建时间和可调试性；LTO 可能增加链接时间，不预设一定更好。[Cargo profiles](https://doc.rust-lang.org/cargo/reference/profiles.html)。发布符号保留与崩溃诊断策略需一起设计。

## 共存验收

- 在隔离的测试账户或临时环境安装两个版本，分别启动、同时运行、关闭与卸载；核对 app ID、安装路径、桌面入口、Dock / 任务栏 / 托盘、协议关联、MCP / CLI 路由、日志及密钥数据。安装、更新、卸载任一端不能删除或覆盖另一端。
- 分别写入合成连接和设置，重启核对数据隔离；验证环境变量覆盖、便携目录、迁移、权限与备份恢复边界。不要把同一数据目录交给两端并发写入，也不要自动复制真实用户数据。
- Windows / Linux / macOS 分别检查真实安装、更新、卸载和失败回滚；两种架构、签名、公证及 updater 的验收以实际资产和系统结果为准。对尚未提供的环境标为未验证。下载表只有已发布且校验通过的资产才给直链。
