# FileTerm 原生 GPUI 前端迁移

优先验收首页和成功连接后的工作区。原生窗口直接使用现有 Rust 服务、配置格式、事件和终端流。根目录 `npm run dev` 与 `npm run build` 分别启动和构建 GPUI，旧前端仍用于对照和发布回归。

## 首批验收

- 首页按原版检查标签栏、导航、欢迎区、统计、最近使用、全部连接、空态和窄窗口。连接管理器和独立编辑器需要核对分组、筛选、表单、协议切换与保存回读。
- 在同一份会话数据下，核对连接状态、侧栏监控、进程排序、网络曲线、终端字格与光标、命令栏、文件区、传输条。切换选中项后检查颜色与边界，收起文件区后终端应占满可用高度，展开后恢复原位置。
- 检查输入法组合、复制粘贴、查找、目录跟随、双栏文件操作、切换标签和锁定。会话模拟数据测试与真实 PTY 测试方法见[开发版识别与预览](../../quality/desktop-ui-preview.md)。

## 后续验证与迁移

- 继续对照原版的终端分屏、系统详情、文件权限与归档、提权交互、隧道创建和监控指标排序。用明确授权的 SSH/SFTP、FTP、Telnet 和串口环境验证实际连接与传输，覆盖断线和重连。
- 继续迁移远程桌面、设置、多服务器管理、AI 上下文及其他独立窗口。核对 Windows、macOS、Linux 的缩放、原生菜单、按键和字体后再切换发布与打包链。

## 2026-12-29 源码基准与验收矩阵

原版取迁移前提交 `9d94149c`，与 `c888e4f8` 工作树中的 renderer 对照无差异。GPUI 以 `feat/migrate-to-gpui` 的 `c888e4f8` 加本机未提交改动为准。当前处于第一阶段。下表中静态通过只指所列子项经过编译和自动化检查，所有项目均待实际验收。未列出验证结果的入口均为未检查。

| 页面                   | 当前代码与证据                                        | 未完成或待验收                                       |
| ---------------------- | ----------------------------------------------------- | ---------------------------------------------------- |
| 首页、工作区与标签栏   | overview、chrome、tabs 已实现部分。布局与悬停测试通过 | 入场、标签增删排序、快捷键、跨窗口焦点               |
| 连接管理、表单         | manager、editor 已实现部分。分段、缩放与保存测试通过  | 全部协议字段、测试连接、凭据交互、分组拖拽           |
| 命令管理               | commands 有增删改移测试                               | 独立窗口实测、变量、批量操作                         |
| 代理、隧道、密钥       | library 抽屉入口测试通过                              | 表单生命周期、实际连接、转发规则与安全提示           |
| 后台、记录、传输       | library 有列表与操作                                  | 筛选、排序、取消、重试、进度与错误                   |
| 设置                   | settings 切页、筛选、偏好持久化测试通过               | 自定义变体、预设切换视觉、各设置项即时生效、重启回读 |
| 终端                   | 独立色板、分屏、快捷键与选区部分静态通过              | 分屏、查找、IME、字体、滚动、PTY、快捷键             |
| 文件管理、文件传输     | 会话文件面板、权限矩阵与独立双栏复制部分静态通过      | 右键菜单、跨主机、权限、拖放、同步目录与进度实测     |
| 服务器监控、主机工具   | 监控、主机工具、多服务器和拓扑部分静态通过            | 多服务器、排序、曲线、指标配置                       |
| 远程桌面、AI 侧栏      | 远程桌面、纯对话、历史与终端引用部分静态通过          | RDP/VNC 画面输入、AI 上下文与审批                    |
| 锁屏、更新、通知、串口 | 部分入口存在                                          | 生命周期、错误反馈、设备与平台差异                   |

### 本轮源码变更

- 共用分段控件负责覆盖文字的裁剪与中断续动。编辑连接和路由的操作继续使用原有回调。协议切换和垂直导航复用同一个位置插值函数。键盘、不同缩放下的逐帧裁剪仍待复核。
- 从 `packages/core` 同步四份基准配置，命令为 `node apps/tauri/scripts/sync-gpui-themes.mjs`。直接读取六组 iTerm2 主题的十二份 CSS。单测核对两种变体、字体保留、Dracula 混色与 Rust 配置反序列化。终端按独立主题解析 ANSI、光标、搜索命中、滚动尺和选区。
- 文件编辑器已接入本地和远程读写服务。使用独立 GPUI 编辑器、行号、查找、换行切换、快捷保存及关闭保护。保存前回读只能发现回读时已经发生的更改。接入编码重载、换行格式和编辑菜单。语言模式、完整菜单和真实远程保存尚待核对。
- 主窗口与独立管理器共享数据。菜单入口由 `chrome/menubar.rs` 调用，管理器回调显式传递页面类型，连接操作回到主窗口。命令、代理、隧道与文件窗口共用 `form_window.rs`，连接表单保留已有创建链路。所有窗口均待原生平台实测。

