# FileTerm Agent Guide

FileTerm 的 GPUI 桌面端位于 `apps/gpui`，Tauri 桌面端和 Docker Web 版共用 `apps/tauri`。不得重新引入已移除的 Electron 目录、依赖、脚本或 CI 配置。

## 工作范围与 Git

- 默认直接在用户打开或指定的项目目录工作；仅在用户明确要求时使用 worktree。切换分支前检查并保留未提交修改，不覆盖用户工作。
- 新分支按任务选择 `feat/`、`fix/`、`chore/`、`docs/`、`release/<version>`；小写 kebab-case，不默认使用 `codex/`。
- PR 默认使用普通 Merge（Create a merge commit）；用户明确指定时才使用其他策略。
- 修复、创建 PR 或合并 PR 不表示 Issue 已解决。使用 `Refs #123` / `Related to #123`，禁止自动关闭关键词；仅在用户明确确认发布并验证通过且允许关闭后关闭 Issue。
- 在已授权范围内完成实现、验证和必要修复；只在缺少关键输入或需要超出授权范围时询问。完成报告说明改动、验证结果与未验证项。
- 桌面 UI 验证先区分运行端。GPUI 在 `apps/gpui` 下运行 `cargo run --locked`，核对当前工作区的 fileterm-gpui 可执行文件、工作目录、日志和窗口版本，无需 Vite。以下 Vite 和应用标识检查适用于 Tauri。macOS 的 Tauri 开发进程是小写 `fileterm`（`apps/tauri/src-tauri/target/debug/fileterm`）；先核对进程路径、工作目录、Vite 端口和页面版本。不要用可能自动启动应用的名称/包 ID 查询探测窗口：`FileTerm Dev` / `com.fileterm.desktop.dev` 可能启动旧 `.app`，小写 `fileterm` 也可能被忽略大小写后匹配到 `/Applications/FileTerm.app`。工具无法精确绑定当前未打包进程时，停止桌面操作并报告，不启动其他版本代替验证；详见 [开发版识别与预览](docs/quality/desktop-ui-preview.md)。

## 双桌面端开发

- 新功能和缺陷修复默认同时覆盖 Tauri 与 GPUI。动手前定位两端入口、调用链和共享服务。若用户明确限定单端，或能力仅在某端存在，说明适用范围并核对另一端不受影响。
- 共用逻辑优先在 `crates/fileterm-runtime` 修一次。两端分别核对参数、事件、状态回写、保存与错误处理。保持各自的启动、构建、配置、数据目录和更新通道独立。涉及 Tauri 共用 renderer 时同时检查 Docker Web。
- 界面和交互改动以同一数据和状态对照布局、主题、动效、键盘及鼠标操作。涉及区域预览的场景同步更新两端截图和索引。共享服务测试不能代替两端入口验证，已有正确实现可复用原测试。交付时分别列出两端验证结果、差异和未验证项。

## 按任务读取

只读取当前任务需要的资料；小修正不要求先读全部文档。

