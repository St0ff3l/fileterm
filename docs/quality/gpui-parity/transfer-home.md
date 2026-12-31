# 从首页和会话进入文件传输

以 `origin/main` 的 `321d4f8f` 为基准。[并排预览](../region-previews/index.html?client=compare&q=tool-transfer-)包含从首页进入、悬停「回到首页」、同名策略改为覆盖、从 SSH 文件面板进入。标签的插入位置、复用、关闭、锁屏和重启规则见[工具标签](tool-tabs.md)。

## 入口和目录的生命周期

- [openFileTransfers](../../../apps/tauri/src/renderer/hooks/workspace-tabs-context-actions.ts#L164) 在默认模式用唯一的传输标签替换当前普通首页。[WorkspaceStage](../../../apps/tauri/src/renderer/features/workspace/workspace-stage.tsx#L779) 只在 `fromHome` 为真且存在返回回调时传入 `onBackToHome`。GPUI 的[侧栏入口](../../../apps/gpui/src/chrome/tools.rs)经 [open_tool_tab](../../../apps/gpui/src/tabs/tools.rs) 打开，传输页按来源显示返回按钮。返回在原位重建首页，清掉旧面板、来源和路径。多服务器管理模式保留主机栏，不显示返回按钮。
- 从会话打开时，原版只在创建标签的那一刻保存 `initialTabId` 和 `initialPath`。[useTransferPane](../../../apps/tauri/src/renderer/features/file-transfer/use-transfer-pane.ts#L6) 把这两个值传给左侧，右侧默认本地，起初没有活动侧。GPUI 原先会先启动两次本地读取，再把左侧切成远程，误用后来变化的实时目录并提前激活左侧。现在 [Board::new](../../../apps/gpui/src/session/files/transfer.rs#L127) 先绑定端点、目录、路径输入和会话修订，再发起首次读取。通过另一个首页复用已有传输标签会增加返回按钮，当前端点、筛选和浏览位置保持不变。
- 断线、root 模式或已删除的来源仍显示原端点和原路径，禁用读取和复制，错误放在筛选栏与表头之间。恢复在线时由[目录请求管理](../../../apps/gpui/src/session/files/transfer/listing.rs)重新读取，旧请求不能覆盖新端点。手动切换时清理该侧筛选、排序和选择，再取实时目录。普通刷新保留正在编辑的路径和仍存在的选择。
- 本地和远程列表均按 [withParentRow](../../../apps/tauri/src/renderer/app/app-utils.ts#L216) 去掉重复的上级项，在非根目录补一个文件夹行，大小为 `-`。本地父目录按系统路径处理，远端始终按 POSIX 路径处理。上级项不参加复制和选中计数。

## 视图和操作

[原版组件](../../../apps/tauri/src/renderer/features/file-transfer/file-transfer-workspace.tsx#L233)和[样式](../../../apps/tauri/src/renderer/features/file-transfer/file-transfer-workspace.css)对应 [GPUI 视图](../../../apps/gpui/src/session/files/transfer/view.rs)。

| 区域       | 核对及修正                                                                                                                                                                                                                                                                 |
| ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 顶部       | 移除原版没有的中转说明。标题为 14px、字重 600、最小宽 200px。返回按钮高 28px，后接 1×18px 细线，各项间距 8px。窗口宽度不超过 850px 时允许换行，只有标题本身是首项时才独占一行。                                                                                            |
| 边框       | 依据[主窗口布局](../../../apps/tauri/src/renderer/features/layout/app-main-workspace.tsx#L282)和传输页伪元素确定内边距。标准模式两边各为 12px 装饰框加 12px 间距。管理模式左侧只有 12px 间距，右侧由传输页自身保留装饰框。                                                 |
| 端点与策略 | 端点包含本地和 SSH、SFTP、FTP，禁用断线和 root 选项。三个下拉框使用各自的可访问名称、28px 高度和常规字重。策略默认「同名跳过」，英文宽度按 `16ch + 44px` 测量，中文宽 128px。路径使用已有等宽字体，悬停或聚焦时提高对比度。                                                |
| 文件列表   | 面板顶栏使用工具栏色，表头、行分隔线、交替底色、悬停和选择按深浅主题取色。默认按名称排序，不显示方向箭头。表头和内容共同横向滚动，去掉常驻横向滚动条。                                                                                                                     |
| 复制方向   | [TransferPane](../../../apps/tauri/src/renderer/features/file-transfer/transfer-pane.tsx#L51) 内点击或聚焦输入框会激活对应侧，刷新按钮保持原方向。策略选择不清空文件，点击标题或空白区域清除两侧选择和方向。按钮预留方向文字的宽度，刷新时保持原有效选择的外观并阻止提交。 |
| 确认与反馈 | [复制确认](../../../apps/gpui/src/session/files/transfer/copy.rs#L41)依次列出文件名、来源与目标、目标路径、同名处理规则。错误优先于已入队数量，两者都没有时才显示帮助和同端点提示。                                                                                        |

## 保留的差异和验证边界

- 原版旧布局缺少 `initialPath` 时使用空路径并按远端根目录读取。GPUI 兼容旧布局时优先读取现有会话的 `remotePath`，再回退到 `/`。会话修订改变时重新校验端点并读取当前路径，防止沿用其他会话的旧目录。
- GPUI 保留额外的表头手动排序和任务队列入口。手动排序才显示箭头，从队列返回继续复用原传输面板。提交复制前仍会核对请求序号和会话修订。原版在刷新中通过 `aria-disabled` 和点击守卫阻止复制，GPUI 使用原生禁用状态。
- macOS 上 [Tauri DropdownSelect](../../../apps/tauri/src/renderer/components/common/dropdown-select/dropdown-select.tsx#L28) 使用系统选择器，GPUI 使用自身的菜单。预览对照的是改为「同名覆盖」后收起的状态，未覆盖系统菜单样式。
- [GPUI 交互回归](../../../apps/gpui/src/session/files/transfer/regression.rs)使用隔离工作区，覆盖真实按钮点击、队列往返、宽窄窗口、从会话进入、首次路径与手动重选、失效来源、下拉选择、路径输入、刷新方向和空白处清除。另有[原版标签与刷新用例](../../../apps/tauri/tests/renderer/file-transfer.test.mjs)。预览和目录读取使用固定样本，未在真实主机上传输、覆盖或删除文件，也未实测跨主机重连和 Windows 共享目录。