### 多服务器模式

- 参照 workspace-mode-settings-panel、host-rail、host-groups、server-management-sidebar 及 server-management-overview。已接入模式预览、间隔偏好、目录折叠、连接状态过滤、主机记忆、分组标签快捷键和右侧监控。待查窄屏、后台会话、临时会话与多窗状态。
- 总览使用共享的搜索框、下拉选择、分段选项、连接树、会话指标源、菜单和滚动条。已接入卡片、列表、目录、标签、状态筛选、自然排序和详情栏。批量操作、拖动排序、悬停与尺寸仍待对照。未进行原生窗口验收。
- 虚拟窗口及模型测试覆盖模式切换、间隔保留、主机分组、在线条件、视图切换、临时排序、文件夹过滤和侧栏折叠。Windows 在 GPUI 子目录运行 cargo test --locked，91 项通过、2 项忽略。

### 拓扑画板与服务器记录

- 依照 server-topology-model、server-topology-page、node-card、use-node-drag、topology-canvas-viewport 和 server-insights-store 实现手动节点、三档尺寸、指标显隐及排序、节点拖动与键盘移动、备注、手动连线、代理和跳板关系、画布缩放与平移。GPUI 使用 Rust UI 状态存储。WebView localStorage 原有画板尚未迁移。服务状态、连线直接选中、菜单、错误恢复、触控板及像素细节待查。
- 复用会话指标与 UI 状态键，配置延时写入，保留最近 12 次连接结果。仅在失败行有明确前缀时记录摘要。Windows 虚拟测试及模型验证 97 通过、2 忽略。未发起真实连接。

### 原生远程桌面接入计划

1. 分离 Tauri 窗口和已有远程桌面协议的编译条件，维持 Web 端禁止打开、后台与分屏限制。保留协议验证、会话生命周期及信任交互。
2. 在 Rust 命令边界复用既有帧通知、会话代数和输入校验。GPUI 使用软件解码图像并映射坐标。验证帧更新、断开、重连、键盘与只读。
3. 补查工具栏、分辨率和缩放、全屏、剪贴板、声音、文件夹、跨屏、窗口快捷键和平台行为。实机操作留到统一验收。

### 独立窗口

基准为 `src-tauri/src/lib/windows.rs`、`platform.rs` 与 `window_geometry.rs`。逐项核对 renderer 调用点、bridge 参数、重复打开、主窗锁定、焦点归还、缩放、关闭与退出清理。

| 原版标识           | 尺寸 / 最小尺寸     | GPUI 状态                                                                                                        |
| ------------------ | ------------------- | ---------------------------------------------------------------------------------------------------------------- |
| main               | 按显示器及记忆尺寸  | 已实现部分，待实测                                                                                               |
| connection-manager | 860×680 / 760×520   | 菜单打开独立管理器，侧栏保留页面导航。双窗口同时打开、同类复用、关闭与主页面保留测试通过。搜索和滚动状态仍需分离 |
| command-manager    | 860×680 / 760×620   | 菜单打开独立管理器，侧栏保留页面导航。双窗口同时打开、同类复用、关闭与主页面保留测试通过。搜索和滚动状态仍需分离 |
| connection-form    | 860×680 / 760×620   | 已有独立窗口。按父窗口居中与工作区裁切测试通过，待核对复用、切换目标与焦点                                       |
| command-form       | 860×680 / 760×620   | 改为独立窗口，按种类复用。新建、编辑、关闭、保存失败与异步回写待实测                                             |
| proxy-form         | 860×680 / 760×620   | 改为独立窗口，按种类复用。新建、编辑、关闭、保存失败与异步回写待实测                                             |
| tunnel-form        | 860×680 / 760×620   | 改为独立窗口，按种类复用。新建、编辑、关闭、保存失败与异步回写待实测                                             |
| file-editor        | 1220×780 / 1040×620 | 按来源、标签和路径分别打开或复用。关闭保护、本地 BOM 与冲突测试通过，远程读写待实测                              |

### 公共组件

| 原版组件                         | 当前状态                                                       |
| -------------------------------- | -------------------------------------------------------------- |
| button                           | 操作与图标圆角已接入部分调用方，继续核对尺寸、状态与其余入口   |
| card                             | 未检查                                                         |
| confirm-action-dialog            | ui/confirm 已共用，待验焦点、按钮与退场                        |
| dialog                           | 待核对遮罩、焦点、进出动画                                     |
| dropdown-select                  | ui/select 已共用常规与紧凑选择器，方向键测试通过，菜单动画待核 |
| feedback-bubble                  | 未检查                                                         |
| icon-label                       | 未检查                                                         |
| input                            | 需核对中性焦点环及复合输入                                     |
| manager-sort-header              | 五页共用 ui/select，键盘切换及后台行高已测，菜单视觉待核       |
| material-icon                    | 未检查                                                         |
| panel-action-button              | 拓扑共用 32px 面板按钮，SSH 路由待核                           |
| segmented-control                | 连接、路由及仪表盘复用，键盘和滑块裁剪单测通过，缩放待实测     |
| selection-indicator              | 共用中断续动逻辑，几何测试通过                                 |
| sensitive-input-dialog           | 未检查                                                         |
| sidebar-toggle                   | 未检查                                                         |
| sidebar-update-hint              | 未检查                                                         |
| subtab-bar                       | 未检查                                                         |
| table-column-resizer             | 未检查                                                         |
| tag-input                        | 未检查                                                         |
| toggle-switch                    | 远程桌面设置与文件夹复用，指针、键盘、禁用和滑块尺寸单测通过   |
| transfer-sidebar-setting-control | 未检查                                                         |

