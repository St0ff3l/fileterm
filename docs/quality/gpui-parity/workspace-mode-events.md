# 工作区模式：跨窗口事件与保存

[Tauri/Web 设置页](../../../apps/tauri/src/renderer/features/settings/settings-modal/panels/workspace-mode-settings-panel.tsx)提供默认模式和多服务器管理模式。默认模式显示概览内容选项，服务器模式显示拓扑探测间隔；两者由[设置控制器](../../../apps/tauri/src/renderer/features/settings/settings-modal/controller/layout.ts)保存。应用外壳与设置页共用[工作区模式 hook](../../../apps/tauri/src/renderer/features/layout/use-workspace-mode.ts)。[GPUI 设置](../../../apps/gpui/src/settings/preferences.rs)和[模式卡片](../../../apps/gpui/src/settings/workspace.rs)使用相同条件分支，同步写入共享偏好，并在事件到达后读取最新值。

Tauri/Web 的模式 hook 在挂载和收到事件后读取当前持久化值，排除旧事件和乱序读取。设置页在有更新事件时丢弃迟到保存回执或回滚，保存中拦截重复提交；读取失败时设置页提示并保留最后已知值，后续事件读取成功后恢复。[共享服务](../../../crates/fileterm-runtime/src/commands/ui_preferences_commands.rs)按字段合并并写入偏好。

[Chromium 夹具](../../../apps/tauri/tests/browser/workspace-mode-concurrency.mjs)使用实际设置控件、控制器和应用外壳 hook，覆盖迟到成功与失败、重复提交、旧事件、乱序读取、普通失败回滚及重试、读取失败与恢复、过期初始值的重新加载。GPUI 本轮为源码核对，尚未运行原生窗口测试。真实多窗口、Web 连接中断、主窗口不在设置页时的读取失败提示，以及双端截图仍待验证。

另发现[概览内容控制器](../../../apps/tauri/src/renderer/features/settings/settings-modal/controller/overview.ts)也会用迟到回执或回滚覆盖更新事件；该问题尚未复现和修复，继续列为待查。
