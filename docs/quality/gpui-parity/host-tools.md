# 主机工具

## SSH 会话 → 主机工具 → tmux → 展开会话 → 接入 tmux

[Tauri 列表和详情](../../../apps/tauri/src/renderer/features/host-tools/host-tools-content.tsx)按 SSH 会话和修订号区分目标。服务行展开后显示详情，原版没有服务启停右键菜单。服务筛选、缓存、刷新和分页另列 6.03。

[GPUI 入口](../../../apps/gpui/src/session/host_tools/mod.rs)检查连接状态、设备类型和 Shell 集成能力。[操作](../../../apps/gpui/src/session/host_tools/actions.rs)仅对当前选中且通过[数字会话标识检查](../../../apps/gpui/src/session/host_tools/query.rs)的 tmux 行开放接入。原先确认后立即关闭，失败提示留在列表。现在提醒先回到空白 Shell 提示符，初始焦点在取消。提交时锁定操作，带上目标修订号写入终端。失败在原弹窗显示错误并允许重试。[回包](../../../apps/gpui/src/session/host_tools/state.rs)检查目标和请求序号，仅成功时按弹窗 ID 关闭。

[受控测试](../../../apps/gpui/src/session/host_tools/regression.rs)覆盖提交中 Escape、失败、重试成功及修订号变化。[双端预览](../region-previews/index.html?client=compare&q=tools-tmux-attach)覆盖确认、等待和失败。尚未连接真实 tmux，焦点返回、远端错误细分、侧栏标题高度、关闭按钮、字体与阴影仍待核对。容器提权、日志和进程列表的完整分支未计入本条。

## 第 28 批 · 服务、进程与容器

[Tauri 侧栏](../../../apps/tauri/src/renderer/features/layout/host-tools-wing.tsx)在原生标题栏模式显示紧凑关闭按钮。旧预览强制使用自绘菜单栏，GPUI 在 macOS 上又没有标题行关闭入口。现按平台渲染，补齐 14 px 圆角、描边和关闭动作。保留侧边把手，Windows 和 Linux 仍使用独立栏。空目标与 SSH 重连保留所选模块，目标变化仍销毁授权、筛选和行详情。

- [服务说明筛选](../region-previews/index.html?client=compare&q=tools-services-filter)。对照[解析器](../../../apps/tauri/src/renderer/features/host-tools/host-tools-model.ts)与[查询模型](../../../apps/gpui/src/session/host_tools/query.rs)。搜索名称、ID、状态与字段，匹配时显示固定表头，展开加载状态和说明。每次加载 100 行，筛选恢复首批，刷新失败保留旧行，重试清错。原版没有启停服务菜单。滚动超过 100 行时的焦点和位置待实测。
- [进程按用户筛选](../region-previews/index.html?client=compare&q=tools-processes-filter)。按 CPU、内存降序，PID 或命令升序。原来仅显示 basename，现保留可执行文件路径供显示和搜索。Tauri 显示整条命令，GPUI 仍剔除可能携带凭据的参数。名称排序仍按 Rust 字符串比较，未验证多语言排序。
- [容器统计不参与筛选](../region-previews/index.html?client=compare&q=tools-containers-filter)。查询 18 MiB 时不再匹配动态内存。筛选、分页或刷新导致详情卸载时，保留选中 ID，清除输出与请求编号。清空筛选后旧详情不能回填。提权快照在当前会话内保留原采样时间，切回时按剩余时间轮询，退出提权清除快照，恢复普通列表。统计错误时保留上次采样、手动刷新与轮询竞争、日志文本选择仍需对齐。

[回归测试](../../../apps/gpui/src/session/host_tools/regression.rs)通过输入控件的编辑事件触发筛选。预览使用合成数据，未连接真实服务器。标题栏与行文字的字重、关闭图标尺寸和平台缩放仍需实机确认。
