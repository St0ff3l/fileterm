# 源码反查：新增入口辅助文件

此次以当前工作区为准，先从既有 [业务对照索引](../../plans/active/gpui-business-parity.md#按原版文件反查)的基线 `9d94149c` 反查 Tauri 之后新增的功能文件；此记录仅覆盖下列调用链，不代表九个模块已经完整验收。

| Tauri 入口与调用链                                                                                               | GPUI 或共享服务                                                          | 结果和既有证据                                                                                                                      |
| ---------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------- |
| `proxy-form-host.tsx`、`tunnel-form-host.tsx` → `route-form-unavailable.tsx` → 关闭或重读                        | `library/route` 和已取得源配置的编辑器，保存共用同一共享服务             | 加载错误、重试和目标缺失见 [代理和隧道表单](proxy-manager.md#代理与隧道表单的加载和生命周期)。                                      |
| `workspace-stage.tsx` → `serial-quick-activity.ts` → `serial-quick-send-panel.tsx` / `serial-transfer-panel.tsx` | `session/serial/quick.rs`、`session/serial/picker_tests.rs`              | 活跃、锁定、会话版本和选择器生命周期见 [串口快捷发送](serial-quick-lifecycle.md)及[串口传输](serial-transfer-lifecycle.md)。        |
| `serial-transfer-scope.ts` → 传输进度订阅                                                                        | `session/serial` 会话绑定及共享串口服务                                  | 支持旧事件无版本及新事件按版本匹配；见[串口传输](serial-transfer-lifecycle.md)。                                                    |
| 命令中心 / 终端底栏 → `command-history-writer.ts` → `app_compare_and_set_terminal_command_history`               | `commands/center/history.rs`、`session/dock/history.rs` 调用相同共享命令 | 写入串行、比较旧值和冲突处理见[命令历史并发](command-history-concurrency.md)。                                                      |
| 文件操作 → `file-manager-scope.ts` → 上传、下载及原生拖放                                                        | `session/files` 的 `FileScope`                                           | 目录、列表、会话代次和拖放见[文件拖放](file-drag-scope.md)、[选择器](file-picker-scope.md)与[原生拖放](native-file-drop-scope.md)。 |
| 传输底栏 → `use-transfer-actions.ts` → pause / resume / discard / clear → 共享传输命令                           | `library/transfers` 的交互和事件处理                                     | 忙态、失败和确认见[传输操作](transfer-actions.md)。                                                                                 |

本次另沿 SVN 仓库目录选择器和地址遮罩偏好事件追查，发现并修复两个问题，详见 [SVN 选择器](svn-picker-scope.md)和[地址遮罩](address-mask-preference.md)。

未核完：上述基线之外的所有现有文件及其条件分支仍需结合已有证据逐项反查；此文件不是全量覆盖声明。用户明确本轮不做视觉对照。

## 九组本轮实际追踪范围

| 组别                   | 本轮追踪的源码入口及结果                                                                                                                                                                                     |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 首页、管理器和后台     | `background-sessions-page.tsx` → `workspace-tabs-session-actions.ts` → GPUI `library/actions.rs`、`session/opening.rs`；导入计划的创建和释放见 `use-connection-import-plan.ts` 与共享 `import_commands.rs`。 |
| 连接、认证、代理和隧道 | 连接表单草稿、跳板入口与 `editor/draft.rs`、`editor/jump.rs`；代理和隧道表单读取失败、重试和保存入口见上表。                                                                                                 |
| 终端、命令与分屏       | 终端菜单粘贴和会话版本保护；串口活跃范围与命令历史条件写入见上表。                                                                                                                                           |
| 文件、传输和恢复       | 文件菜单的普通 / TAR / GZIP 上传下载 → `file-operations-transfers.ts`，对照 GPUI `session/files/menu.rs`、`actions.rs` 与共享归档队列；传输操作和文件范围见上表。                                            |
| Git / SVN              | `version-control-workspace.tsx`、`svn-workspace.tsx` 与 GPUI `session/version` 的来源和目录选择；本轮修复 SVN 选择器归属。                                                                                   |
| 远程桌面、监控与服务器 | RDP 音频读取与 GPUI 音频线程，监控事件代次合并和服务器批量选择条件；本轮修复音频首包设置与旧代次回执。                                                                                                       |
| 设置、AI 与 MCP        | 设置事件和 MCP 权限重读，AI 历史加载及删除 → 共享 AI 消息服务；本轮修复权限状态、迟到删除及外壳重订阅。                                                                                                      |
| 窗口、锁屏、托盘和菜单 | Tauri `lib/menu.rs` 与 GPUI `chrome/menubar/native.rs`、`tray.rs` 的菜单入口和分派；系统实际菜单、平台输入和窗口生命周期未在本轮运行。                                                                       |
| 跨模块偏好             | `use-app-shell-state.ts`、`use-synced-ui-preferences.ts` 与 GPUI `settings/events.rs`；本轮修复地址遮罩与设置入口旧快照。                                                                                    |

这些是本轮检查过的具体调用链，非每组的完整分支清单。特别是设置中其他独立偏好订阅者仍直接使用事件负载，尚需逐项核对保存和事件交错。其他模块未枚举入口也不能视为已完成。
