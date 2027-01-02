# 从会话底栏到传输操作

基准为 `origin/main` 的 `321d4f8f`。入口包括文件传输、版本控制、SSH、FTP、SVN、RDP 和 VNC。从[会话底栏](transfer-strip.md)点右侧任务数，或者在同一会话新增活动任务，进入传输详情。底栏左侧打开的独立队列是 GPUI 额外入口，保留它原有的确认。

## 调用路径

- Tauri 从[挂载点](../../../apps/tauri/src/renderer/features/transfers/transfer-center-host.tsx)进入[传输中心](../../../apps/tauri/src/renderer/features/transfers/transfer-center.tsx)，按[任务归属](../../../apps/tauri/src/renderer/features/transfers/transfer-scope.ts)选择任务，再进入[弹层](../../../apps/tauri/src/renderer/features/transfers/transfer-popover.tsx)。按钮分别使用[稳定文案](../../../apps/tauri/src/renderer/features/common/stable-button-content.tsx)与[危险操作确认](../../../apps/tauri/src/renderer/features/common/confirm-action-dialog.tsx)。
- GPUI 从[会话布局](../../../apps/gpui/src/session/layout.rs)进入[任务栏](../../../apps/gpui/src/session/transfer_strip.rs)，由[传输中心](../../../apps/gpui/src/library/transfers.rs)维护当前任务范围、筛选条件和待返回的命令。[弹层](../../../apps/gpui/src/library/transfers/view.rs)按[任务属性](../../../apps/gpui/src/library/rows.rs)显示操作，强制丢弃使用[通用确认](../../../apps/gpui/src/ui/confirm.rs)。
- 两端调用[传输命令](../../../crates/fileterm-runtime/src/commands/transfer_commands.rs)。[清理服务](../../../crates/fileterm-runtime/src/services/transfers/cleanup.rs)再次核验任务状态。新快照与进度事件的合并、历史保留和目录刷新见[传输事件](transfer-events.md)。

## 第 80 批确认期间与提交后收到新快照

[传输中心](../../../apps/tauri/src/renderer/features/transfers/transfer-center.tsx)把任务数组交给[弹层](../../../apps/tauri/src/renderer/features/transfers/transfer-popover.tsx)。原来每次快照按任务状态猜测请求是否结束，未完成的断点丢弃会提前恢复按钮，点击却仍被请求集合拦住。现在由请求结束回调统一释放忙态。确认强制丢弃时再次核对编号及 cleanupPending，清理已完成或任务已移除时不再发送。

[浏览器回归](../../../apps/tauri/tests/browser/capture-dialog-previews.py)在修复前复现了忙态提前消失和失效确认仍发出请求。更新快照后核对暂停、终止、恢复、丢弃及同一行其他按钮禁用，另验撤销清理标记后确认无请求，恢复标记可重开。Tauri 与 Docker Web 共用此弹层。[GPUI Metal](../../../apps/gpui/src/visual/region_previews/tasks.rs)向会话回写新修订号后检查禁用状态，失效确认沿用[交互测试](../../../apps/gpui/src/library/transfers/interaction.rs)。[四组预览](../region-previews/index.html?client=compare&q=tasks-)使用合成任务，未操作真实断点。

## 第 62 批清理范围和重试

[原版弹层](../../../apps/tauri/src/renderer/features/transfers/transfer-popover.tsx)和 [GPUI](../../../apps/gpui/src/library/transfers.rs) 以前都按非活动状态启用清理，导致只剩不可续传的中断项时点击无效。现在按共享服务的终态条件筛选。[恢复预览](../region-previews/index.html?client=compare&q=tasks-recovery)和[操作中预览](../region-previews/index.html?client=compare&q=tasks-resuming)均应禁用清理。

[交互回归](../../../apps/gpui/src/library/transfers/interaction.rs)点击清理后注入失败，再次点击后先推送另一任务的进度，再回送清理快照。核对失败保留原行、成功释放请求并移除历史、在途任务保持最新进度。使用模拟回调，未执行真实文件清理。

## 逐条核对