### 主题与动画

`styles/tokens/foundations.css`、`semantic.css` 与主题 CSS，经 `app/theme-config.ts` 和 `packages/core/src/index.ts` 核对。GPUI 的 `ui.rs`、`ui/theme.rs`、`ui/terminal.rs` 处理内置主题、紧凑皮肤的部分派生色、十六进制覆盖与终端颜色。待核对非十六进制覆盖、透明效果、控件局部覆盖、跨窗口主题刷新与系统变体。

下表按 CSS 源文件枚举关键帧及过渡。数量为源码声明数，不代表已迁移。除首页悬停、抽屉和分段控件已部分实现外，逐项覆盖仍待检查。

| 原版 CSS                                                                    | 关键帧                                                                                               | transition 声明 |
| --------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- | --------------- |
| `components/common/button/button.css`                                       | ft-btn-spin                                                                                          | 3               |
| `components/common/card/card.css`                                           | —                                                                                                    | 1               |
| `components/common/confirm-action-dialog/confirm-action-dialog.css`         | —                                                                                                    | 2               |
| `components/common/dialog/dialog.css`                                       | ft-dialog-fade-in, ft-dialog-pop-in, ft-dialog-fade-out, ft-dialog-pop-out                           | 0               |
| `components/common/dialog/form-dialog.css`                                  | —                                                                                                    | 1               |
| `components/common/dropdown-select/dropdown-select.css`                     | ft-dropdown-fade-in, ft-dropdown-reduced-fade-in, ft-dropdown-fade-out, ft-dropdown-reduced-fade-out | 6               |
| `components/common/feedback-bubble/feedback-bubble.css`                     | feedback-bubble-enter, feedback-bubble-exit                                                          | 1               |
| `components/common/input/input.css`                                         | —                                                                                                    | 2               |
| `components/common/segmented-control/segmented-control.css`                 | —                                                                                                    | 2               |
| `components/common/sidebar-update-hint/sidebar-update-hint.css`             | —                                                                                                    | 1               |
| `components/common/subtab-bar/subtab-bar.css`                               | —                                                                                                    | 1               |
| `components/common/tag-input/tag-input.css`                                 | ft-tag-input-menu-in                                                                                 | 3               |
| `components/common/toggle-switch/toggle-switch.css`                         | —                                                                                                    | 2               |
| `features/commands/command-editor-modal.css`                                | —                                                                                                    | 4               |
| `features/common/button/button.css`                                         | ft-btn-spin                                                                                          | 1               |
| `features/common/card/card.css`                                             | —                                                                                                    | 1               |
| `features/common/input/input.css`                                           | —                                                                                                    | 2               |
| `features/connections/connection-modal.css`                                 | connection-section-enter                                                                             | 0               |
| `features/files/path-bookmarks-button.css`                                  | —                                                                                                    | 1               |
| `features/files/remote-directory-tree.css`                                  | remote-directory-spin                                                                                | 0               |
| `features/layout/app-main-workspace.css`                                    | —                                                                                                    | 5               |
| `features/layout/host-tools-wing.css`                                       | —                                                                                                    | 1               |
| `features/layout/tab-bar.css`                                               | —                                                                                                    | 1               |
| `features/proxies/ssh-route-manager.css`                                    | —                                                                                                    | 1               |
| `features/server-management/server-management-list.css`                     | —                                                                                                    | 1               |
| `features/server-management/server-management-overview.css`                 | —                                                                                                    | 4               |
| `features/server-management/server-topology-page.css`                       | —                                                                                                    | 7               |
| `features/settings/settings-modal/panels/interface-settings-panel.css`      | —                                                                                                    | 1               |
| `features/settings/settings-modal/panels/updates-settings-panel.css`        | —                                                                                                    | 3               |
| `features/settings/settings-modal/panels/web-login-settings-panel.css`      | —                                                                                                    | 1               |
| `features/settings/settings-modal/panels/workspace-mode-settings-panel.css` | —                                                                                                    | 1               |
| `features/settings/settings-modal/settings-disclosure-summary.css`          | —                                                                                                    | 2               |
| `features/system/monitoring-overlay.css`                                    | monitoring-overlay-spin                                                                              | 0               |
| `features/system/process-workspace.css`                                     | —                                                                                                    | 1               |
| `features/system/system-resource-meters.css`                                | —                                                                                                    | 2               |
| `features/system/system-sidebar-controls.css`                               | —                                                                                                    | 2               |
| `features/workspace/overview-page.css`                                      | —                                                                                                    | 1               |
| `styles/features/ai-copilot.css`                                            | ai-copilot-panel-enter, ai-copilot-loading-spin, ai-copilot-indicator-pulse                          | 13              |
| `styles/features/close-button.css`                                          | —                                                                                                    | 2               |
| `styles/features/commands.css`                                              | —                                                                                                    | 14              |
| `styles/features/common-controls.css`                                       | —                                                                                                    | 6               |
| `styles/features/component-skins/forms-skin.css`                            | —                                                                                                    | 7               |
| `styles/features/component-skins/light-skin.css`                            | —                                                                                                    | 2               |
| `styles/features/file-editor.css`                                           | —                                                                                                    | 5               |
| `styles/features/home.css`                                                  | page-card-in-up, page-card-in-down, dot-glow, status-pulse                                           | 14              |
| `styles/features/modal-components.css`                                      | —                                                                                                    | 21              |
| `styles/features/modals.css`                                                | button-spinner-rotate                                                                                | 12              |
| `styles/features/overview.css`                                              | —                                                                                                    | 6               |
| `styles/features/proxies.css`                                               | —                                                                                                    | 1               |
| `styles/features/security.css`                                              | session-lock-shake                                                                                   | 7               |
| `styles/features/session.css`                                               | workspace-loading-state-rotate                                                                       | 40              |
| `styles/features/shell.css`                                                 | workspace-stage-fade-in                                                                              | 7               |
| `styles/features/ssh-keys.css`                                              | —                                                                                                    | 1               |
| `styles/features/theme-custom-skin.css`                                     | —                                                                                                    | 6               |
| `styles/features/workstation-skin.css`                                      | —                                                                                                    | 11              |
| `styles/global.css`                                                         | —                                                                                                    | 2               |

