# 文件传输与版本控制标签

基准为 `origin/main` 的 `321d4f8f`。主要对照 [Tauri 标签操作](../../../apps/tauri/src/renderer/hooks/workspace-tabs-context-actions.ts#L130)、[传输页挂载](../../../apps/tauri/src/renderer/features/workspace/workspace-stage.tsx#L779) 和 [版本控制页挂载](../../../apps/tauri/src/renderer/features/workspace/version-control-tabs.tsx#L19)。GPUI 从[侧栏](../../../apps/gpui/src/chrome/tools.rs)、[文件面板](../../../apps/gpui/src/session/files/toolbar.rs)及[版本控制入口](../../../apps/gpui/src/session/version/target.rs)进入 [open_tool_tab](../../../apps/gpui/src/tabs/tools.rs)。切换现有标签沿用 [switch_tab](../../../apps/gpui/src/tabs.rs)。

## 打开工具与切换标签

| 场景                             | 原版调用和预期                                                                                                                            | GPUI 对照结果                                                                                                                                              |
| -------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 默认模式，从普通首页进入文件传输 | `activeReplaceableHomeTab` 及 `openFileTransfers` 检查当前普通首页                                                                        | 此前会在首页旁加一个标签。现在在原位置替换当前首页，记下 `fromHome`，左右相邻标签和其余首页身份不变。                                                      |
| 已有传输页，再从另一个首页进入   | 删除发起操作的首页，激活已有的 `file-transfers`                                                                                           | 保留原传输面板、选择的端点和位置，补上返回入口。直接点已有标签只切换，保留出发的首页。                                                                     |
| 从会话或监控页进入传输           | `insertTabKeyAfter` 以活动监控或会话为锚点，记下根会话 ID 及远程目录                                                                      | 在活动项右边插入一次。之后从另一会话进入，沿用第一次打开的端点和目录。原来源失效后保留其身份，防止路径落到本地端点。                                       |
| 从普通首页进入本地版本控制       | `openVersionControl` 为每次打开分配独立编号，替换当前首页                                                                                 | 修复原来共用单一本地页的问题。新标签取用与普通首页共用的 `nextHomeTabNumber`，各自保留目录和草稿。                                                         |
| 从 SSH 文件面板进入版本控制      | 先验证根会话、当前连接修订和设备模式，再新建远程工具页                                                                                    | 按标签编号保存远程来源和连接修订。多个标签可指向同一主机，关闭其中一项不会改变其他标签的索引，也不会把离线远程标签改为本地页。                             |
| 多服务器管理模式                 | [AppMainWorkspace](../../../apps/tauri/src/renderer/features/layout/app-main-workspace.tsx#L333) 保留左侧服务器栏，普通首页不参与原位替换 | 文件传输与本地版本控制均保留管理首页。修复传输页隐藏服务器栏的问题。传输入口仍位于文件面板，管理侧栏不额外添加传输按钮。每次切换按来源重算当前服务器分组。 |

## 返回、关闭与恢复

- **返回首页** 仅对来自普通首页的传输页或本地版本控制页可用。回调重新核对当前标签、模式、锁屏和来源，在原位置换成新首页，给它分配新 ID。原版 [returnTabToHome](../../../apps/tauri/src/renderer/hooks/workspace-tabs-context-actions.ts#L257) 调用 [markHomeTabTransition](../../../apps/tauri/src/renderer/features/workspace/home-transition.ts)，GPUI 对应 [Entrance::home](../../../apps/gpui/src/motion.rs)，只在显式返回时重新播放新首页入场动画。普通切换和关闭不重播。
- **关闭标签** 遵循[同组与相邻标签规则](tab-close.md)。单独关闭、批量移除、返回首页都会清掉相应的来源标记和工具面板。关闭最后一个本地标签且无会话时按 [closeHomeTabs](../../../apps/tauri/src/renderer/hooks/workspace-tabs-session-actions.ts#L349) 恢复默认占位 `home-1`，保留后续编号。显式返回使用新编号。
- **锁屏** 释放传输面板和版本控制面板，保留标签的原始端点、路径与远程修订。锁定时拒绝迟到的返回请求。传输页重新挂载时仍检查[原始端点可用性](../../../apps/gpui/src/session/files/transfer.rs)，对应 [useTransferPane](../../../apps/tauri/src/renderer/features/file-transfer/use-transfer-pane.ts#L8)。
- **重启** 按 [parseStoredMainTabUiState](../../../apps/tauri/src/renderer/hooks/workspace-tabs-utils.ts#L217) 和 [useWorkspaceTabs](../../../apps/tauri/src/renderer/hooks/use-workspace-tabs.ts#L331) 保存并校验传输页的 `fromHome`、`initialTabId`、`initialPath`。以前丢弃失效的来源 ID，重新打开可能显示为本机。现在 [GPUI 状态恢复](../../../apps/gpui/src/tabs/state.rs) 保留原始来源和目录。版本控制标签、远程修订和当前工具内容不写入重启状态。窗口只有版本控制时，重启补回首页并延续编号。

## 验证范围

[Tauri 版本控制测试](../../../apps/tauri/tests/renderer/version-control-tabs.test.mjs#L309) 和 [传输测试](../../../apps/tauri/tests/renderer/file-transfer.test.mjs#L34) 作为行为依据。[GPUI 工具标签测试](../../../apps/gpui/src/tabs/tools.rs) 用隔离工作区核对首页前后有其他会话时的替换、切换和复用、来源失效后的状态往返、多个版本控制页、批量清理、监控页插入点、模式切换、服务器栏位置和锁定期间的迟到操作。

测试没有连接真实 SSH 主机、传输远端文件或修改仓库内容。状态序列化往返与应用重启后重新连接服务器属于不同的验证路径。原生窗口切换、真实端点掉线重连和各平台动画中间帧仍需实机核对。

## 标题栏和传输详情

- 从[标签栏](../../../apps/tauri/src/renderer/features/layout/tab-bar.tsx)点进工具页时，普通首页的侧栏消失，标题栏里显示 FileTerm。macOS 标题为原生窗口按钮留出位置。按 [useAppWorkspace](../../../apps/tauri/src/renderer/hooks/use-app-workspace.ts) 的活动标签规则，没有终端时 Copilot 入口仍可见并禁用。[GPUI 标题栏](../../../apps/gpui/src/chrome.rs)和[工具页点击回归](../../../apps/gpui/src/chrome/tools.rs)覆盖两个工具页的标题、禁用提示、返回和任务入口。
- [工作区外壳](../../../apps/tauri/src/renderer/features/layout/app-main-workspace.tsx)在两个工具页底部都显示任务栏。GPUI [外壳](../../../apps/gpui/src/main.rs)原先漏掉版本控制页，现在两者均显示[底栏](../../../apps/gpui/src/session/transfer_strip.rs)。普通文件传输展示全部任务，版本控制没有活动会话，按[任务范围](../../../apps/tauri/src/renderer/features/transfers/transfer-scope.ts)展示空列表。即使来源是 SSH 也不能通过版本控制页操作原会话任务。
- [传输中心](../../../apps/tauri/src/renderer/features/transfers/transfer-center.tsx)和[GPUI 状态](../../../apps/gpui/src/library/transfers.rs)在切换到其它会话和离开工作区时关闭详情。在两个本地工具间切换时，保留展开和筛选状态，重新计算可见任务。任务数增加时自动展开。切回同一作用域后不重复展开。
- [原版弹层](../../../apps/tauri/src/renderer/features/transfers/transfer-popover.tsx)和[GPUI 视图](../../../apps/gpui/src/library/transfers/view.rs)先按状态和方向筛选，按时间倒序最多展示 24 项。选择进行中后隐藏清理，空白区按 90 点居中。见[默认与筛选后的并排预览](../region-previews/index.html?client=compare&q=tool-version-)。按钮按[传输操作](transfer-actions.md)筛选可清理项，[运行时](../../../crates/fileterm-runtime/src/services/transfers/cleanup.rs)仍只清理终态记录。
- [传输页预览](../region-previews/index.html?client=compare&q=tool-transfer-)展示选择“同名覆盖”后的状态。Tauri 在 macOS 调用系统原生选择器，GPUI 使用自己的下拉菜单。未用自绘菜单替换原生弹层录图。GPUI 另保留点击底栏左侧打开队列的操作。[任务行](transfer-rows.md)和[传输事件](transfer-events.md)包含并发操作、清理失败与取消确认。远端重试和临时文件实际清理仍须实测。
