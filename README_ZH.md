<p align="center" id="readme-top">
  <img src="./apps/tauri/public/icon.png" alt="FileTerm" width="88" height="88" />
</p>

<!-- markdownlint-disable-next-line MD033 -->
<h1 align="center">FileTerm</h1>

<p align="center"><strong>在同一个工作区管理 SSH 会话、浏览远程文件并跟踪传输进度。</strong></p>

<p align="center">
  <a href="./docs/installation/zh-CN.md#macos"><img alt="macOS" src="https://img.shields.io/badge/Apple-macOS-black?style=plastic&logo=apple" /></a>
  <a href="./docs/installation/zh-CN.md#windows"><img alt="Windows" src="https://img.shields.io/badge/Microsoft-Windows-0078D4?style=plastic" /></a>
  <a href="./docs/installation/zh-CN.md#linux"><img alt="Linux" src="https://img.shields.io/badge/GNU-Linux-FCC624?style=plastic&logo=linux&logoColor=white" /></a>
  <a href="#docker-原生网页版"><img alt="Docker Web" src="https://img.shields.io/badge/Docker-Web-2496ED?style=plastic&logo=docker&logoColor=white" /></a>
  <br />
  <a href="./docs/installation/zh-CN.md#linux"><img alt="Debian DEB" src="https://img.shields.io/badge/Debian-DEB-A80030?style=plastic&logo=debian&logoColor=white" /></a>
  <a href="./docs/installation/zh-CN.md#linux"><img alt="Fedora RPM" src="https://img.shields.io/badge/Fedora-RPM-51A2DA?style=plastic&logo=fedora&logoColor=white" /></a>
  <a href="./docs/installation/zh-CN.md#linux"><img alt="Arch Linux Pacman" src="https://img.shields.io/badge/Arch_Linux-Pacman-1793D1?style=plastic&logo=archlinux&logoColor=white" /></a>
  <a href="./LICENSE"><img alt="License MIT" src="https://img.shields.io/badge/License-MIT-111827?style=plastic" /></a>
  <a href="https://github.com/St0ff3l/fileterm/releases/latest"><img alt="Official Release" src="https://img.shields.io/badge/Status-Official_Release-22C55E?style=plastic" /></a>
  <a href="https://github.com/St0ff3l/fileterm/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/St0ff3l/fileterm?style=plastic&logo=github&logoColor=white" /></a>
</p>

<p align="center">
  <a href="#下载正式版">下载</a> ·
  <a href="#核心能力">核心功能</a> ·
  <a href="./docs/installation/zh-CN.md">安装指南</a> ·
  <a href="#docker-原生网页版">Docker 部署</a> ·
  <a href="./README.md">English</a>
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9P4T134BBDBR"><img src="https://get.microsoft.com/images/zh-cn%20dark.svg" width="161" height="44" alt="从 Microsoft Store 下载 FileTerm" /></a>
</p>

<p align="center"><img width="100%" alt="FileTerm 深色与浅色工作区预览" src="./docs/assets/fileterm-dark-light-35deg.png" /></p>

## 下载正式版