### 弹窗、菜单、浮层、快捷键与事件入口

按 renderer 静态扫描建立索引。文件名或源码命中只说明需要审计，动态调用链待逐项核实。

| 目录                       | 弹窗与浮层相关文件                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | 键盘与窗口入口文件                                                                                                                                                                                                                                                                          |
| -------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| components                 | `common/sidebar-update-hint/sidebar-update-hint.tsx`, `terminal-context-menu.tsx`, `terminal-view.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `common/confirm-action-dialog/confirm-action-dialog.tsx`, `common/dialog/dialog.tsx`, `common/dropdown-select/dropdown-select.tsx`, `common/table-column-resizer/table-column-resizer.tsx`, `common/tag-input/tag-input.tsx`, `terminal-find-bar.tsx`, `terminal-lifecycle-interactions.ts` |
| features/ai                | `ai-copilot-panel.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `ai-copilot-composer.tsx`                                                                                                                                                                                                                                                                   |
| features/commands          | `command-manager-modal.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | `command-center.tsx`, `command-code-editor.tsx`, `command-manager-modal.tsx`, `command-preview-pane.tsx`                                                                                                                                                                                    |
| features/common            | `portable-update-dialog.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | `context-menu.tsx`, `manager-inline-folder-row.tsx`, `vertical-scrollbar.tsx`                                                                                                                                                                                                               |
| features/connections       | `config-input-prompt-modal.tsx`, `connection-form-host.tsx`, `connection-manager-modal.tsx`, `connection-proxy-section.tsx`, `connection-tunnel-section.tsx`, `external-operation-confirmation.tsx`, `ssh-private-key-field.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | `backup-password-modal.tsx`, `connection-manager-modal.tsx`, `ssh-config-host-field.tsx`, `ssh-key-passphrase-modal.tsx`, `ssh-keyboard-interactive-modal.tsx`, `sudo-password-prompt-modal.tsx`                                                                                            |
| features/file-transfer     | `file-transfer-workspace.tsx`, `transfer-pane-context-menu.tsx`, `transfer-pane.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `file-transfer-workspace.tsx`, `transfer-pane.tsx`                                                                                                                                                                                                                                          |
| features/files             | `file-context-menu.tsx`, `file-editor-modal.tsx`, `file-manager-context-menu-host.tsx`, `path-bookmark-provider.tsx`, `path-bookmarks-button.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `file-action-modal.tsx`, `file-editor-modal.tsx`, `file-manager.tsx`, `file-permission-modal.tsx`, `file-tables.tsx`, `path-bookmarks-button.tsx`, `remote-directory-tree.tsx`, `root-access-modal.tsx`, `smb-credentials-modal.tsx`, `smb-share-picker-modal.tsx`                          |
| features/host-tools        | `host-tools-content.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | —                                                                                                                                                                                                                                                                                           |
| features/layout            | `app-modal-portals.tsx`, `app-standalone-windows.tsx`, `modal-portal-manager.tsx`, `tab-context-menu.tsx`, `web-window-overlay-host.tsx`, `window-menubar.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `host-rail.tsx`, `tab-bar.tsx`, `use-workspace-tab-shortcuts.ts`, `web-window-overlay-host.tsx`                                                                                                                                                                                             |
| features/proxies           | `proxy-form-host.tsx`, `proxy-manager-page.tsx`, `ssh-proxy-assignment-dialog.tsx`, `ssh-route-manager.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | `proxy-manager-page.tsx`                                                                                                                                                                                                                                                                    |
| features/security          | `security-settings-panel.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | `session-lock-screen.tsx`                                                                                                                                                                                                                                                                   |
| features/serial            | `serial-toolbar.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `serial-quick-send-panel.tsx`                                                                                                                                                                                                                                                               |
| features/server-management | `server-command-batch-dialog.tsx`, `server-management-overview.tsx`, `server-profile-context-menu.tsx`, `server-topology-page.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | `server-topology/node-card.tsx`, `server-topology/node-display-settings.tsx`, `server-topology/node-memo.tsx`, `server-topology/topology-canvas-viewport.tsx`, `server-topology-page.tsx`                                                                                                   |
| features/settings          | `settings-modal/panels/ai-settings-panel.tsx`, `settings-modal/panels/app-icon-picker.tsx`, `settings-modal/panels/connections-settings-panel.tsx`, `settings-modal/panels/diagnostic-log-settings.tsx`, `settings-modal/panels/interface-display-settings.tsx`, `settings-modal/panels/interface-settings-panel.tsx`, `settings-modal/panels/local-terminal-settings-panel.tsx`, `settings-modal/panels/open-source-notices.tsx`, `settings-modal/panels/overview-content-settings-section.tsx`, `settings-modal/panels/shortcut-settings-panel.tsx`, `settings-modal/panels/sync-settings-panel.tsx`, `settings-modal/panels/terminal-display-settings-section.tsx`, `settings-modal/panels/terminal-interaction-settings-section.tsx`, `settings-modal/panels/update-route-settings.tsx`, `settings-modal/panels/updates-settings-panel.tsx`, `settings-modal/panels/workspace-mode-settings-panel.tsx` | `settings-modal/panels/ai-settings-panel.tsx`, `settings-modal/panels/connections-settings-panel.tsx`, `settings-modal/panels/shortcut-settings-panel.tsx`, `settings-modal/panels/terminal-interaction-settings-section.tsx`, `settings-modal/panels/update-route-settings.tsx`            |
| features/ssh-keys          | `ssh-key-manager-page.tsx`, `ssh-key-note-dialog.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | `ssh-key-manager-main.tsx`, `ssh-key-note-dialog.tsx`                                                                                                                                                                                                                                       |
| features/system            | `monitoring-toggle.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | `network-socket-table.tsx`, `process-workspace.tsx`, `system-resource-meters.tsx`                                                                                                                                                                                                           |
| features/terminal          | —                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `autocomplete/use-terminal-completion.ts`, `terminal-dock.tsx`, `use-network-device-paste.ts`                                                                                                                                                                                               |
| features/transfers         | `transfer-center.tsx`, `transfer-popover.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | —                                                                                                                                                                                                                                                                                           |
| features/tunnels           | `tunnel-form-host.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | —                                                                                                                                                                                                                                                                                           |
| features/workspace         | `background-sessions-page.tsx`, `home-workspace.tsx`, `mcp-call-log-page.tsx`, `remote-desktop-toolbar.tsx`, `ssh-tunnel-panel.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | `background-sessions-page.tsx`, `mcp-call-log-page.tsx`, `overview-page.tsx`, `remote-desktop-toolbar-popover.tsx`, `remote-desktop-workspace.tsx`                                                                                                                                          |
| hooks                      | `file-operations-transfers.ts`, `file-operations-types.ts`, `use-file-operations.ts`, `use-workspace-tabs.ts`, `workspace-tabs-types.ts`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | `use-file-operations.ts`, `use-session-security.ts`                                                                                                                                                                                                                                         |
| lib                        | —                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `renderer-interaction-performance.ts`                                                                                                                                                                                                                                                       |
| xterm-adapters             | —                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `terminal-input-compat.ts`                                                                                                                                                                                                                                                                  |

