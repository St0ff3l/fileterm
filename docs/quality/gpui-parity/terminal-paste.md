# 终端右键与设备多行粘贴

基线为 Tauri `321d4f8f`。从[终端右键菜单](../../../apps/tauri/src/renderer/components/terminal-context-menu.tsx)进入[粘贴动作](../../../apps/tauri/src/renderer/components/terminal-view-actions.ts)，由[终端视图](../../../apps/tauri/src/renderer/components/use-terminal-view.ts)判定串口、设备模式、激活、连接和传输状态。[多行确认](../../../apps/tauri/src/renderer/components/terminal-view.tsx)和[发送保护](../../../apps/tauri/src/renderer/features/terminal/use-network-device-paste.ts)分别管理选择和取消。

- [GPUI 右键](../../../apps/gpui/src/session/terminal.rs) → [菜单快照](../../../apps/gpui/src/session/terminal/actions.rs) → [焦点与输入](../../../apps/gpui/src/ui/terminal/input.rs)。无选区时禁用粘贴选区，Vim 视觉选区仅可复制。右键保存选区快照，执行前检查窗格和修订，恢复焦点。快捷键和鼠标粘贴也进入同一个输入处理器。
- [设备粘贴](../../../apps/gpui/src/session/terminal/paste.rs) → 取消、直接发送、逐行发送 → 等待提示符。修正仅以 CR 换行时密码和确认问题可能被后续提示符掩盖的问题。分页或 CLI 报错后紧跟中文时也要停。发送前及每次等待期间检查会话类型、修订、激活窗格、设备模式与串口占用，设备模式退出后不能沿用旧确认。
- 测试 `multiline_device_paste_requires_current_target_and_consent` 使用隔离队列覆盖无提示符、确认后修订变化、等待回执、250 毫秒边界、输入法、切换模式及离页。解析测试覆盖 CR、ANSI、中文相邻字符和丢包。未向真实设备发送命令。
- 第 20 批对照 [TerminalView](../../../apps/tauri/src/renderer/components/terminal-view.tsx) 和 [resolvePaste](../../../apps/tauri/src/renderer/features/terminal/use-network-device-paste.ts)。等待选项保留到当前终端释放，SSH 默认勾选，串口默认关闭。识别失败后取消勾选、取消弹窗再打开沿用此选择，每次需要重新确认。错误输出、诊断记录、弹窗切换后的焦点与中文换行待核对，[三组对照](../region-previews/index.html?client=compare&q=workspace-paste-)使用合成会话。右键的分屏、日志和清屏分支另行跟踪。

## 第 32 批写入失败与焦点

[原版 resolvePaste 与 sendTerminalPasteLines](../../../apps/tauri/src/renderer/features/terminal/use-network-device-paste.ts) → [GPUI 粘贴任务](../../../apps/gpui/src/session/terminal/paste.rs) → [写入回执](../../../apps/gpui/src/session/terminal.rs)。多行确认中取消等待 → 逐行发送 → 首行被拒绝时停止后续发送，原终端显示本地错误行，焦点返回终端。带回执的写入由粘贴或串口快捷发送各自显示错误，普通输入仍将错误交给全局处理。

按 terminal:device-paste 记录标签、协议、模式、结果、成功写入行数和耗时，排除剪贴板与设备回显内容。区分无初始提示符、分页、交互提问、命令错误、输出缺口、等待超时、写入失败、主动中断和完成。定时模式不受提示符超时约束。

[写入失败并排预览](../region-previews/index.html?client=compare&q=workspace-paste-write-failed)使用合成会话。Tauri 拒绝写入并检查诊断结果，GPUI 断开测试写入队列。回归覆盖回执丢失后没有第二行、提示正文、焦点和停止原因。未核对真实设备写入及日志落盘时序。

复录时发现左栏缺少监控数据。[原版工作区](../../../apps/tauri/src/renderer/hooks/use-app-workspace.ts)以当前 SSH 配置的设备模式、连接级覆盖、配置开关、全局默认和会话能力决定可见性。[GPUI 侧栏](../../../apps/gpui/src/session/sidebar/model.rs)额外用会话设备模式隐藏仪表，导致连接仍为服务器而终端使用设备粘贴时左栏空白。已移除额外条件，缺少 SSH 配置时不显示，未配置的默认值跟随共享包的 true。仅影响显示，不开启采集。回归覆盖配置与会话模式不同、覆盖项和能力禁用。

并排图中仍可见等待复选框与说明文字换行不同，错误弹窗高度、终端字重、监控网络图和文件列表列宽仍有偏差。待对照不同缩放下的实机布局。
