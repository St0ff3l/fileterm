# 设置中的 MCP / CLI

对照基线为 `origin/main` 的 `321d4f8f`。范围从设置页入口到权限落盘、复制及本地终端写入。这里的授权针对 MCP 与 CLI 共用的连接和操作权限。实际操作审批弹窗与调用日志各有独立入口。

## 源码与路径

Tauri 的 [面板](../../../apps/tauri/src/renderer/features/settings/settings-modal/panels/agent-settings-panel.tsx)、[控制器](../../../apps/tauri/src/renderer/features/settings/settings-modal/controller/agent.ts)、[初始状态](../../../apps/tauri/src/renderer/features/settings/settings-modal/controller/state.ts)和 [CSS](../../../apps/tauri/src/renderer/styles/features/ai-copilot.css) 对应 GPUI 的 [权限和载入](../../../apps/gpui/src/settings/agent.rs)、[客户端与 CLI](../../../apps/gpui/src/settings/agent/setup.rs)。表中函数名可直接在这几份文件内定位。

| 用户路径             | Tauri                                                                                                                                                                                                             | GPUI 及核对结果                                                                                                                                                                                                                                                                        |
| -------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 打开、离开、迅速重进 | `useAgentSettingsController` 在激活时并行请求 `getMcpAgentSetup` 和 `getConnectionLibrary`，离开时忽略旧结果                                                                                                      | `agent_settings → load_agent → agent_loaded` 并发获取本端命令和公开连接快照，以页签代次和请求票据丢弃过期结果。快照留在设置页，避免覆盖其他窗口更新的工作区。载入中禁用策略、范围、搜索和复选框                                                                                        |
| 查看及选择执行权限   | `mcpExecutionPolicyOptions`、`mcpCapabilityRows` 和面板内的警告分支                                                                                                                                               | `agent_policy → agent_options → choose_agent` 逐项对应只读、基础安全操作和完全访问。六行分别为状态查询、普通命令、文件变更与传输、SSH 隧道、危险命令、跳过逐次确认。完全访问切为警告色，权限说明不影响实际鉴权                                                                         |
| 切换全部或指定连接   | `mcpConnectionScopeOptions`、`selectedMcpAgentProfileCount`                                                                                                                                                       | `agent_profiles → choose_agent` 在全部模式隐藏列表并提示以后新增的连接。指定模式按完整列表计算已选数，忽略已失效的 ID。无选择和搜索无结果分别提示                                                                                                                                      |
| 搜索、勾选、取消授权 | `filteredMcpAgentProfiles`、[agentProfileTarget](../../../apps/tauri/src/renderer/features/settings/settings-modal/constants.tsx)、`SelectionControl`                                                             | `matches_filter → masked → toggle_agent_profile` 搜索名称、主机、协议、端口。仅显示掩码主机与端口，串口显示设备路径。只用 `hasSavedPassword` 标记凭据状态。拒绝空 ID、未知 ID 及重复写入                                                                                               |
| 记住权限、保存失败   | `saveMcpAgentPreferences` 乐观更新三项偏好，失败回滚                                                                                                                                                              | `save_agent → persist_preference` 同步提交单字段补丁，以后端返回的整份偏好更新界面。写入失败保留原值。结果在当前页签末尾显示，切换 MCP 与 CLI 不清除                                                                                                                                   |
| 两种接入方式         | [SubtabBar](../../../apps/tauri/src/renderer/components/common/subtab-bar/subtab-bar.tsx) 控制 `agentSubTab`                                                                                                      | `agent_connection_tabs` 使用公共分段控件，切换时保留共用策略和过滤条件。宽度不超过 720 设计像素时，策略和范围选项纵向排列，能力表缩小最小列宽                                                                                                                                          |
| 复制 MCP 启动命令    | `mcpLaunchCommand`、`copyMcpAgentCommand`                                                                                                                                                                         | `agent_clients → agent_snippet` 直接在本端已引用的 `filetermCommand` 后加空格及 `mcp`，保留 Windows PowerShell 调用形式和带空格的路径                                                                                                                                                  |
| 复制注册命令和配置   | 客户端卡片里的 `configFile` 分支，原始 `setupText` 传给剪贴板                                                                                                                                                     | `agent_client_card → config_preview → agent_snippet` 仅将文件配置里的换行和相邻空白在预览中折叠为一个空格，代码行可选中、横向滚动。复制保留换行、缩进和路径原文。未检测到的客户端仍可复制                                                                                              |
| 在 FileTerm 中启动   | `launchMcpAgentInLocalTerminal` → [launchLocalAgent](../../../apps/tauri/src/renderer/hooks/use-app-workspace.ts) → [openLocalTerminal](../../../apps/tauri/src/renderer/hooks/workspace-tabs-session-actions.ts) | `client_launch` 在点击时重新核对客户端可用性和命令内容。[launch_agent](../../../apps/gpui/src/session/opening.rs) 由主窗口创建本地终端，应用快照后按[原始终端 ID](session-open.md) 写入 `launchCommand` 和回车。无宿主、未检测到、空命令或含控制字符时禁止启动。复制操作不会启动客户端 |
| 复制 CLI 三项内容    | 面板内 `FILETERM_CLI_SKILL_URL`、`cli --jsonl`、`cli --help`                                                                                                                                                      | `agent_cli → agent_snippet` 保留链接、常驻与单次模式的说明、命令顺序及各自的成功文案。[run_command](../../../apps/gpui/src/main.rs) 将 MCP 和 CLI 分流到共享运行时                                                                                                                     |