### 验证记录

Windows，Rust 1.101.0，`npm run test:gpui` 87 通过、0 失败、2 忽略。忽略项为 Windows PTY 和原生窗口。尚无运行截图、录屏、性能或跨平台证据。下一步继续核对窗口、控件复用和业务入口，完成源码复查后再进入集中实测。

本轮 Windows 门禁通过 `npm run typecheck`、`npm run lint`、全仓指定路径 Prettier、renderer 测试 484 项、`npm run test:tauri` 1177 项（另 2 项忽略）和 Tauri 全特性 Clippy。GPUI 单独执行 `cargo fmt --check`、`cargo check --tests --locked` 和 `cargo clippy --locked --all-targets --no-deps`。后端在 GPUI 关闭默认特性时仍有 26 条警告。

### 远程桌面与公共控件增量

- 已接入 RDP/VNC 原生会话、增量图块、鼠标键盘与失焦释放、只读、缩放和尺寸变更、PNG、手动文本剪贴板、共享目录状态与 PCM 播放。Windows 全局按键捕获、双击右 Alt、文件剪贴板、重连后分辨率、音量滑块和多显示器仍待核对。
- 连接目标、路由及仪表盘视图共用分段控件，覆盖方向键选择、禁用项和中性色。焦点与动画实效留待集中验证。
- GPUI 102 通过、2 忽略，后端 1180 通过、2 忽略。两端 Clippy 通过，GPUI 依赖的后端仍有 35 条警告。Linux 需 ALSA 开发包。尚未运行应用、连接远端或测试音频设备。
- 接下来按 split-pane-layout.tsx、session.css 与 tab_layout.rs 核对终端树、激活、拖动比例与关闭提升，保留顶层标签身份。