前往 [GitHub Releases](https://github.com/St0ff3l/fileterm/releases/latest) 下载最新正式版 · <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/zh-CN.md"><img align="texttop" width="93" height="19" src="https://img.shields.io/badge/%E4%B8%AD%E6%96%87-%E5%AE%89%E8%A3%85%E6%8C%87%E5%8D%97-0969DA?style=plastic&labelColor=555" alt="简体中文安装指南" /></a> <a href="https://github.com/St0ff3l/fileterm/blob/main/docs/installation/en-US.md"><img align="texttop" width="165" height="19" src="https://img.shields.io/badge/English-Installation_Guide-0969DA?style=plastic&labelColor=555" alt="English Installation Guide" /></a>

- **macOS**：提供 Apple Silicon（arm64）和 Intel（x64）安装包。
- **Windows**：提供 x64 与 ARM64 NSIS 安装包和免安装 portable `.exe`；已安装版本会下载对应架构的更新包、验签并在重启后更新。
- **Linux**：x86_64 与 arm64 提供 `.deb`、`.rpm` 和 `.AppImage`；另提供 Pacman `.pkg.tar.zst`：x86_64 适用于 Arch 系，aarch64 适用于 Arch Linux ARM。

### Linux 安装包

所有 Linux 包都带有 FileTerm 启动器、应用图标、AppStream 元数据和 MIT 许可证。`.deb`、`.rpm`、Pacman 包会声明运行时依赖，由系统包管理器安装；RPM 包需要发行版提供 WebKitGTK 4.1 与 OpenSSL 3。AppImage 无需安装，可直接运行，并提供 `.zsync` 文件供 AppImageUpdate 差量更新；它使用随包依赖，但仍要求系统 glibc 与 Ubuntu 22.04 构建基线兼容。

| 格式           | 架构与适用系统                                                                  | 安装或运行                                                                                                                                |
| -------------- | ------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| `.AppImage`    | x86_64、arm64；适用于支持 AppImage 的主流 Linux 桌面发行版                      | `chmod +x FileTerm-*-linux-<架构>.AppImage && ./FileTerm-*-linux-<架构>.AppImage`                                                         |
| `.deb`         | x86_64、arm64；Debian、Ubuntu 及其衍生版                                        | `sudo apt install ./FileTerm-<版本>-linux-<架构>.deb`                                                                                     |
| `.rpm`         | x86_64、arm64；Fedora、openSUSE 等提供 WebKitGTK 4.1 与 OpenSSL 3 的 RPM 发行版 | Fedora 使用 `sudo dnf install ./FileTerm-<版本>-linux-<架构>.rpm`；openSUSE 使用 `sudo zypper install ./FileTerm-<版本>-linux-<架构>.rpm` |
| `.pkg.tar.zst` | x86_64；Arch Linux、Manjaro、EndeavourOS 等 Arch 系；aarch64；Arch Linux ARM    | `sudo pacman -U ./FileTerm-<版本>-linux-<架构>.pkg.tar.zst`                                                                               |

Arch Linux 官方发行版目前仅支持 x86_64；ARM64 包面向独立的 Arch Linux ARM 发行版，不能在 x86_64 系统上安装。下载时选择对应的 `linux-x86_64` 或 `linux-arm64` 资产。AppImage 若不能双击启动，可在终端为对应架构的文件执行 `chmod +x` 后运行。

首次启动时，中文系统语言环境默认显示中文，其他语言环境默认显示英文。可以在设置中手动切换语言；已保存的选择会在之后的启动中优先使用。

Windows、macOS 与受支持的 Linux AppImage/DEB/RPM 使用签名的应用内更新。AppImage 需放在可写目录，DEB/RPM 安装可能要求管理员授权；Pacman 包与不受支持的安装方式仍打开对应的 GitHub Release。首次运行要求及旧 AppImage 的 EGL 临时处理方法见安装指南。

需要从源码运行或参与开发？请继续阅读 [从源码开始](#从源码开始)。

## Docker 原生网页版

将 FileTerm 作为原生 Web 应用（`fileterm-web` + React 前端，无需 Xvfb/noVNC）部署到服务器，即可在浏览器中使用完整工作台。见 [Docker 部署指南](apps/tauri/web/README.md)。

## FileTerm 是什么

FileTerm 面向开发者和运维人员的日常远程工作：将远程终端、文件管理、传输任务和连接配置集中到同一个桌面工作区。

- 使用 SSH 时，终端与 SFTP 文件面板自然联动。
- 使用 FTP/FTPS 时，界面直接进入专注文件操作的工作流。
- 桌面端可从首页或 SSH 文件面板打开「版本控制」，操作本机或服务器上的 Git 仓库和 SVN 工作副本。请在文件所在机器安装相应的命令行工具。保存 SVN 仓库连接后还可浏览目录、查看历史、导出和检出。
- 多个连接以标签页并行运行，互不打断。
- 上传、下载、进度与错误统一进入传输任务中心。
- 连接配置、工作区状态和主题体验均为长期使用设计。

正式版聚焦最常用的 `SSH / SFTP / FTP / FTPS` 工作流：把远程终端、文件操作和传输任务做稳、做顺、做漂亮。

## 核心能力

| 能力              | 说明                                                                              |
| ----------------- | --------------------------------------------------------------------------------- |
| SSH 连接管理      | 新增、编辑、删除 SSH 配置；支持文件夹分组和 JSON 持久化。                         |
| FTP/FTPS 连接管理 | 使用独立于 SSH 的连接模型，支持安全 FTP 传输。                                    |
| SSH 终端          | 基于 xterm.js，支持输入输出、自适应尺寸、搜索、剪贴板互通和悬浮命令输入条。       |
| SFTP 文件管理     | 支持远程目录浏览、读写、新建、删除、重命名和权限修改。                            |
| FTP/FTPS 文件管理 | 提供 FTP/FTPS 会话、远程目录浏览、文件操作与可恢复传输。                          |
| 文件编辑器        | 基于 Monaco Editor 的双栏文件树与编辑区，支持语法高亮、查找替换、编码和语言切换。 |
| 终端目录同步      | SSH 终端当前工作目录可与文件管理器双向同步。                                      |
| Root 权限同步     | 感知终端中的 `sudo` / `su`，让文件管理器同步对应权限上下文。                      |
| 虚拟文件列表      | 通过虚拟滚动高效展示大型远程目录。                                                |
| 传输任务中心      | 统一管理上传、下载、断点续传、进度、速度、取消及文件夹递归传输。                  |
| 工作区标签        | 支持多标签并行连接、断开、重连、状态持久化和标签切换动效。                        |
| 命令模板          | 支持快捷命令、文件夹分组、参数占位符和一键发送。                                  |
| 主题与桌面壳      | 支持深色/浅色主题、侧栏、文件抽屉、焦点模式和独立管理窗口。                       |

## 技术栈

| Desktop  | Renderer     | Language          | Terminal | Editor        | Protocols                             | Tooling                |
| -------- | ------------ | ----------------- | -------- | ------------- | ------------------------------------- | ---------------------- |
| Tauri v2 | React + Vite | Rust + TypeScript | xterm.js | Monaco Editor | russh/russh-sftp + suppaftp + tokio-* | Cargo + npm workspaces |

```txt
renderer UI    -> React workspace, tabs, files, terminal
Tauri bridge   -> typed Rust command/event boundary
Rust services  -> session lifecycle, storage, update and protocol services
protocols      -> russh SSH/SFTP, FTP/FTPS, Telnet and Serial adapters
theme system   -> tokens -> vars -> skins -> terminal colors
```

## 架构原则

默认桌面端仍为 Tauri（`npm run dev`、`npm run build`）。[GPUI 客户端](./docs/plans/active/gpui-frontend.md)在仓库根目录使用 `cargo run` 独立启动，使用 `npm run build:gpui` 构建。两端在各自进程中调用共享的 Rust 服务，默认使用独立数据目录。下图描述 Tauri。

```txt
Renderer UI
  -> Application State
    -> Tauri API bridge
      -> Rust commands/events
        -> Desktop services
          -> Session workers
            -> Protocol clients
```

- `packages/core` 是领域模型的 single source of truth。
- Renderer 不直接访问 SSH、SFTP、FTP/FTPS protocol clients。
- 所有系统能力必须通过 `Rust commands/events -> tauri-api.ts -> renderer` 暴露。
- SSH/SFTP 与 FTP/FTPS 在 controller/protocol 层保持分离。
- 传输进度统一进入 transfer system，不在组件中分散维护。

完整架构说明见 [docs/architecture.md](./docs/architecture.md)。

## 从源码开始

### 环境要求

- Node.js >= 22.12.0
- npm
- Rustup，工具链由 `apps/gpui/rust-toolchain.toml` 指定。Windows 构建还需要 MSVC 和 NASM。

现有 Linux 发布流程在 Ubuntu/Debian 上还需要 GTK 与 WebKit。

```bash
# Ubuntu 24.04 及以上
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf build-essential libssl-dev

# Ubuntu 22.04 请将 4.1 替换为 4.0
```

`cargo run --locked` 需要本地图形会话。如需使用空白连接库预览迁移版，将 `FILETERM_DATA_DIR` 设为独立的绝对目录。

### 安装与启动

```bash
npm install
cargo run
# GPUI 测试和发布构建：
cd apps/gpui
cargo test --locked
cargo build --release --locked
```

Windows 需将 NASM 加入 PATH。若安装在默认用户目录，先在 PowerShell 执行 `$env:Path += ";$env:LOCALAPPDATA\bin\NASM"`。

### 根目录命令

```bash
npm run dev -w @fileterm/tauri
npm run build -w @fileterm/tauri
docker compose -f apps/tauri/web/compose.yaml up -d
npm run test:tauri   # 共享 Rust 服务与原版回归测试
npm run typecheck
npm run release:mac
npm run release:win
npm run release:linux
```

### 发布与更新

- 推送位于 `release/*` 分支提交上的 `vX.Y.Z` tag，会运行 Tauri 专用 Release Action，发布 macOS arm64/x64 DMG、Windows x64/arm64 NSIS 安装包和便携版，以及 Linux x86_64/arm64 `.deb`、`.rpm`、`.AppImage` 和 Arch x86_64/Arch Linux ARM aarch64 `.pkg.tar.zst` 包。
- Windows Action 为两种架构分别生成带签名的 NSIS 安装器、免安装 `*-windows-x64-portable.exe` / `*-windows-arm64-portable.exe` 和 `.sig` 文件，再合并到含架构专属更新条目的 `latest.json`；客户端按自身架构验签更新。portable 版本不写入安装器注册信息，配置保存到可执行文件旁的 `config/` 文件夹，首次运行空目录时会迁移已有安装版配置，运行前仍需系统已有 WebView2 Runtime。凭据加密仍绑定当前 Windows 设备，复制到另一台电脑后需重新配置凭据。
- 「设置 → 应用更新 → 下载线路」默认仅 GitHub。选择自动择优或固定代理后，可测速和管理 HTTPS 前缀。发布工作流用现有 Tauri 密钥签署合并后的 `latest.json`，必须同时发布原文和 `latest.json.sig`。手动签署安装包时传入 `--app-version` 和不含 v 的版本号。代理独立检查需要新版已签名清单，旧版仍需直连核验。
- 仓库需要配置 GitHub Actions Secret `TAURI_SIGNING_PRIVATE_KEY`。它是 Tauri updater 私钥内容，只能保存为 GitHub Secret，绝不能提交到仓库。
- macOS 发行包保留 ad hoc 签名（不使用 Apple Developer 证书或公证），应用内 updater 验证独立签名的更新归档，备份旧应用后安装并重启；首次下载运行或系统拦截新版时仍可能需要在“隐私与安全性”中手动放行。
- Linux AppImage/DEB/RPM 在最终重打包后生成 `.sig`，统一 `latest.json` 按架构与包格式提供独立更新条目。AppImage 重打包时移除需与宿主机 Mesa/EGL 配套的图形库；Pacman 包继续使用发布页更新。

## 仓库结构

```txt
fileterm/
  apps/
    tauri/                   # Tauri + Rust desktop app
      src/
        bridge/              # typed Tauri command/event API
        renderer/            # React workspace UI
      src-tauri/             # Tauri IPC, desktop windows and Web server
  crates/
    fileterm-core/           # shared domain rules
    fileterm-runtime/        # commands, sessions, services and storage
  packages/
    core/                    # domain types
    storage/                 # repository abstractions
    shared/                  # shared constants and utilities
  docs/
    architecture.md          # architecture map
    roadmap.md               # product roadmap
    plans/                   # active and completed execution plans
    decisions/               # architecture decisions
    quality/                 # quality and release checks
  AGENTS.md                  # map for human and AI collaborators
```

## 路线图

正式版后的演进重点：

1. 持续提升 `SSH / SFTP / FTP / FTPS` 主链路的稳定性与可用性。
2. 继续拆分 Tauri workspace、session service 和 renderer 的职责，进一步明确分层边界。
3. 将领域类型继续收敛到 `packages/core`。
4. 持续完善传输任务、错误提示、主题、终端输入、文件抽屉和桌面壳体验。
5. 维护 macOS、Windows 与 Linux 正式版的分发和发布质量。

完整计划见 [docs/roadmap.md](./docs/roadmap.md)。

## 开源组件

- [xterm.js](https://xtermjs.org/)：用于 SSH 终端渲染、输入输出和窗口尺寸适配。
- [Monaco Editor](https://microsoft.github.io/monaco-editor/)：用于文件编辑、语法高亮和查找替换。
- 随应用分发的字体和图标字体：许可证与来源见 [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)。

## 参与贡献

仓库把代码库本身作为记录系统：

- [AGENTS.md](./AGENTS.md) 是协作入口地图。
- [docs/architecture.md](./docs/architecture.md) 记录稳定的架构事实。
- [docs/plans/active](./docs/plans/active) 存放跨层进行中的计划。
- [docs/decisions](./docs/decisions) 记录已确认的架构选择。
- [.agents/extensions](./.agents/extensions) 存放功能草案与扩展设计。

如果计划贡献较大的功能，建议先补充一份 active plan，再开始编码。

## 贡献者

感谢每一位让 FileTerm 变得更好的贡献者。

<table>
  <tr>
    <td align="center" width="180">
      <a href="https://github.com/St0ff3l">
        <img src="https://avatars.githubusercontent.com/St0ff3l?s=120" width="72" height="72" alt="St0ff3l" />
        <br />
        <sub><b>St0ff3l</b></sub>
      </a>
    </td>
    <td>构建了 Rust/Tauri 后端核心，打通 command/event、会话控制、文件能力与工作区状态等核心链路。</td>
  </tr>
  <tr>
    <td align="center" width="180">
      <a href="https://github.com/Flashhhhhhzj">
        <img src="https://avatars.githubusercontent.com/Flashhhhhhzj?s=120" width="72" height="72" alt="Flashhhhhhzj" />
        <br />
        <sub><b>Flashhhhhhzj</b></sub>
      </a>
    </td>
    <td>重构并设计前端样式，统一设计语言，推动主题 token、组件皮肤和整体视觉体验成形。</td>
  </tr>
</table>

## 社区交流

扫码加入 **FileTerm** 微信交流群，与开发者和其他用户交流使用体验、问题反馈与后续版本动态。

也可加入 QQ 群：`534418986`。

![FileTerm 微信交流群二维码](./docs/assets/fileterm-wechat-group-qr.png)

## 支持项目

如果 FileTerm 对你有帮助，欢迎到 [GitHub](https://github.com/St0ff3l/fileterm) 点亮 Star：

<a href="https://github.com/St0ff3l/fileterm/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/St0ff3l/fileterm?style=plastic&logo=github&label=Star%20FileTerm"></a>

## 开源协议

FileTerm 源代码使用 [MIT License](./LICENSE) 开源；随应用分发的字体和图标字体遵循各自许可证，详见 [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)。

<p align="right"><a href="#readme-top">回到顶部</a></p>
