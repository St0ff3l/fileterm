# 服务器批量命令预览与提交

第 109 批沿 [Tauri 批量弹窗](../../../apps/tauri/src/renderer/features/server-management/server-command-batch-dialog.tsx)、[GPUI 批量弹窗](../../../apps/gpui/src/manager/dashboard/batch.rs)及[共享批量服务](../../../crates/fileterm-runtime/src/commands/command_batch.rs)核对模板、参数、预览与实际执行。两端原先保留未填写的占位符，而后端将其替换为空；现在预览按后端规则替换，实际命令为空时禁用提交，并在 GPUI 回调中再次检查。重复编号、字面 `$1` 和参数中的占位符均按一次替换处理。

[浏览器回归](../../../apps/tauri/tests/browser/server-batch-preview.mjs)操作实际弹窗并核对发送的模板、参数和空命令；[GPUI 测试](../../../apps/gpui/src/manager/dashboard/batch/tests.rs)核对预览、空命令阻止和填写后提交；[运行时测试](../../../crates/fileterm-runtime/src/commands/command_batch.rs)核对同一合成命令的最终字符串。测试不连接主机或运行远程命令。[双端四外观预览](../region-previews/index.html?client=compare&q=batch-preview-resolved)使用同一模板和参数；Tauri 图为组件隔离浏览器，GPUI 图为测试工作区，背景与缩放不同，不能视为像素验收。

Tauri 使用分组标签和模板列表并列预览，GPUI 使用两个下拉框和纵向预览，属于尚未还原的布局与交互，已列入[进行中计划](../../plans/active/gpui-business-parity.md#批量命令模板选择器待还原)。实际 SSH 执行、三平台原生键鼠和真实异步故障仍待验证。
