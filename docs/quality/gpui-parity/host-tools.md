# 主机工具

## SSH 会话 → 主机工具 → tmux → 展开会话 → 接入 tmux

[Tauri 列表和详情](../../../apps/tauri/src/renderer/features/host-tools/host-tools-content.tsx)按 SSH 会话和修订号区分目标。服务行展开后显示详情，原版没有服务启停右键菜单。服务筛选、缓存、刷新和分页另列 6.03。

[GPUI 入口](../../../apps/gpui/src/session/host_tools/mod.rs)检查连接状态、设备类型和 Shell 集成能力。[操作](../../../apps/gpui/src/session/host_tools/actions.rs)仅对当前选中且通过[数字会话标识检查](../../../apps/gpui/src/session/host_tools/query.rs)的 tmux 行开放接入。原先确认后立即关闭，失败提示留在列表。现在提醒先回到空白 Shell 提示符，初始焦点在取消。提交时锁定操作，带上目标修订号写入终端。失败在原弹窗显示错误并允许重试。[回包](../../../apps/gpui/src/session/host_tools/state.rs)检查目标和请求序号，仅成功时按弹窗 ID 关闭。

[受控测试](../../../apps/gpui/src/session/host_tools/regression.rs)覆盖提交中 Escape、失败、重试成功及修订号变化。[双端预览](../region-previews/index.html?client=compare&q=tools-tmux-attach)覆盖确认、等待和失败。尚未连接真实 tmux，焦点返回、远端错误细分、侧栏标题高度、关闭按钮、字体与阴影仍待核对。容器提权、日志和进程列表的完整分支未计入本条。