| 任务                                                           | 入口                                                                                                                                                                       |
| -------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 跨 Rust / bridge / renderer / packages 层，或改变服务边界      | [架构](docs/architecture.md) 与相关 [进行中计划](docs/plans/active/)                                                                                                       |
| GPUI 原生界面、控件、主题、字体、菜单、窗口                    | 必读 [GPUI 组件](.agents/skills/fileterm-gpui-components/SKILL.md)                                                                                                         |
| GPUI 界面迁移、视觉与交互对照、还原偏差                        | 同时读 [GPUI 界面还原](.agents/skills/fileterm-gpui-parity/SKILL.md)                                                                                                       |
| React/TSX、组件 CSS、主题、控件或独立窗口 UI                   | [通用组件 skill](.agents/skills/fileterm-common-components/SKILL.md)；视觉设计另见 [设计规范](docs/design.md)                                                              |
| 输入框、下拉框、按钮、菜单和分段选项的尺寸、对齐和缩放回归     | [控件对齐 skill](.agents/skills/fileterm-control-alignment/SKILL.md)、[GPUI 清单](docs/quality/gpui-control-inventory.md)与[Tauri 清单](docs/quality/control-inventory.md) |
| 平台差异、原生窗口/菜单、快捷键、终端手势/字体                 | [跨平台 skill](.agents/skills/fileterm-multiplatform-desktop/SKILL.md)                                                                                                     |
| FileTerm 应用图标、Dock、任务栏、Linux 启动器、tray 与尺寸问题 | [应用图标 skill](.agents/skills/fileterm-app-icons/SKILL.md)；[平台约束](docs/quality/agent-platform-contracts.md)                                                         |
| SSH 平台探测、CWD、sudo/root、凭据与旧 Comware                 | [平台与协议约束](docs/quality/agent-platform-contracts.md)                                                                                                                 |
| 运行或截图验证桌面 UI                                          | [开发版识别与预览](docs/quality/desktop-ui-preview.md)                                                                                                                     |
| UI/UX 方案、配色/布局探索或体验审查                            | [设计检索 skill](.agents/skills/ui-ux-pro-max/SKILL.md)                                                                                                                    |
| 版本说明、tag、Release 与发布流水线                            | [发布 skill](.agents/skills/fileterm-release/SKILL.md)                                                                                                                     |
| 阶段目标 / 隐藏入口 / 架构决策                                 | [路线图](docs/roadmap.md)、[隐藏功能](docs/hidden-features.md)、[决策](docs/decisions/)                                                                                    |

## 架构与数据边界

- `packages/core` 是领域类型的唯一来源；存储抽象在 `packages/storage`，共享常量在 `packages/shared`。
- 系统能力统一走 `Rust commands/events → apps/tauri/src/bridge/tauri-api.ts → renderer`；renderer 不直接访问协议 clients。新窗口先定义 IPC 边界。
- SSH/SFTP 与 FTP 在 controller/protocol 层保持分离。Transfer 进度进入 Rust transfer service；会话事件由 workspace runtime 统一分发。
- CWD 与 sudo/root 状态从底层会话流解析，经 runtime 同步文件管理器；禁止 UI 轮询或直接探测路径。POSIX 注入与 CRLF 归一化遵守平台与协议约束。
- 连接 `group` 与 `parentId` 双向同步，存储层负责自愈。凭据存储保持既定策略，不重新引入 safeStorage 或系统钥匙串弹窗。
- 图标、字体和基础样式随应用离线打包，不从 CDN 动态加载。

## 命名与文件规模

- TS/TSX 业务文件使用 kebab-case，Rust 文件/模块使用 snake_case。
- 新增或抽离的 Rust crate 用 `crates/fileterm-<职责>/`，目录与 Cargo 包名一致。共享核心不带框架后缀，不直接依赖 GPUI 或 Tauri。专属适配按实际运行端加 `-gpui`、`-tauri` 或 `-web`，例如 `fileterm-terminal-gpui`。Docker 浏览器端用 `-web`，与 Tauri 共用的逻辑不因位于 `apps/tauri` 就加 `-tauri`。
- 同目录并存多端实现时，按职责分组为 `clipboard/{mod,gpui,tauri,web}.rs`，或沿用同级文件形式 `clipboard_gpui.rs`、`clipboard_tauri.rs`、`clipboard_web.rs`。共享文件用无后缀名。上层目录或 crate 已明确运行端时不重复加后缀。按实际需要拆分，不为命名新建空模块或批量改名。
- 修改的源文件在改动前或后超过 1000 行时，直接按职责拆分，业务代码单文件目标不超过 800 行；无需为拆分另行确认。
- 豁免：CSS、i18n 字典、类型/常量聚合、生成代码、vendor、测试与文档。数据中心型文件不受 800 行限制，超过 3000 行建议按域拆分并保持 re-export。
- 同模块拆分文件放在自己的目录内，Rust 用 `mod.rs` 保持 facade；不把 `ai_*.rs` / `mcp_*.rs` 等堆在父目录。临时 `include!` 也从模块目录 facade 引入。
- 拆分报告说明前后行数、豁免情况、职责模块与验证；不做机械均分。

## Tauri 与 Docker Web Renderer 约束

