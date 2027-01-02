# 主机工具

## 第 79 批服务与会话原文筛选

[运行时](../../../crates/fileterm-runtime/src/commands/host_tools.rs)返回服务列和 tmux 固定前缀。[Tauri](../../../apps/tauri/src/renderer/features/host-tools/host-tools-model.ts)保留末列内部空格。[GPUI](../../../apps/gpui/src/session/host_tools/query.rs)原来重新拼接所有单词，导致两个会话显示同名，按原文搜索也没有结果。现在仅拆固定字段，保留描述和会话名称。[双端预览](../region-previews/index.html?client=compare&q=tools-services-filter)按含两个空格的服务说明筛选并展开。

双端解析测试验证连续空格，GPUI 另验筛选只命中对应编号。本机 tmux 3.8 独立服务创建单空格、双空格两个会话，运行源码中的列表命令，独立 PTY 按编号附加并用 list-clients 核验目标后分离。此项未经过应用 SSH 通道。

## SSH 会话 → 主机工具 → tmux → 展开会话 → 接入 tmux

[Tauri 列表和详情](../../../apps/tauri/src/renderer/features/host-tools/host-tools-content.tsx)按 SSH 会话和修订号区分目标。服务行展开后显示详情，原版没有服务启停右键菜单。服务筛选、缓存、刷新和分页另列 6.03。

[GPUI 入口](../../../apps/gpui/src/session/host_tools/mod.rs)检查连接状态、设备类型和 Shell 集成能力。[操作](../../../apps/gpui/src/session/host_tools/actions.rs)仅对当前选中且通过[数字会话标识检查](../../../apps/gpui/src/session/host_tools/query.rs)的 tmux 行开放接入。原先确认后立即关闭，失败提示留在列表。现在提醒先回到空白 Shell 提示符，初始焦点在取消。提交时锁定操作，带上目标修订号写入终端。失败在原弹窗显示错误并允许重试。[回包](../../../apps/gpui/src/session/host_tools/state.rs)检查目标和请求序号，仅成功时按弹窗 ID 关闭。

[受控测试](../../../apps/gpui/src/session/host_tools/regression.rs)覆盖提交中 Escape、失败、重试成功及修订号变化。[双端预览](../region-previews/index.html?client=compare&q=tools-tmux-attach)覆盖确认、等待和失败。尚未通过应用连接远端 tmux，焦点返回、远端错误细分、侧栏标题高度、关闭按钮、字体与阴影仍待核对。容器提权、日志和进程列表的完整分支未计入本条。

## 第 28 批 · 服务、进程与容器

[Tauri 侧栏](../../../apps/tauri/src/renderer/features/layout/host-tools-wing.tsx)在原生标题栏模式显示紧凑关闭按钮。旧预览强制使用自绘菜单栏，GPUI 在 macOS 上又没有标题行关闭入口。现按平台渲染，补齐 14 px 圆角、描边和关闭动作。保留侧边把手，Windows 和 Linux 仍使用独立栏。空目标与 SSH 重连保留所选模块，目标变化仍销毁授权、筛选和行详情。

- [服务说明筛选](../region-previews/index.html?client=compare&q=tools-services-filter)。对照[解析器](../../../apps/tauri/src/renderer/features/host-tools/host-tools-model.ts)与[查询模型](../../../apps/gpui/src/session/host_tools/query.rs)。搜索名称、ID、状态与字段，匹配时显示固定表头，展开加载状态和说明。每次加载 100 行，筛选恢复首批，刷新失败保留旧行，重试清错。原版没有启停服务菜单。滚动超过 100 行时的焦点和位置待实测。
- [进程按用户筛选](../region-previews/index.html?client=compare&q=tools-processes-filter)。按 CPU、内存降序，PID 或命令升序。原来仅显示 basename，现保留可执行文件路径供显示和搜索。Tauri 显示整条命令，GPUI 仍剔除可能携带凭据的参数。名称排序仍按 Rust 字符串比较，未验证多语言排序。
- [容器统计不参与筛选](../region-previews/index.html?client=compare&q=tools-containers-filter)。查询 18 MiB 时不再匹配动态内存。筛选、分页或刷新导致详情卸载时，保留选中 ID，清除输出与请求编号。清空筛选后旧详情不能回填。提权快照在当前会话内保留原采样时间，切回时按剩余时间轮询，退出提权清除快照，恢复普通列表。统计错误时保留上次采样、手动刷新与轮询竞争、日志文本选择仍需对齐。

[回归测试](../../../apps/gpui/src/session/host_tools/regression.rs)通过输入控件的编辑事件触发筛选。预览使用合成数据，未连接真实服务器。标题栏与行文字的字重、关闭图标尺寸和平台缩放仍需实机确认。

## 第 29 批 · 容器详情、统计与授权

- 6.08 从 [HostToolDetail](../../../apps/tauri/src/renderer/features/host-tools/host-tools-content.tsx) 展开详情或日志。[GPUI 输出区](../../../apps/gpui/src/session/host_tools/actions.rs)跟随列表滚动，去掉固定高度内层滚动区。请求中禁用操作，成功显示可选文本，空结果显示空提示，截断时保留内容并在下方提示，失败可重试。[六种输出状态](../region-previews/index.html?client=compare&q=tools-containers-output-)包含拖选。Metal 测试核对选中文本，未读取系统剪贴板。macOS 选区取当前外观的系统颜色，深色采样为 #3F638B，与 Chromium 的 #385575 仍有差异。
- 6.09 从同文件 HostToolList 进入[列表与统计](../region-previews/index.html?client=compare&q=tools-containers-list-)。[状态机](../../../apps/gpui/src/session/host_tools/state.rs)先提交列表，再按容器 ID 合并统计。统计失败保留上一轮，空样本成功则清空。列表失败停止轮询。后台刷新期间手动刷新排队，旧请求不覆盖新结果。[查询](../../../apps/gpui/src/session/host_tools/query.rs)区分权限不足、工具缺失与无效响应。另见 [tmux 缺失](../region-previews/index.html?client=compare&q=tools-tmux-list-missing)。
- 6.10 对照[工作区](../../../apps/tauri/src/renderer/features/layout/app-main-workspace.tsx)与[授权表单](../../../apps/tauri/src/renderer/features/files/root-access-modal.tsx)。[GPUI 授权](../../../apps/gpui/src/session/host_tools/actions.rs)仅为当前 SSH 配置已存密码显示掩码，聚焦即改为手动输入，空值可提交。提交时禁用取消，拒绝后保留输入，关闭后丢弃迟到结果。[授权预览](../region-previews/index.html?client=compare&q=tools-containers-auth-)使用合成数据。GPUI 复用授权成功的首份列表，Tauri 会再请求一次。真实 Docker、免密 sudo、焦点返回和跨平台输入法仍待实机。
