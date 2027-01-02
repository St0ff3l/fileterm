# 日志设置：偏好事件与保存顺序

从设置页进入“日志”：Tauri 和 Web 共用[日志面板](../../../apps/tauri/src/renderer/features/settings/settings-modal/panels/logs-settings-panel.tsx)与[记录设置](../../../apps/tauri/src/renderer/features/settings/settings-modal/panels/diagnostic-log-settings.tsx)。基础日志和 15 个详细分类分别提交局部更新；[共享服务](../../../crates/fileterm-runtime/src/commands/ui_preferences_commands.rs)在偏好文件锁内合并字段后写入并发送事件。Tauri 的目录按钮打开本机目录，Web 对应按钮下载日志。

GPUI 的[日志设置](../../../apps/gpui/src/settings/about.rs)通过同一共享服务同步写入；[偏好事件处理](../../../apps/gpui/src/settings/events.rs)重新读取当前值，避免直接采用可能过期的事件快照。Tauri/Web 现在也在事件后读取当前偏好，以请求序号排除旧读取；保存期间收到更新后不再用迟到保存回执覆盖新状态。切换 API 或离开组件后，旧回执不能修改新实例。读取失败时保留原状态并显示错误，后续成功读取清除错误。

[Chromium 夹具](../../../apps/tauri/tests/browser/logging-settings.mjs)覆盖基础日志、分类局部保存、保存失败、外部更新、迟到保存回执、旧事件、乱序读取、读取失败后恢复、API 切换，以及中英文 3/2/1 列布局。GPUI 已有测试覆盖分类独立保存和布局，本轮仅对照源码，因磁盘不足未运行 GPUI 测试。独立窗口、真实跨进程事件和日志目录操作仍需实机验证；首次读取失败目前需要离开设置再进入或等待后续偏好事件触发读取，缺少独立重试按钮。日志设置双端截图尚未补齐。