## 客户端和共享边界

[客户端发现及命令生成](../../../crates/fileterm-runtime/src/commands/platform_commands.rs) 中，Tauri 调用 `app_get_mcp_agent_setup`，GPUI 调用 `gpui_mcp_agent_setup`，两端复用 `mcp_agent_setup`。检测只检查程序可用性。配置应由用户自行合并，页面不会写入外部配置文件。

| 客户端           | 复制目标                                    | 本地终端启动                                      |
| ---------------- | ------------------------------------------- | ------------------------------------------------- |
| Claude Code      | `claude mcp add-json --scope user` 注册命令 | `claude`                                          |
| Codex CLI        | `~/.codex/config.toml`                      | `codex`                                           |
| DeepSeek Harness | `cordis.patch.yml`                          | `dsh web`，macOS 特定安装目录使用引用后的完整路径 |
| OpenCode         | `opencode.json`                             | `opencode`                                        |
| Antigravity CLI  | `~/.gemini/config/mcp_config.json`          | `agy`                                             |

[公共连接库](../../../crates/fileterm-runtime/src/commands/workspace_commands.rs) 在返回前剔除凭据。[偏好写入](../../../crates/fileterm-runtime/src/commands/ui_preferences_commands.rs) 按字段合并并执行[规范化](../../../crates/fileterm-runtime/src/commands/ui_preferences.rs)。[实际鉴权](../../../crates/fileterm-runtime/src/services/mcp/policy.rs) 在请求进入共享运行时时读取已保存的权限，不能依赖显示中的表格或勾选状态。

## 预览和回归

[并排预览](../region-previews/index.html) 的八个场景使用[同一份客户端样本](../../../apps/gpui/src/visual/agent_regions.json)。[GPUI 录图](../../../apps/gpui/src/settings/agent/previews.rs) 仅修改预览窗口的临时状态，不写偏好文件或系统剪贴板。

- `settings-agent`、`settings-agent-full` 展示默认策略及完全访问警告。
- `settings-agent-scope`、`settings-agent-profiles` 展示空列表、两条合成连接中选中一条及其凭据提示。
- `settings-agent-mcp`、`settings-agent-config` 覆盖五个客户端、启动可用性、注册和配置文本。
- `settings-agent-cli`、`settings-agent-copied` 对照三项复制内容和常驻命令复制成功消息。

