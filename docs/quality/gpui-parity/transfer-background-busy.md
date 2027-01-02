# 后台连接期间的传输底栏

路径 4.02 的补充核对。Tauri 的 `workspace-tabs-session-actions.ts` 在后台连接开始时通过 `onBusyChange(true)` 更新工作区状态，`TransferBar` 随之显示“更新中...”。GPUI 的 `session/opening.rs` 在 `connecting_profiles` 中登记连接，`session/transfer_strip.rs` 根据该集合计算底栏文案。

修复前，GPUI 后台连接登记后没有通知重绘，底栏可能一直显示“0 个任务运行中”，直到其他事件触发刷新。现在登记后台连接后立即通知，完成时继续由原有回调清理状态和刷新。

`background_open_updates_the_transfer_summary_before_completion` 保持异步连接未完成，验证底栏立即更新，并在失败回调后恢复。修复前测试失败，修复后通过。[双端底栏预览](../region-previews/index.html?client=compare&q=workspace-background-pending)展示暗色、亮色及经典样式。

本次使用受控异步任务，没有连接真实 SSH 服务器。其他引起全局忙碌状态的操作仍需分别沿调用链核对。
