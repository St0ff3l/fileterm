# 6.02 进程详情

以 `origin/main` 的 `321d4f8f` 为基准。原清单假定进程操作会弹出权限确认。实际入口只读，表中没有终止进程、提权和右键操作。不要添加不存在的操作。

## 入口和状态

- Tauri 从 `features/system/system-process-panel.tsx` 的内存、CPU、命令排序切换到详情按钮或具体进程行。无回调时禁用。经 `system-sidebar.tsx`、`system-sidebar-shell.tsx` 与 `layout/app-main-workspace.tsx` 到 `workspace/workspace-stage.tsx`，按会话及请求版本重新挂载，详情按钮不指定 PID，点击行指定 PID。GPUI 对应 `session/sidebar/details.rs` 和 `session/sidebar/inspector/mod.rs` 的 `show_monitor`，复用标签并重置筛选、选中和 CPU 降序。
- `features/system/process-workspace.tsx` 和 `monitoring-overlay.tsx` 先判断线，再判能力、停止、启动、延迟。监控对象存在但缺少阶段时遮挡旧数据，完全没有监控对象时仍可查看快照。GPUI 已纠正缺少阶段时仍显示旧进程的问题，补齐文案、零时间戳隐藏和 CPU 原始小数位。
- 按 PID、用户或命令筛选，首尾去空白并忽略大小写。空字段用破折号展示，不参与匹配。筛掉选中项暂时隐藏详情，清空后按 PID 恢复。空白区域取消选择。GPUI 在同一遍筛选中获取选中详情，命令支持选择和滚动，替换原有的固定高度截断。
- 对照 `network-socket-table.tsx`、`network-connections-model.ts` 和 `process-workspace.css`，GPUI 的 `inspector/grid.rs` 增加键盘选行、用户空值末排、数字段自然排序、窄列内边距和 CPU 条隐藏。共享网格也支持在网络监听行按回车或空格选中。

## 验证范围

[进程详情对照](../region-previews/index.html?client=compare&q=进程详情)使用同一份合成进程数据。列表、选中长命令、筛选、无匹配、延迟、启动、停止、断线、无能力和窄窗口各有四种外观。没有执行远端命令。

仍需实机验证不同系统区域设置下的时间和字符排序、极长命令选择、复制、键盘焦点返回、数据刷新中 PID 复用与跨会话切换。GPUI 按设计像素近似 CSS 的 ch 单位，详情超过 140 逻辑像素可滚动，Tauri 由内容撑开。未将这两项记为完全相同。

在 560 × 720 视口复查，修正标题行高后，搜索框和表头纵向位置已接近。Tauri 对表体高度向下取整到完整行，GPUI 仍填满剩余区域，表格下边界不同。字重、搜索框底色、CPU 条端点和长命令换行也有差异。第 26 批在[共享表格](network-connections.md)补齐滚动结束吸附、PID 键盘焦点轮廓和鼠标选区保护，重录全部进程场景。表格外空白区点击清除与跨单元格选择仍待核对。
