# 终端右键与设备多行粘贴

基线为 Tauri `321d4f8f`。从[终端右键菜单](../../../apps/tauri/src/renderer/components/terminal-context-menu.tsx)进入[粘贴动作](../../../apps/tauri/src/renderer/components/terminal-view-actions.ts)，由[终端视图](../../../apps/tauri/src/renderer/components/use-terminal-view.ts)判定串口、设备模式、激活、连接和传输状态。[多行确认](../../../apps/tauri/src/renderer/components/terminal-view.tsx)和[发送保护](../../../apps/tauri/src/renderer/features/terminal/use-network-device-paste.ts)分别管理选择和取消。

- [GPUI 右键](../../../apps/gpui/src/session/terminal.rs) → [菜单快照](../../../apps/gpui/src/session/terminal/actions.rs) → [焦点与输入](../../../apps/gpui/src/ui/terminal/input.rs)。无选区时禁用粘贴选区，Vim 视觉选区仅可复制。右键保存选区快照，执行前检查窗格和修订，恢复焦点。快捷键和鼠标粘贴也进入同一个输入处理器。
- [设备粘贴](../../../apps/gpui/src/session/terminal/paste.rs) → 取消、直接发送、逐行发送 → 等待提示符。修正仅以 CR 换行时密码和确认问题可能被后续提示符掩盖的问题。分页或 CLI 报错后紧跟中文时也要停。发送前及每次等待期间检查会话类型、修订、激活窗格、设备模式与串口占用，设备模式退出后不能沿用旧确认。
- 测试 `multiline_device_paste_requires_current_target_and_consent` 使用隔离队列覆盖无提示符、确认后修订变化、等待回执、250 毫秒边界、输入法、切换模式及离页。解析测试覆盖 CR、ANSI、中文相邻字符和丢包。未向真实设备发送命令。
- 剩余差异包括 GPUI 每次打开重新初始化等待选项，Tauri 在视图存活期保留选择。错误输出、诊断记录、弹窗切换后的焦点与中文换行待核对，[三组对照](../region-previews/index.html?client=compare&q=workspace-paste-)使用合成会话。右键的分屏、日志和清屏分支另行跟踪。