- 复用现有组件。新公共视觉组件放 `apps/tauri/src/renderer/components/common/<name>/`，CSS 共址；业务组件放 `features/<feature>/`。`features/common/` 保留行为工具、辅助组件与兼容导出；`styles/features/` 是旧样式迁移区。
- 主题值按 `--ref-* → semantic.css 语义变量 → 组件 CSS` 流动；布局与主题颜色分开。公共控件与验收规则以通用组件 skill 为准。
- 表单下拉使用 `DropdownSelect`，破坏性操作使用 `ConfirmActionDialog`，新增纵向滚动默认使用 `VerticalScrollbar`。
- 语言选择器名称保持本地自称（如 `简体中文`、`English`、`한국어`），不随当前界面语言翻译。

## 质量门禁

代码改动需通过以下项目门禁；纯文档/skill 指令改动检查格式、引用和 skill 结构，无需运行应用全量测试。失败后修复本次改动引入的问题，重跑受影响检查；报告已有失败或无法运行的检查。

| 门禁               | 仓库根目录命令                                                                                                      |
| ------------------ | ------------------------------------------------------------------------------------------------------------------- |
| 类型               | `npm run typecheck`（共享包与 Tauri；仅 renderer 可用 `npm run typecheck -w @fileterm/tauri` 定位）                 |
| 静态               | `npm run lint`                                                                                                      |
| 格式               | `npx prettier --check apps/tauri packages/core packages/shared packages/storage`                                    |
| Renderer 测试      | `npm run test:renderer -w @fileterm/tauri`                                                                          |
| Rust/contract 测试 | `npm run test:tauri`                                                                                                |
| Rust 静态          | `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --locked --all-targets --all-features -- -D warnings` |

GPUI 或共享代码变更还要在根目录运行 `npm run test:gpui`，再在 `apps/gpui` 下运行 `cargo fmt --check`、`cargo clippy --locked --all-targets --all-features --no-deps -- -D warnings` 和 `cargo build --locked`。使用该目录的 `rust-toolchain.toml`。CI 的 `gpui-quality` 分别检查 macOS、Windows 和 Linux 的构建和测试，结果计入 `validate`。

`pre-commit` 运行 lint-staged（脚本、TS、JSON、Markdown、CSS、YAML 等暂存文件）；`pre-push` 只运行 `npm run typecheck`，不代替其他门禁。CI 实际覆盖以 `.github/workflows/ci.yml` 为准。

- 每次按用户要求测试后，更新根目录本机记录 `LOCAL_TEST_TOOLS.md`：记录日期、目标、方法和结果，以及新增或复用的工具、依赖、运行时、设备、测试数据、配置和产物；尽量注明版本、位置、运行状态及清理影响。没有新增内容也记录方法和结果，不记录密钥或个人隐私。
- 按用户要求清理测试工具、依赖、数据或产物后，记录清理日期、实际移除和保留的内容、位置、相关配置及剩余影响；部分清理或失败时记录实际结果。
- `LOCAL_TEST_TOOLS.md` 是本机记录，必须由根目录 `.gitignore` 忽略，不纳入提交；文件或忽略规则缺失时分别重新创建或补充。

## 文档与发布

- 架构事实放 `docs/architecture.md`，设计放 `docs/design.md`，阶段目标放 `docs/roadmap.md`，质量/回归放 `docs/quality/`，决策放 `docs/decisions/`。
- 跨文件或跨层任务的计划放 `docs/plans/active/`，完成后移到 `completed/`；已有相关计划优先更新。`.agents/` 放协作草案、扩展设计与 skills，不放生产运行代码。
- 项目 skills 统一放 `.agents/skills/`，不写回 `.codex/`。
- 版本只改根 `package.json` 后立即 `npm run sync:version`。日常改动与版本说明经 PR 合入 main；`release/<version>` 从最新 main 创建，保持不可变。
- 发布说明在 `docs/release-notes/release-notes-<version>.md`；`v<version>` tag 与同步版本一致且指向 `origin/release/*` 中的提交。GitHub 自动生成区由 workflow 的 `--notes` 与 `--generate-notes` 保留，不手写。
