# 从首页打开连接、启动终端和切换会话

以 `321d4f8f` 的 [Tauri 工作区](../../../apps/tauri/src/renderer/hooks/use-workspace-tabs.ts) 为基准。GPUI 从[概览](../../../apps/gpui/src/overview.rs)、[服务器管理](../../../apps/gpui/src/manager/dashboard/actions.rs)、[后台会话](../../../apps/gpui/src/library/actions.rs)和[设置中的客户端](../../../apps/gpui/src/settings/agent/setup.rs)进入[会话操作](../../../apps/gpui/src/session/opening.rs)。两端独立维护窗口选择和标签顺序，复用 Rust 服务。

## 对照结果

| 操作路径                                           | 原版                                                                                                                                                                                                            | GPUI 改动与边界                                                                                                                                                                                                                                   |
| -------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 首页 → 最近使用或所有连接 → 打开，再连续打开       | [runProfileOpenOnce](../../../apps/tauri/src/renderer/hooks/profile-open-guard.ts) 按连接 ID 去重。[打开连接](../../../apps/tauri/src/renderer/hooks/workspace-tabs-session-actions.ts#L143) 记录发起操作的首页 | 移除全局布尔拦截。前台和后台共用同一组待处理 ID，成功或失败都释放。其他连接和本地终端可并行，锁定后拦截新请求。分屏和批量重连保留忙时检查                                                                                                         |
| 管理模式 → 仪表盘 → 连接或打开终端                 | [connectProfile](../../../apps/tauri/src/renderer/hooks/workspace-tabs-session-actions.ts#L207) 优先重连断开的可见标签，后台连接保留概览。桌面类型直接打开                                                      | 检查 RDP、VNC、SVN 分支，复用关闭或错误标签。后台连接回包只刷新数据。侧栏接回会话时保留首页，从[后台会话列表](background.md)接回时替换所在首页                                                                                                    |
| 新建标签 → 本地终端，或设置 → MCP → 在本地终端启动 | [openLocalTerminal](../../../apps/tauri/src/renderer/hooks/workspace-tabs-session-actions.ts#L244) 在打开成功后写入启动命令，区分终端打开失败与命令写入失败                                                     | [主窗口回调](../../../apps/gpui/src/services/mod.rs) 使用 [PTY 返回的 ID](../../../crates/fileterm-runtime/src/commands/terminal_commands.rs#L13)，设置子窗关闭不取消回包。先应用快照，再向仍存在的目标本地终端写入。锁定时跳过，写入失败保留终端 |
| 切换标签 → 激活失败，等待中再切换                  | [activateSessionTab](../../../apps/tauri/src/renderer/hooks/workspace-tabs-session-actions.ts#L279) 先更新所选项，失败仅恢复当前请求。选中本地页后废弃先前请求                                                  | 加入请求序号，恢复前核对目标和前一项是否仍有效。切换到其他标签时旧请求不能夺回焦点。已收到更新版本的打开结果时，迟到的旧快照不得再次激活旧标签                                                                                                    |
| 启动恢复 → 点击连接 → 快照更新                     | [主窗口初始化](../../../apps/tauri/src/renderer/hooks/use-workspace-tabs.ts) 等待首个快照及标签恢复后执行暂存的打开请求                                                                                         | GPUI [创建工作区](../../../apps/gpui/src/main.rs)时同步[读取标签状态](../../../apps/gpui/src/tabs/state.rs)，[快照](../../../apps/gpui/src/session.rs)只接受递增的工作区版本。首帧点击和跨进程唤起仍待实机验证                                    |

## 验证

[五项回归](../../../apps/gpui/src/session/opening/tests.rs)用受控回包覆盖不同连接同时发起、相同 ID 重入、失败释放和重试、锁定、逆序快照、终端 ID 与活动标签不同、激活失败和后续选择。替换首页的身份检查见[标签回归](../../../apps/gpui/src/tabs/state.rs)，关闭与隐藏见[分支记录](tab-close.md)。

测试未启动用户的 Agent，未连接真实服务器。真实认证与重试、前后台跨窗口并发、Windows 和 Linux 下窗口恢复、分屏子终端切换及原生焦点尚未完成端到端验证。
