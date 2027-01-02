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