### 终端窗格增量

已按原版树结构分配窗格、8px 拖动区、10% 至 90% 比例与 2px 激活边框。子窗格单独初始化缓冲、绘制和接收输入，顶层只显示根标签。视图菜单与终端菜单支持水平和垂直分屏。关闭快捷键优先处理当前窗格。GPUI 模拟测试 104 通过、2 忽略，覆盖双窗格写入目标和拖动轴，菜单调整后 Clippy 通过。待复查快速切换后的异步快照、悬停滚轮、关闭提升和多层拖动。下一批统一快捷键设置与运行时分发。

### 快捷键设置增量

按 keyboard-shortcuts.ts 与 shortcut-settings-panel 对照实现 18 个动作、按平台展示、录制、退格停用、恢复、保留键和冲突校验。标签栏与终端读同一绑定，数字 9 指向最后一个可见标签。覆盖 GPUI 模拟录制、停用、重置及别名测试（106 通过、2 忽略）。本机配置写入 Rust UI 状态 fileterm.shortcuts，旧 WebView 数据未迁移。实际物理键位、系统快捷键、焦点切换和输入法仍待集中验证。后续处理动态菜单提示和日志导出。

### 终端菜单增量

菜单栏与终端共用带快捷键的菜单项。补入粘贴选区、清屏、经 Rust 会话日志服务导出后由 GPUI 选择路径。清屏测试覆盖光标行及未接收完整的控制序列，GPUI 107 通过、2 忽略。导出保留独占新建保护，未验证原生文件对话框，默认使用文档目录。下一步对齐表单下拉。

### 下拉控件增量

GPUI ui/select 统一选项模型与 36px 触发器、13.5px 字号、10px 内边距和 280px 菜单上限，连接、认证、密钥、代理、设置和仪表盘使用同一字段。修复仪表盘筛选区域占用过大拦截侧栏点击。设置模拟测试验证 120 经方向键与 Enter 保存为 300，切换模式后保留。107 通过、2 忽略。弹层动效、展开箭头、macOS 系统选择行为仍待核对。

### 窗格焦点回归

悬停滚轮直接路由到对应窗格，保留键盘焦点。临时 SSH 沿用原版分屏限制。根标签内合并连续激活请求，避免旧快照将输入切回之前的窗格。GPUI 107 通过、2 忽略，Clippy 未报告 GPUI 源码问题。尚需实测并发关闭、切换首键和远端回执。下一步核对 AI 侧栏对话管理与现有服务边界。

### AI 侧栏对话记录增量

本地历史标题搜索、当前对话和消息计数、切换提供商对应会话、新建、删除前确认、请求中止及关闭取消已接入。锁定时释放侧栏状态。GPUI 108 通过、2 忽略，模拟验证筛选及确认前不删除。未发送模型请求。上下文预览、审批、重试、消息排版与工具活动仍需还原。继续对照 app-shell-utils、use-app-resize 和 host-tools-wing 的宽度约束。

### 侧栏联合布局

主机工具、AI 对话可并排，宽度按 app-shell-utils.ts 的常规和紧凑下限分配，提供拖动与主机工具目标宽度持久化。GPUI 109 通过、2 忽略，覆盖两个侧栏共存、单独关闭与三个窗口宽度。跨屏、窗口自动扩展/还原及刚性最小窗口约束仍待实现与实测。

### 消息呈现增量

按 ai-copilot-message-list 和 ai-copilot-markdown 使用 GPUI TextView 处理助手 Markdown，用户消息保留纯文本。禁止文档自动加载图片，点击链接前复用后端 HTTP/HTTPS 校验，提供消息与代码复制。输入框处理 Enter、Shift+Enter 和组合输入。GPUI 109 通过、2 忽略，增加无可用提供商时历史消息可见、不可发送的检查。尚未验证实机 IME、长文本滚动和复制反馈。

### 模型选择增量

