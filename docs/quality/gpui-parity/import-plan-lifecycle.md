# 连接导入计划生命周期

第 89 批对照[导入预览](../../../apps/tauri/src/renderer/features/connections/connection-import-preview-modal.tsx)、[Tauri 和 Web 状态](../../../apps/tauri/src/renderer/hooks/use-connection-import-plan.ts)及 [GPUI 预览释放](../../../apps/gpui/src/manager/exchange/dialog.rs)。GPUI 关闭预览时释放未提交计划，Tauri 和 Web 原先只移除界面状态，运行时仍持有输入。现在两端通过[共享命令](../../../crates/fileterm-runtime/src/commands/import_commands.rs)按计划 ID 释放，重复释放安全，不影响其他计划。

关闭、锁屏、替换预览、组件卸载或旧选择器迟到时释放相应计划。旧提交完成后只关闭对应预览，避免清掉新计划。失败时保留正常导入错误反馈，清理调用失败会提示。提交成功后计划已由共享服务消费，随后的释放是幂等操作。[未选中状态](../region-previews/index.html?client=compare&q=connection-import-none)补充取消验证步骤，界面本身未变。

[浏览器生命周期测试](../../../apps/tauri/tests/browser/connection-import-lifecycle.mjs)在 StrictMode 下模拟上述顺序，包括锁屏后立即解锁和卸载后迟到。[共享命令测试](../../../crates/fileterm-runtime/src/commands/import_commands.rs)验证只删除指定计划，[Web RPC 测试](../../../apps/tauri/src-tauri/src/web/tests.rs)通过服务器路由验证同一边界。原生文件选择器、服务器进程被强制终止或客户端失联时的自动回收未验证。