[原生回归](../../../apps/gpui/src/settings/agent/tests.rs) 覆盖权限载入期间的操作拦截、过期响应、重进设置、取消扩大权限、授权 ID 去重、持久化、五类配置、原文复制、页签切换和模拟启动回调。`setup.rs` 另测配置预览的 CRLF、连续换行及引号内空白。测试剪贴板和模拟回调不代表真实客户端已经启动。

## 保留差异与待验

- GPUI 使用当前可执行文件和 `fileterm-gpui` 注册名，Tauri 使用 `fileterm`。两个桌面端分别管理配置。扩大到完全访问或全部连接时 GPUI 保留额外确认，Tauri 直接保存。
- GPUI 在探测失败时允许重新检测。Tauri 显示接口返回的异常。GPUI 原生剪贴板写入 API 没有错误返回，无法像 Tauri 那样报告系统拒绝写入。退出整个设置分类后，GPUI 会清空临时搜索和子页签，Tauri 在同一设置实例中可保留。
- 待实机验证各系统上的剪贴板权限、客户端安装路径和登录交互、真实终端启动故障、多个窗口同时修改连接库及窄屏键盘焦点。原生文字栅格化和滚动条占位可能与 WebView 不同。

## 第 107 批：跨窗口并发授权保存

[Tauri 控制器](../../../apps/tauri/src/renderer/features/settings/settings-modal/controller/agent.ts)此前修改一个字段时提交整份本地快照，迟到的成功或失败回执也能覆盖较新的偏好事件。现在只提交修改字段，并在较新事件到达后保留该事件的状态。GPUI 原本已按字段提交。

[共享偏好写入](../../../crates/fileterm-runtime/src/commands/ui_preferences_commands.rs)与[删除连接时清理授权](../../../crates/fileterm-runtime/src/commands/profile_commands.rs)现在复用独立文件锁，锁内完成读取、合并、原子替换和广播，避免并发丢失及读取半截文件。共享后端为 Tauri、GPUI 和 Web 提供相同持久化行为；各端默认数据目录仍独立。多个进程共用目录时文件锁保护写入，但事件仍只在各自进程内广播。

[运行时测试](../../../crates/fileterm-runtime/src/commands/tests/ui_preferences_race.rs)在隔离目录并发修改范围与策略，以及同时删除授权连接和修改策略，核对最终文件与最后的广播，并使用两个独立进程并发写入不同字段。修复前第一项可复现丢失；[浏览器回归](../../../apps/tauri/tests/browser/agent-preferences-concurrency.mjs)覆盖旧快照提交、迟到成功和失败回执。均使用合成偏好，不触碰真实连接或授权。本批时同一授权列表并发编辑仍可能覆盖，后续修复见第 108 批；三端原生多窗口及跨进程事件刷新仍待实机验证。

## 第 108 批：同一授权列表的并发勾选

Tauri 和 GPUI 的连接复选框现在通过共享偏好命令提交单个连接的勾选或取消，锁内基于最新列表合并，不再提交旧列表。已有整表输入继续兼容。新增授权前核对连接仍在本机库中且指定连接范围仍生效；无效 ID、混合整表和单项更新、达到上限或连接已删除时返回错误。删除连接与迟到授权交错时，删除清理与偏好修改使用同一锁，避免留下无效授权。

[运行时回归](../../../crates/fileterm-runtime/src/commands/tests/ui_preferences_race.rs)覆盖并发勾选、删除与授权竞争、失效 ID 和输入冲突；[Tauri 浏览器回归](../../../apps/tauri/tests/browser/agent-preferences-concurrency.mjs)点击真实复选框，模拟其他窗口先授权另一条连接；[GPUI 窗口测试](../../../apps/gpui/src/settings/agent/tests.rs)点击实际控件，检查并发授权保留及删除后的迟到勾选。均使用隔离目录和合成连接。[双端预览](../region-previews/index.html?client=compare&q=settings-agent-profiles)沿用相同界面并更新操作说明。跨进程实时广播、三端原生窗口与实际客户端授权尚未实测。