| 操作路径                             | 原版行为和本次修复                                                                                                                                                           | 验证边界                                                                                                            |
| ------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| 远程桌面 → 底栏 → 详情               | 原先入口可见却取不到会话任务。RDP、VNC 在非全屏下按会话显示。锁屏、本地终端或展开的桌面关闭弹层。活动连接配置改变时，即使标签 ID 相同也重置筛选。                            | RDP、VNC 合成会话点击、连接身份切换测试。未连接真实桌面。                                                           |
| 详情 → 状态 → 方向 → 清理            | 先筛选，再按时间倒序取前 24 条。“进行中”包含暂停或中断，隐藏清理。其它筛选只提交当前可见、已完成、失败或取消且不可续传、无需清理断点的任务。暂停和中断只能通过行内操作处理。 | 回归保留可恢复失败项和排队项，清理中拒绝第二批请求。中英文、640 和 1280 宽度、四档缩放下检查按钮边界。              |
| 上传或下载 → 暂停或终止              | 可续传任务暂停，不可续传任务直接终止。原先普通终止也弹确认。按任务记录具体请求，不阻塞另一行。失败解除该行锁并显示错误，允许重试。                                           | 分别点击两行，模拟暂停返回错误后再次发起。                                                                          |
| 已暂停、中断或失败 → 继续或丢弃      | 普通丢弃直接执行。续传期间只改变对应按钮文案，同一行的另一操作禁用。各状态的入口条件见[任务行](transfer-rows.md)。                                                           | 点击继续与丢弃，检查同排尺寸、文案占位和禁用状态。                                                                  |
| 上次清理失败 → 丢弃 → 取消或强制丢弃 | 使用原版标题与风险说明。初始焦点放在取消上。显式确认后再检查弹层、连接身份、任务和可用动作，防止旧确认提交到已变化的任务。                                                   | Enter 取消、正常确认、任务更新和弹层关闭后确认均有[回归](../../../apps/gpui/src/library/transfers/interaction.rs)。 |

## 预览与未验证项

[十二组并排预览](../region-previews/index.html?client=compare&q=tasks-)共用[任务样本](../../../apps/gpui/src/visual/transfer_regions.json)。[Tauri 预览](../../../apps/tauri/tests/browser/fixtures/tool-preview.tsx)与 [GPUI 预览](../../../apps/gpui/src/visual/region_previews/tasks.rs)通过实际控件进入详情、筛选、确认和忙碌状态，拦截测试命令。MCP 和 CLI 底栏按组件边界截取。合成路径没有指向用户的文件。

GPUI 仍会保留任务锁直到命令返回。原版可在收到进度事件后提前恢复文案。清理按钮预留转圈图标宽度以避免布局跳动。尚未实测网络中断和重新连接、跨机器断点恢复、真实临时文件清理、系统字体差异以及 Windows 和 Linux 原生交互。

## 第 61 批测试依据 · 4.04

[GPUI 回归](../../../apps/gpui/src/library/transfers/interaction.rs) 中的 `force_discard_defaults_to_cancel_and_rechecks_task` 于第 60 批全套测试通过。强制丢弃进入二次确认，验证默认取消、任务过期、关闭与确认。限独立队列。

## 第 111 批请求期间关闭与重开

传输弹层内暂停、继续、丢弃或清理尚未返回时，关闭弹层后再打开：Tauri 原来随弹层卸载丢失请求锁，允许重复提交。现将请求状态提升到常驻的传输中心，按任务保留忙态，清理使用独立锁；重新打开仍可看到处理状态，失败回调释放锁并允许重试。筛选与确认弹窗仍按弹层生命周期重置。Docker Web 共用同一实现，GPUI 原本在中心维护请求锁。

[Tauri 浏览器回归](../../../apps/tauri/tests/browser/transfer-popover-lifecycle.mjs)用受控 Promise 覆盖暂停失败重试及清理请求重开；[GPUI 窗口回归](../../../apps/gpui/src/library/transfers/interaction.rs)覆盖暂停与清理请求的关闭、重开及失败解锁。[四外观并排预览](../region-previews/index.html?client=compare&q=tasks-busy)由双方实际点击关闭并重开后截取，使用合成任务和拦截回调。未执行真实远端传输或跨平台原生窗口验证。
