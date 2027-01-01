# 终端输入、日志和串口控制

第 40 批以 origin/main 的 321d4f8f 为基准。[返回九组清单](paths.md)

## 右键分流

[Tauri 文档捕获](../../../apps/tauri/src/renderer/components/terminal-lifecycle-interactions.ts)阻止 xterm 鼠标上报，打开[菜单](../../../apps/tauri/src/renderer/components/terminal-context-menu.tsx)之前检查点击位置、按键和右键粘贴偏好。普通右键可直接粘贴，Shift 或 Control 保留菜单。macOS 的 GPUI 平台在分派前把 Control 加左键改为右键并清除 Control。[终端鼠标入口](../../../apps/gpui/src/ui/terminal/mouse.rs)现在补查 AppKit 当前按下事件，避免把菜单请求误发为剪贴板输入。

[视口](../../../apps/gpui/src/session/terminal.rs)先激活鼠标下的分屏。[菜单目标](../../../apps/gpui/src/session/terminal/actions.rs)固定窗格、会话版本和选区，执行前复核。Vim 视觉选择可以复制，粘贴选区仅使用实际选中文本。沿用[菜单画面](../region-previews/index.html?client=compare&q=workspace-find-menu)。单测覆盖修饰键决策，真实触控板、辅助点击和剪贴板写入未实测。

## 日志导出

[标签弹层](../../../apps/tauri/src/renderer/features/layout/app-modal-portals.tsx) → [标签操作](../../../apps/tauri/src/renderer/hooks/workspace-tabs-context-actions.ts)或[终端菜单](../../../apps/tauri/src/renderer/components/terminal-view-actions.ts) → [共享日志准备](../../../crates/fileterm-runtime/src/services/session_logs.rs)。[GPUI 标签](../../../apps/gpui/src/tabs/menu.rs)现在对 FTP、SVN 同时禁用并在执行时复核。终端右键取当前分屏，标签菜单取点击的标签。

[GPUI 导出](../../../apps/gpui/src/session/terminal/actions.rs)复用原版准备结果，保留串口轮转日志顺序和连接配置的有效日志目录，无效目录退回文档或主目录。路径框前、返回后和状态反馈前检查锁定。已有文件仍由独占创建保护。测试覆盖合成目录传递、取消、写入、同名文件内容保留、锁定时返回和断线提示。无效目录仅做源码核对。

[并排预览](../region-previews/index.html?client=compare&q=workspace-log-)显示标签页成功和断线两种结果。Tauri 夹具复用错误格式化和状态条结构，GPUI 使用工作区状态条。没有向用户目录导出日志。终端内 Tauri 的 onStatus 为可选回调，当前三个 TerminalView 入口未显式传入，GPUI 两个入口都提供反馈。原版标签错误格式化会给已有“失败”的标题再追加失败字样，GPUI 保留一次。3.16 仍需核对原生对话框标题、log/txt 筛选和三端重名授权，不能将连接配置导出的独占创建策略直接放宽。

## 串口线路

[原版工具栏](../../../apps/tauri/src/renderer/features/serial/serial-toolbar.tsx)与[样式](../../../apps/tauri/src/renderer/styles/features/serial.css) → [GPUI 线路控制](../../../apps/gpui/src/session/serial/lines.rs) → [运行时](../../../crates/fileterm-runtime/src/sessions/serial/control.rs)。初始或刷新失败时 RTS 按原版允许手动控制，回报自动管理后禁用设置和脉冲。硬件流控与 RS-485 在运行时仍拒绝手动 RTS。断开和传输忙时禁用。脉冲 100 毫秒，Break 250 毫秒。补回闪电图标、状态分段换行、分隔点、活动颜色与错误省略。

[清空与复位](../region-previews/index.html?client=compare&q=workspace-serial-)默认焦点为取消。确认回调检查原会话代次，随后复核可见、连接、传输和操作状态。两端均从工具栏按钮打开，Tauri 验证取消焦点，GPUI 录制后 Escape 取消且未开始线路操作。未操作真实串口。弹框原图 540×154 与 675×191，后者为 125% 缩放。字形、边缘与高度差留待同缩放验收。

## 缩放目标

[视图菜单](../../../apps/tauri/src/renderer/features/layout/window-menubar.tsx) → [终端交互](../../../apps/tauri/src/renderer/components/terminal-lifecycle-interactions.ts) → [字号调整](../../../apps/tauri/src/renderer/components/terminal-lifecycle-core.ts)。对照 [GPUI 菜单](../../../apps/gpui/src/chrome/menubar.rs)、[滚轮](../../../apps/gpui/src/ui/terminal/mouse/wheel.rs)和[缩放](../../../apps/gpui/src/session/terminal/zoom.rs)。界面缩放锁禁用菜单项，终端锁保留菜单入口并阻止字号变更。菜单使用活动窗格，修饰滚轮按鼠标位置，捏合需要活动终端。回归覆盖按连接共享、上下限、重置、锁定和分屏目标。真实跨屏手势、WebView 重定向与系统快捷键抢占仍待验证。
