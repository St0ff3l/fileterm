# 版本控制自动刷新生命周期

第 98 批沿 Tauri [工作副本状态与差异刷新](../../../apps/tauri/src/renderer/features/version-control/working-copy.tsx) → [调度器](../../../apps/tauri/src/renderer/features/version-control/use-working-copy-auto-refresh.ts)检查切页、等待和恢复。旧刷新在切页时仍未结束，再激活页面时新调度器发现请求进行中会直接退出；旧调度器完成时还可能清除新定时器，导致后续自动刷新停止。

现在旧调度器取消后不会再操作共享定时器；重新激活或定时器触发时若仍有请求执行，会重新安排后续轮询。受控 Promise 回归覆盖旧请求完成前重新激活、旧请求超过一个轮询周期，以及停用后不再安排刷新。此改动不改变工作副本操作或界面。

GPUI 的[计时与可见性判断](../../../apps/gpui/src/session/version/view.rs)和[激活时刷新](../../../apps/gpui/src/session/version/mod.rs)使用独立流程；本机临时 Git 仓库回归覆盖修改、切换与差异刷新。该测试和模拟回包不代表真实 SSH 网络中断、多窗口及 Windows/Linux 原生切换已验证。

工作区 renderer 545 项、GPUI 本机 Git 定向 1 项通过；类型、lint 和格式检查通过。
