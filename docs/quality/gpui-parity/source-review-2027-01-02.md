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

设置页续查：`controller/effects.ts` 对更新、终端、缩放、传输与连接默认值忽略事件快照并有序重读；`preferences.ts` 在保存结束后重读，旧事件到达后的失败回执不回滚旧快照。本地 shell 未保存草稿在外部事件和保存失败时保留。终端字重、行高及交互面板同样在保存后重读；终端交互改为共享服务持锁合并单字段，Tauri / Web 与 GPUI 均只提交变动字段。[设置一致性计划](../../plans/active/settings-preference-consistency.md)记录测试及余项。这些修复不代表所有设置订阅者或九个模块均已审完。

本轮补查版本控制历史分页：Tauri `version-control-workspace.tsx` → `working-copy.tsx` 的 `showHistory` / `loadMoreHistory` 经过 `api.versionControl` 请求；GPUI `session/version/actions.rs` 的 `history` / `more` 和 `response.rs` 的 `apply_logs` 使用相同的 200 条分页、按提交标识去重，并在没有新增结果时停止分页。此项只覆盖工作副本历史分页，不代表 Git、SVN 的其余入口已全部审完。

本轮补查语言设置：Tauri `language-settings-panel.tsx` → `onSetLocale` → `use-workspace-ipc-sync.ts` / `use-synced-ui-preferences.ts` 保存和重读偏好；GPUI `settings/preferences.rs` → `set_preference` → 共享偏好命令 → `settings/events.rs` 更新各页面。两端当前源码均列出简体中文与 English，并使用语言自称。Tauri 先切换界面、异步保存并在失败后重读，GPUI 在同步保存成功后切换，慢写入或失败时的体验差异尚未核验。此项只覆盖语言设置调用链，不代表所有跨模块偏好均已核完。

监控诊断续查：Tauri `use-monitoring-diagnostics.ts` 记录状态变化、健康采样摘要和侧栏动作；GPUI `session/sidebar/diagnostics.rs` 经共享诊断日志命令记录同类信息，限制采样频率并过滤地址、命令和未知状态。GPUI 的节流状态按侧栏实例维护，与 Tauri 的 tab / generation 键控存在差异；这里只检查日志链路，不代表监控模块全部验收。

服务探测调用链从 Tauri 拓扑节点服务设置到 `probeTopologyServices`，对照 GPUI `topology/samples.rs`。修复 Tauri 在相同服务 ID 的地址或端口变化后沿用旧结果；[拓扑记录](topology.md#630-服务探测)列出自动化验证范围。

原生菜单关闭路径补查：Tauri `lib/menu.rs` → `lib/runtime.rs` → `request_close_focused_window`，主窗口发送关闭当前工作区项事件，子窗口经过关闭请求保护；GPUI `chrome/menubar/native.rs` 主窗口调用 `close_active_item`，子窗口关闭对应编辑器或表单。两端菜单缩放锁状态从偏好构建；GPUI 原生菜单已有目标窗口与锁定状态测试。系统菜单及三平台真实焦点行为未在本轮运行。

锁屏与独立窗口：Tauri 增加进程内锁定状态，锁定时隐藏已显示的子窗口，限制原生菜单、创建和迟到的显示请求；密码校验和重新锁定使用代次避免旧回执解锁。解锁后恢复原有可见或最小化状态，保留窗口草稿。锁屏与退出确认冲突时要求先解锁再处理编辑器。Rust 状态机测试和 Chromium 合成 hook 交错测试通过；原生三平台窗口、系统菜单和实际隐藏失败场景尚未实测，不能将 GPUI 测试当作 Tauri 的证据。

连接编辑器普通创建和更新、批量代理分配现均在连接配置锁内核验新选择的代理或隧道；并发删除不能在核验后抢先删除并留下新引用。原有未改变的旧引用保持兼容。普通导入使用同一创建 / 更新服务；云备份恢复另经 `dependencies::restore` 验证和重建依赖。跨进程与三平台真实交互仍需验证。

代理分配入口续查：Tauri `ssh-proxy-assignment-dialog.tsx` 通过 `ssh-proxy-assignments.ts` 排除 SSH 配置别名、跳板冲突和网卡冲突，提交变更时携带来源快照；GPUI `library/assignments.rs` 对应筛选、冲突和来源快照，并调用共享分配服务。代理手动排序从 Tauri `use-proxy-manager-drag.ts` 进入 `manager-sort-model.ts`，GPUI 经 `library/proxy_order.rs` 排列可见行；两端都保留筛选隐藏行的位置，各自已有模型测试。两端使用各自的状态存储，实际拖放交互未在本轮运行。

版本控制路径续查：Tauri `VersionControlWorkspace` 和 GPUI `session/version` 在定位及目录选择期间允许编辑路径。两端原先会以迟到结果覆盖新草稿；现在分别按输入代次或路径快照拒绝旧结果，并保留原有会话版本校验。合成浏览器与临时本地 Git 仓库验证见[路径生命周期计划](../../plans/active/version-control-path-lifecycle.md)。此项不代表 Git / SVN 的所有调用链均已审完。

GPUI 设置草稿续查：本地 Shell、回看行数和 SSH Agent socket 写入失败时保留用户输入；外部更新同一字段时保留草稿并阻止旧输入控件的迟到事件自动覆盖新值，用户可明确确认保存。外部主题变化保留主题名称草稿，更新通道或线路变化保留正在添加的线路草稿并使旧请求失效。上述覆盖范围不代表全部设置草稿均已核查。

终端补全续查：对照 Tauri 的 `completion-context.ts` 和 `completion-model.ts`，GPUI 支持引号、转义、命令分隔、常用包装器、路径参数，处理静态 `loadSpec`、继承选项、待填参数、互斥和依赖；运行时函数规格仍按两端既有打包规则跳过，不执行外部命令。合成规格与实际 Docker 规格用于回归，实际远端 shell、输入法及三平台交互尚未验证。

同步设置续查：Tauri / Web 同步设置页关闭或重开时，旧的 WebDAV 与 S3 读取结果不再写入新一轮状态；GPUI 和 Tauri / Web 保存携带后端返回的配置版本，WebDAV / S3 共享服务在锁内核验并保存，旧草稿冲突时保留界面输入。传输结束仅在目标与启动时一致时写回元数据，避免恢复旧配置。旧客户端无版本时仍可写入以保持兼容，不具备冲突保护；实际远端服务和多平台交互仍待验证。

本轮按当前工作区重新比对文件名和源码反查文档：Tauri `features` 中 339 个 TS / TSX 文件有 53 个未在所检索的反查文档中以文件名或路径出现，`hooks` 中 47 个有 15 个未出现；GPUI 408 个 Rust 文件有 45 个文件名未出现。该检索仅用于发现待查入口，同名文件可能误判为已提及，出现文件名也不等于调用链审完；不能将剩余数量当作完整覆盖率。
