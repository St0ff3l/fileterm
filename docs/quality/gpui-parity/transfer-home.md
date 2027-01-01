# 从首页和会话进入文件传输

以 `origin/main` 的 `321d4f8f` 为基准。[并排预览](../region-previews/index.html?client=compare&q=tool-transfer-)包含从首页进入、悬停「回到首页」、同名策略改为覆盖、从 SSH 文件面板进入、两种复制确认和提交中。标签的插入位置、复用、关闭、锁屏和重启规则见[工具标签](tool-tabs.md)。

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

## 4.07 会话内文件拖放

[原版指针处理](../../../apps/tauri/src/renderer/features/files/file-manager.tsx)在移动达到 6px 后激活，释放时重新[定位面板或目标文件夹](../../../apps/tauri/src/renderer/features/files/file-drop-target.ts)。[上传与下载](../../../apps/tauri/src/renderer/hooks/file-operations-transfers.ts)按目标路径分流。桌面普通下载未指定目录或点选目录时显式跳过，拖放指定路径时不传策略。桌面原生上传使用坐标缩放和 1.5 秒消费标识。归档、系统下载目录另走参数分支。

GPUI [选中项快照](../../../apps/gpui/src/session/files/gesture.rs) → [文件夹或面板](../../../apps/gpui/src/session/files/table.rs)及[系统拖入](../../../apps/gpui/src/session/files/drop_zone.rs) → [批量参数](../../../apps/gpui/src/session/files/batch.rs)。选区仅包含可见普通项，校验来源和当前会话。拖入子目录时不使用当前目录列表判断重名。普通下载显式跳过同名。额外的[冲突选择](../../../apps/gpui/src/session/files/batch/conflict.rs)按倒序对当前目录同名普通文件询问，跳过全部则不提交，否则继续批量确认。

原版[三选一组件](../../../apps/tauri/src/renderer/features/files/conflict-resolution-modal.tsx)仅由预览挂载，生产调用链未用它。保留 GPUI 的额外覆盖保护，不能把图库中同名组件当作生产流程一致的证据。批量参数、取消和继续确认有测试，原生文件管理器拖入和真实覆盖未验。

## 4.11 双栏复制

[原版工作区](../../../apps/tauri/src/renderer/features/file-transfer/file-transfer-workspace.tsx) → [文件行](../../../apps/tauri/src/renderer/features/file-transfer/transfer-pane.tsx)或[右键粘贴](../../../apps/tauri/src/renderer/features/file-transfer/transfer-pane-context-menu.tsx) → [确认框](../../../apps/tauri/src/renderer/components/common/confirm-action-dialog/confirm-action-dialog.tsx)。跨端只接受复制，剪切限同端。原版鼠标移动达到 6px，目标为另一栏当前目录，Escape、失焦、取消、切页清理拖放。目录加载、断线、root、同端阻止跨栏复制。

GPUI [行和目标](../../../apps/gpui/src/session/files/transfer/view.rs)仅在两侧可用时开始拖动，仅对侧高亮。[菜单](../../../apps/gpui/src/session/files/transfer/actions.rs)和工具栏共用[确认与提交](../../../apps/gpui/src/session/files/transfer/copy.rs)。目标、请求版本、会话修订和策略提交前再次校验。默认聚焦取消，键盘显示焦点环。跳过为普通主按钮，覆盖为危险按钮，目录只合并。确认后保留弹窗，禁用两按钮和 Escape，等队列请求返回后按弹窗 ID 关闭。按顺序提交，首个失败停止，保留已提交数量，优先展示错误。

[双端五组预览](../region-previews/index.html?client=compare&q=tool-transfer-copy-)从 SSH 文件行进入。Tauri 拦截下载 Promise，GPUI 在提交前拦截。测试覆盖 Enter 取消、请求变化、忙态重复按键和禁用。没有真实写入。拖放的修饰键、阈值、轮廓、失焦和切页取消、异步部分失败仍待实机核对。

## 4.12 断点恢复

[原版弹层](../../../apps/tauri/src/renderer/features/transfers/transfer-popover.tsx)和[中心](../../../apps/tauri/src/renderer/features/transfers/transfer-center.tsx)对照[GPUI 任务操作](../../../apps/gpui/src/library/transfers.rs)。两端按任务 ID 防重复，原版进度事件可先清忙态，GPUI 等命令返回。共享[续传](../../../crates/fileterm-runtime/src/services/transfers/cleanup.rs)仅接受可恢复的暂停、中断和失败任务，拒绝清理中、运行中、缺少原连接、线路或权限不符、目标占用。跨服务器重新解析两端。重新入队保留[原冲突策略与独立断点](../../../crates/fileterm-runtime/src/services/transfers/conflict_policy.rs)。见[状态与按钮测试](transfer-actions.md)。真实断网、重启恢复及跨协议续传未验。

## 第 69 批 · 同批目标名和入队重试

4.07 从会话文件表格拖入，经 `confirm_drop → check_conflicts → next_conflict → confirm_batch → Batch::options`。原先只预留目标目录已有名称和显式改名。目录已有 a.txt 时，同批 a.txt 选保留两者可能占用 a copy.txt。现在先预留所有传入文件的目标名。回归测试以 a copy.txt 和 a copy 2.txt 同批传入，上传、下载和反序均分配 a copy 3.txt。Tauri 复制和粘贴经 `file-operations-navigation.ts → allocateTargetNames`，与三选一预览分开核对。

4.11 从双栏文件选择到覆盖确认，Tauri 的 submitCopy 和 GPUI 的 finish_copy 均保留入队计数，错误优先显示。[入队失败](../region-previews/index.html?client=compare&q=tool-transfer-copy-failed)后直接用原选择和策略[重新入队](../region-previews/index.html?client=compare&q=tool-transfer-copy-queued)。测试拦截提交并模拟结果，未验证远程落盘或部分成功后的真实重复传输。