提供商、模型和推理强度复用 ui/select 的 27px 紧凑样式。按 ai-reasoning.ts 优先使用显式能力，再匹配已知模板，强度落盘使用 ai-copilot.reasoning-effort.v1。GPUI 110 通过、2 忽略，覆盖模型族与键盘换模。未发起实际请求。下一步处理失败后草稿、重试及单条消息管理。

### AI 重试和删除

只有错误后最后一条为用户消息时提供重试，沿用 Rust retry 流程，启动失败保留草稿。删除单条消息使用确认框并核对当前会话身份。测试覆盖确认取消、失败状态、生成中不可重试，GPUI 110 通过、2 忽略，未对真实提供商执行。下一步接入原有参考终端开关和一次性预览。

### 参考终端增量

对话模式默认关闭参考终端，启用后发送或重试才调用既有 Rust 一次性上下文服务。提交前复查提供商、连接、主标签、窗格和会话版本。GPUI 111 通过、2 忽略，覆盖已断开时阻止发送并保留草稿，以及过期版本和其他窗格的预览拒绝。未读取真实终端或上传数据。继续核对工具活动展示及人工审批。

### 工具活动卡片

历史与流式工具活动共用卡片，按提案 ID 更新状态，显示风险、解释、命令复制、结果说明与 stdout。公共滚动条增加按内容高度布局，输出上限 144px。GPUI 111 通过、2 忽略，覆盖历史卡片与错配结果。当前保持纯对话，人工审批和模式切换仍待接入，未执行工具命令。

### 公共确认框

14 个确认入口接入 ui/confirm，覆盖关闭、退出、放弃更改、删除、导出、停止监控、切换文件访问模式等。采用原版 540px 宽、18px 圆角、标题与正文行高、主题弹窗色，保留 GPUI 默认页脚与焦点处理。带输入表单与导入预览独立。GPUI 111 通过、2 忽略。页脚按钮样式、间距、弹窗动画、缩放和键盘焦点仍需核对。

### 文件权限

本地与远端菜单接入权限矩阵、3/4 位八进制输入、目录递归与应用范围。路径、访问模式、文件记录与远端版本复查后复用既有变更和刷新流程。显式保留高位权限。非 Unix 本地后端原本空操作返回成功，GPUI 改为明确提示不支持。GPUI 113 通过、2 忽略，含权限解析、矩阵和取消，Clippy 未报告 GPUI 警告。未实改权限，符号链接语义、递归错误、设备与实机外观待验。

### 独立文件传输工作区

Page::Transfers 提供两侧独立目录、来源选择、路径输入、筛选、排序、多选、拖动、复制确认、覆盖或跳过、进度队列入口与返回。沿用现有 Rust 浏览、上传、下载与跨服务器复制接口。复用 Pane、确认框和虚拟列表，公共下拉支持单项禁用。断开和 root 模式拒绝复制，目录请求序号和连接版本防过期，按完成事件匹配刷新目录。GPUI 115 通过、2 忽略，Clippy 无 GPUI 警告。未实际传输。右键、键盘、路径细节、跨页生命周期、并发刷新与实机验收仍待补。

### 双栏文件操作

右键菜单与焦点列表接入打开、刷新、新建、重命名、复制路径、剪切、粘贴、权限、删除、跨侧复制和全选。文件权限弹窗共用，原有会话列表与双栏共用重名分配、读写及编辑器。115 项通过、2 忽略，含 F2、Delete、取消、同目录重名和原地剪切检查。跨目录剪贴板、文件与目录选择器、书签及实际文件读写仍待验证。

### 文件选择器、粘贴和过期确认

双栏菜单新增远端上传和下载选择器、路径收藏。剪贴板按来源和会话版本保存快照，跨目录粘贴不再要求来源文件可见。拖动、方向复制、跨端粘贴与选择器共用提交前复查和覆盖提示。115 项通过、2 忽略，包括模拟在确认期间目录请求变化、焦点就绪后确认、拒绝入队并提示。真实文件选择器、平台路径、跨端队列和冲突策略仍待实测。

### CSS 主题回查

12 个 iTerm2 变体直读原始 CSS 界面色，复用基本主题令牌读取器与预乘混色。保留同变体显式覆盖，支持十六进制、RGB、RGBA、百分比和透明色。危险按钮四态独立于错误文字，主题安装补充遮罩、选区、插入光标、标题栏与状态。GPUI 116 通过、2 忽略。自定义主题编辑、逐变量继承、阴影和跨平台视觉待核。

### 自定义主题编辑

51 项界面、语义、终端、搜索和 ANSI 颜色共用 GPUI 颜色选择和 HEX 控件，接入即时首选项、保存、原位更新、删除确认、双变体字体同步和保存上限。自定义 FileTerm 仅替换相对基准变化的颜色，HEX 大小写归一比较，终端支持显式覆盖。GPUI 120 通过、2 忽略，覆盖字段序列化、双变体更新与取消删除。未实测取色弹层、焦点、变体预览和系统跟随。

### 2026-12-29 字体库

