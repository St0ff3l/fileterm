# 8.02 锁屏与焦点

从 [会话安全](../../../apps/tauri/src/renderer/hooks/use-session-security.ts) 进入 [锁屏组件](../../../apps/tauri/src/renderer/features/security/session-lock-screen.tsx)，主窗口接收密码，子窗口引导返回。对照 GPUI 的 [锁屏](../../../apps/gpui/src/lock_screen.rs) 与 [安全设置](../../../apps/gpui/src/settings/security.rs)。

修改超时后原先沿用旧空闲时间，缩短超时可能立刻锁屏。现在仅超时值或是否有密码发生变化时重置计时，同值刷新不延后锁屏。已锁定时保留认证要求。

检查空密码、错误后清空并聚焦、重复提交、重试成功返回首页及子窗口返回主窗口。[并排预览](../region-previews/index.html?client=compare&q=security-lock-) 展示初始焦点与错误态，未验证抖动节奏、系统唤醒、启动读取失败及三端原生焦点切换。

## 原生菜单

8.03 从 [Tauri 托盘与菜单](../../../apps/tauri/src-tauri/src/lib/menu.rs) 追到 [运行时分发](../../../apps/tauri/src-tauri/src/lib/runtime.rs)、[焦点窗口](../../../apps/tauri/src-tauri/src/lib/platform.rs) 和 [工作区](../../../apps/tauri/src/renderer/features/layout/app-main-workspace.tsx)。显示、管理器、退出确认和直接退出对照 [GPUI 托盘](../../../apps/gpui/src/tray.rs)，锁屏时不打开管理器。

[macOS 原生菜单](../../../apps/gpui/src/chrome/menubar/native.rs) 之前对主窗口直接请求关闭整窗。现在和[快捷键](../../../apps/gpui/src/tabs.rs)共用关闭路径。主机工具打开时先收起，忙时不关闭标签，有分屏先关当前分屏。子窗口继续走编辑器或表单关闭保护。Windows/Linux 的 [自绘菜单](../../../apps/tauri/src/renderer/features/layout/window-menubar.tsx) 显式请求关闭窗口，保留 Alt+F4 提示。测试覆盖主窗口新建再关闭标签、主机工具优先、子窗口关闭和锁屏禁用。未验证桌面环境抢占快捷键、Wayland 激活与托盘原生截图。
