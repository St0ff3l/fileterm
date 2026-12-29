# FileTerm GPUI 业务模块源码对照

本分支负责五组业务模块的第一阶段源码还原、隔离回归和集成交接。以原版用户完成一次操作时看到的结果为准。入口定位、源码核对、实现、静态检查、隔离测试和实机验收分别记录。

## 基准和职责

- 原版 `9d94149c8f6d96c9618d74261cd3736a9cccfa9c`。用 `git diff 9d94149c 12f7ea44 -- apps/tauri/src/renderer packages/core apps/tauri/src/bridge/tauri-api.ts apps/tauri/src/bridge/shared-api.ts` 核实这几处无差异。
- 交接点 `12f7ea44a75ec7c53503fa39d5609445bff01917`，本地分支 `feat/gpui-business-parity`，集成目标 `feat/migrate-to-gpui`。参见[迁移计划的草稿交接基线](gpui-frontend.md#2026-12-29-草稿交接基线)和[架构边界](../../architecture.md)。
- 原版路径相对 [renderer](../../../apps/tauri/src/renderer/)，功能目录省略 `features/`。目标路径相对 [GPUI src](../../../apps/tauri/gpui/src/)。表内文件数按交接提交统计，包含测试。管理器中的主机树和仪表板只计入监控组。
- 沿用 `packages/core` 的业务类型和既有 Rust 服务。主线负责公共 UI、动效、滚动、窗口生命周期、标签、会话分发、终端、队列外壳、后端、构建和实机验收。保留文件图标接口，后续主题由主线整合。

## 业务边界与首批发现

| 组别                                | 原版入口与规则                                                                                                                                    | GPUI 对应位置                                                                                                           | 已核实的事实与下一项验证                                                                                                                                                                                                                                        |
| ----------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 文件和独立编辑器，18 个 Rust 文件 | `files/file-manager.tsx`、`file-transfer/use-transfer-pane.ts`、`transfers/transfer-scope.ts`、`hooks/use-file-editor.ts`                         | `session/files.rs`、`session/files/`、`file_editor.rs`、`file_editor/controls.rs`                                       | 传输端点、目录请求、编辑文档各有自己的生命周期。先处理下表的刷新与键盘差异。原版 `file-editor-modal.tsx::convertContent` 支持对选区或全文做简繁转换，现有 `Document::menu_bar` 未列出该操作。还需检查编码、换行、语法、查找替换、光标、关闭和保存冲突。         |
| 2 连接和命令，21 个 Rust 文件       | `connections/connection-modal.tsx`、`connection-manager-modal.tsx`、`commands/command-editor-modal.tsx`、`command-utils.ts::extractCommandParams` | `manager/`、`editor.rs::new_form` 和 `saved_form`、`commands/editor.rs::CommandForm`                                    | GPUI 有 1 到 5 的参数插入按钮。原版还展示已检测参数，按数值去重排序。用 `[p#10] [p#2] [p#2]` 核对显示 2、10，区分插入、预览和实际发送。逐协议检查默认值、覆盖值、校验、保存回读，另测分组拖放、批量导入取消和窗口隔离。                                         |
| 3 监控和拓扑，25 个 Rust 文件       | `server-management/server-management-overview.tsx`、`server-topology-model.ts::decodeTopologyBoard`、`system/`、`host-tools/`                     | `manager/hosts.rs`、`manager/dashboard*`、`session/sidebar*`、`session/host_tools/`、`session/insights.rs`、`topology*` | 原版兼容旧 `column/row` 坐标，GPUI `Board::decode` 要求 `x/y`。现有 `encode` 仅写出 nodes 和 links，可能丢失顶层扩展字段。保留既有并发写入冲突检查。用合成数据核对旧版布局、非法服务、未知字段、历史采样、排序、连线命中和缩放。                                |
| 4 设置，11 个 Rust 文件             | `settings/settings-modal/constants.tsx` 与 `controller/index.ts` 的导航、筛选和可见性                                                             | `settings.rs::TABS`、`Tab::matches`、`settings/`                                                                        | 桌面版有 13 项，`web-login` 仅在非桌面环境且有登录状态时出现。原版 `workspace-mode`、`local-terminal` 对应 GPUI `workspace`、`terminal`。原版搜索词 `webgl`、`nushell`、`read-ahead` 在 GPUI 词表中缺失。逐面板检查空结果、恢复默认、取消、即时生效和重启回读。 |
| 5 AI 侧栏，8 个 Rust 文件           | `ai/ai-copilot-panel.tsx`、`ai/use-ai-copilot.ts::useAiCopilot` 和 `resolveToolApproval`                                                          | `session/copilot.rs::Chat`、`session/copilot/`，与 `settings/services.rs` 的服务配置衔接                                | 实际 hook 在 `features/ai/`。终端上下文快照已有单独确认，工具操作还需要独立审批。用合成请求核对模型/推理、历史、组合输入、流式活动、拒绝、停止、重试、切换会话和锁屏清理。事件交接见下文。                                                                      |

以上是入口初查。交接点共有 83 个范围内的 Rust 文件。原版上述十个功能目录共 240 个受版本控制的文件，另有 hooks、样式、i18n、窗口和桥接依赖。文件数量只用于核对范围。五组均待逐项实现核对和实机验收。

## 第一批 · 双栏传输

当用户在一侧浏览目录时，该侧只接受当前来源、当前连接版本和最新请求的结果。输入框草稿可以与已经列出的路径不同。传输已入队和目标完成写入是两个不同状态，前者不能触发完成刷新。

| 编号          | 原版证据                                                                                   | 当前实现与差异                                                                                                                                                        | 隔离验收条件                                                                                                                                    |
| ------------- | ------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| F1 失败后重试 | `useTransferPane.refresh` 失败后使用草稿，成功后使用已加载路径                             | `transfer/view.rs` 的按钮按错误状态分支，`transfer/actions.rs::action` 的 F5 和菜单直接读取已加载路径。待统一                                                         | 从 A 请求 B 失败，再将草稿改为 C。三个入口均请求 C。成功后改草稿再刷新，应刷新当前目录并保留草稿。                                              |
| F2 并发与切换 | `transfer-refresh.ts::shouldRefreshTransferPane`、`useTransferPane.load`、`chooseEndpoint` | `transfer/refresh.rs::affected` 按目标匹配，`transfer.rs::Board::load` 校验请求号和版本。原版重复选择同一来源直接返回，GPUI `choose` 会清空列表。后台待刷新逻辑应保留 | 目标连续完成两次，加载期间再完成一次，最终列表含最后一次写入。左右端点独立。切走后旧成功或旧错误均不能覆盖新来源。断线、root 模式、锁屏不复制。 |
| F3 选择与焦点 | `transfer-pane.tsx` 列表的 `onKeyDown`、`activatePane`                                     | `transfer/actions.rs::keys` 已处理复制、粘贴、全选、Enter、F2、Delete 和 F5，缺少上下方向键及 Esc 清选                                                                | 空列表不越界。方向键按可见顺序单选并滚动到目标，首末行停留，Esc 清选。焦点在输入框时保留输入编辑。父目录行不参与批量操作。                      |
| F4 路径与筛选 | `file-transfer-workspace.css`、`TransferPane` 的 `PanePathBar` 和 `PaneFilterBar`          | 原版路径和筛选各占一行，高度均为 28px。GPUI `transfer/view.rs::pane` 把两者放在同一行，筛选框宽 120px。待核对筛选模式、计数和禁用状态                                 | 复用现有输入和筛选控件。检查空目录、长路径、错误、忙碌及断线。尺寸用 `ui::unit` 和 `ui::text`，实机复查中英文、缩放与焦点。                     |

### F1 至 F4 实现与回归

- `transfer/listing.rs::Endpoint::{begin,finish,detach}` 分开记录已加载路径、提交时草稿、请求号和连接版本。失败清空列表，重试取当前草稿，加载中打字不会被回调覆盖。三个刷新入口统一走 `Board::refresh`。同一端点重复选择不重载，断线或 root 模式清除列表和失效剪贴板，恢复连接时刷新。
- `refresh.rs::affected` 在忙碌和加载期间只合并匹配的完成事件。与 `Board::reconcile` 配合在下一次可见且可用时补读一次。保留按同一 profile 匹配的跨标签刷新。远端事件同时支持服务器间复制。目录失效后丢弃旧事件与旧读写回调。
- `transfer/actions.rs::keys` 和 `transfer/view.rs::pane` 处理列表内方向键、Esc、父目录和仅目录双击。预览保留右键入口。复用 `toolbar.rs::FilterBar`，分离两条 28px 输入行，显示六列、24px 行高、底部计数、剪切状态、忙碌和空态，宽度不超过 850px 时工具栏换行。表头保留可点击排序。拖放对两侧目录请求号做检查，刷新按钮不切换活动侧。
- `cargo test --locked session::files` 首批 14 项通过。新增 `transfer/regression.rs` 四项，分别验证草稿和失败重试、突发完成与忙碌回补、切源及锁屏、键盘和筛选隔离。保留单例、分组、复制确认撤销、目标匹配回归。首次筛选测试发现程序设置输入值不发 Change，已修复 Esc 的清空通知并复跑。Clippy 通过。真实传输结果、拖放手感、窗口切换、滚动条、缩放和多语言仍待实测。

## 主线接入与验收

- 传输事件在 `session.rs` 已先调用 `refresh_transfer_destination` 再调用 `update_transfer`。复用这条路径。标签单例、首次来源分组、关闭清理和外层队列留给主线联调。
- Rust `services/action_review/approval.rs` 发出 `action:approval-request`，原版 `src/bridge/shared-api.ts` 订阅后交给 Copilot。交接点的 GPUI `session.rs` 事件分发未见该分支。建议主线在现有事件匹配处分发给对应窗口的 Copilot，限定 `source == "ai-copilot"`，其他来源保留各自处理链。业务侧按 `requestId` 去重，处理期间禁止重复提交，需要风险确认时先核验用户选择。只允许用户明确同意后调用既有 `app_resolve_action_approval` 传入同意结果。拒绝、销毁、锁屏、晚到事件和提交失败均需独立用例。仅用合成内容验证。
- 每批记录原版入口、样式和事件、GPUI 符号、改动提交、隔离用例及未验证项。结束前从原版反查所有入口。真实客户端、窗口、键鼠、动画、字体、DPI、多主题以及跨平台表现归第二阶段。全程不读取用户配置、密钥或真实会话。

## 2026-12-29 启动基线

| 检查                                                                                                                  | 本次结果                                                                                                                                      |
| --------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| 交接提交、原版祖先和引用目录差异                                                                                      | 已核实。迁移分支与 PR #496 的头提交一致。                                                                                                     |
| `npm run typecheck`、`npm run lint`、`npx prettier --check apps/tauri packages/core packages/shared packages/storage` | 通过。类型检查出现 Node DEP0190 警告。                                                                                                        |
| `node apps/tauri/scripts/control-inventory.mjs --check`、`npm run test:renderer -w @fileterm/tauri`                   | 控件清单检查通过。Renderer 484 项通过，含文件传输 5 项。                                                                                      |
| GPUI 和后端 Rust 门禁                                                                                                 | 已在 Windows 本地隔离工具链复现 GPUI 基线，136 通过、0 失败、2 忽略。格式与 Clippy 通过，依赖 `fileterm` 有 35 条既有警告。后端完整门禁另列。 |

使用 Rust 1.101.0、MSVC 14.44、Windows SDK 10.0.26100 和 NASM 2.16.01。通过环境变量 `GPUI_FXC_PATH` 指定 SDK 的 `fxc.exe`。在 `apps/tauri/gpui` 跑 `cargo fmt --check`、`cargo test --locked` 和 `cargo clippy --locked --all-targets --no-deps`。根目录另按 [AGENTS.md](../../../AGENTS.md) 检查后端测试和全特性 Clippy。不要运行 ignored 用例。所有结果分别标注执行环境和证据。