- GPUI 启动及解锁注册本地字体，设置页接入导入、字重与格式、删除确认和同族最后一份删除后的主题回退。共用 Rust 字体索引检查，Tauri 保留数据 URL。
- 隔离字体往返测试通过。GPUI 未提供卸载已注册字形的接口，进程内缓存可能保留到重启。平台回退和实际排版待核对。

### 2026-12-29 界面缩放与字体回退

- 依据 ui-font-scale.ts、ui-zoom.ts 统一换算设计尺寸、视口、拖动坐标和文字，保留系统 DPI 与窗口逻辑尺寸。首页、导航、管理器、设置、表单、终端、侧栏、拓扑和文件区已接入。连接管理行高及目录宽度使用字号增量。代码字体测量与绘制共用回退列表。
- GPUI 122 通过，2 忽略。新增模拟 125% DPI 下 150% 界面缩放与字号组合、200% 封顶和字号独立变化，几何允许一个物理像素取整误差。其余组件尺寸增量、组件库内部尺寸、缩放极值溢出、真实显示与不同平台字体尚待对照。

### 2026-12-29 远程桌面设置与音量

- 公共 ToggleSwitch 按 32×18、12px 滑块、14px 位移与 150ms ease-out 实现，保留 GPUI 的空格及回车合成点击，支持无障碍状态。设置浮层使用只读、Retina 和按键映射开关，并复用下拉选择刷新上限、远端缩放、画质。
- 复用显示设置服务。缩放按当前连接代次等待最多 5 秒，未确认时显示重连提示。旧会话调整分辨率或缩放及画质切换按原版触发重连。音量改用 GPUI Slider，支持百分比、静音恢复和键盘步进。
- GPUI 125 通过 2 忽略。后端 1180 通过 2 忽略，全特性 Clippy 通过。仍需核对弹层焦点、忙碌态、动态分辨率、跨代次更新、音频设备与实机 RDP。GPUI 未声明 WebCodecs H.264 解码支持，保存画质选项不等于已验证解码效果。

### 2026-12-29 共享文件夹浮层

复用 140px 限高滚动、开关、图标按钮和确认弹窗。打开时按连接读取配置，锁定和切换标签清空菜单缓存，修改后通知原生会话。分离本地保存与服务端接受、等待、拒绝码、不可用及未确认。GPUI 127 通过、2 忽略，覆盖旧确认失效、拒绝码补零和菜单缓存。未连接真实主机或共享本机目录。

### 2026-12-29 管理器与后台会话

统一连接、命令、代理、密钥和后台会话的排序选择器、列头箭头和持久化入口。后台会话复用原有会话动作，补齐七列、连接状态优先级、筛选、行激活、状态点及 ID。脱敏时不以原始主机和用户名匹配。代理按协议及更新时间默认排序，支持手动排序并保留筛选隐藏行位置。GPUI 129 通过、2 忽略，验证键盘排序、44px 行、屏蔽字段和移动算法。窄布局手动拖动、系统区域排序差异、旧 WebView 存储兼容待核。

### 2026-12-29 拓扑详情与手动连线

- 按 NodeIdentitySettings 与 NodeMemo 分开处理即时名称、恢复原名、五行备忘和 Ctrl/Cmd+Enter 保存。共用 32px 高、最小宽度 72px 的面板按钮，按中文与 DPI 选择字号。
- 新增手动连线独立详情和编辑草稿，20px 命中带、可聚焦中点、虚线、方向箭头、标签、Esc 取消选中和确认移除。绘制配置路由在手动线下层。仍需对照复杂交叉线、悬停与焦点高亮、文字描边、状态色和窄面板。
- GPUI 131 通过 2 忽略，覆盖恢复原名、保存冲突、连线命中、点选、保存与字段保留。未执行原生窗口验收。

### 2026-12-29 标签顺序、菜单和状态

- 标签支持拖动排序、滚轮横向滚动、中键关闭、按可见分组编号和滚动。当前标签关闭优先向右再向左找邻居。服务器管理下最后一个活跃的普通主机会话按原版隐藏至后台，排除远程桌面、临时 SSH 和仍有同主机根标签的情况。
- 标签右键菜单复用会话操作、日志导出和确认弹窗。批量关闭按列表快照校验，保留监控页时保护关联主机。标签、主机树、仪表盘、拓扑共用状态点和发光参数。按皮肤区分浅色高度与激活色。
- GPUI 135 通过、2 忽略，模拟拖动和重复首页、分组邻居、隐藏条件、批量确认过期和重连资格。尚未验证真实连接、并发关闭、跨重启顺序、原生窗口焦点和平台菜单。

### 2026-12-29 草稿交接基线

独立传输标签按原版只创建一次，跟随首次来源主机分组，关闭清理双栏状态。后台完成事件标记目录待刷新。GPUI 单测 136 通过、2 忽略，包含标签单例、分组和关闭检查。并发完成事件和真实传输待验证。上方矩阵为分批记录，后续增量见各节，全部仍在源码阶段。对照基线为 9d94149c，尚未整合 main 后续文件图标主题。
