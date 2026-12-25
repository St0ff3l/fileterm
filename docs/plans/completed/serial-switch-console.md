# 串口与交换机控制台

基于现有[网络设备 SSH 计划](../active/network-device-compatibility.md)和[串口审查](../../quality/serial-implementation-review.md)补齐交互与重连。验收以自动化为限。

- 对照 [pySerial miniterm](https://github.com/pyserial/pyserial/blob/master/serial/tools/miniterm.py) 的换行和编码处理、[端口信息](https://github.com/pyserial/pyserial/blob/master/serial/tools/list_ports_common.py) 的 USB 标识，验证跨包换行、Hex、延迟和端口重选。
- 对照 [Netmiko](https://github.com/ktbyers/netmiko/blob/develop/netmiko/base_connection.py) 的逐条等待与错误检查、[Huawei](https://github.com/ktbyers/netmiko/blob/develop/netmiko/huawei/huawei.py) 和 [Comware](https://github.com/ktbyers/netmiko/blob/develop/netmiko/hp/hp_comware.py) 的提示符，以及 [Ansible network_cli](https://github.com/ansible-collections/ansible.netcommon/blob/main/plugins/connection/network_cli.py) 的分段输出处理。仅观察本次输入后的终端输出，不自动回答、不注入厂商命令。
- 复用现有终端写入回执，验证首次连接、重连、串口流控和传输互斥。保留直接粘贴、定时逐行与普通服务器行为。

## 使用与验收

SSH 连接选择「网络设备」，或使用自动识别命中的连接。对没有明确设备标识的 SSH 服务，建议手动选择「网络设备」，避免走普通服务器探测。串口连接按设备说明设置波特率、数据位、停止位、校验与流控。串口接交换机时使用文本收发，交互式 CLI 建议关闭行模式和本地回显。

粘贴含换行的文本时，选择「逐行发送」。SSH 网络设备默认勾选等待提示符，串口可以手动勾选。普通服务器不显示此对话框。

| 情况                                                          | 预期行为                                                                                                                                                      |
| ------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 等待提示符                                                    | 首行前检查光标所在行。每次写入后只观察当前标签的新输出。识别 `SW1#`、`SW1(config-if)#`、`<SW1>`、`[SW1]` 等，等待至少 250 毫秒且输出稳定 100 毫秒再发下一行。 |
| 分页、密码、确认、常见 CLI 错误、显示丢包或 10 秒未等到提示符 | 停止后续行。回看设备输出后再操作，程序不代答、不重发。                                                                                                        |
| 未勾选等待                                                    | 每行等待本地写入回执，间隔至少 250 毫秒，不检查回应。最后一行没有换行时不追加 Enter。                                                                         |
| 直接发送                                                      | 使用原有终端粘贴行为，不等待提示符。                                                                                                                          |
| 切换会话、断线、键盘输入、串口传输开始                        | 停止后续行，已经开始写入的字节无法撤回。                                                                                                                      |
| 串口快捷发送与循环                                            | 每次作为独立数据发送。Hex 模式不勾选换行可发纯字节。若键盘行编辑尚未结束，需先提交或清空。循环等待上次写入完成，重连后不自动恢复。                            |
| 串口换行与编码                                                | 配置换行转换时跨包 CRLF 只转换一次。行延迟放在完整 CRLF 后。非法 Hex 和无法编码的文本报错，保留连接。                                                         |
| USB 端口变化                                                  | 已保存序列号时仅接受唯一匹配，macOS 保留原有 cu 或 tty 类型。仅有 VID/PID 时不跨路径重选。手填路径仍按原路径连接。                                            |

## 复核范围

- Rust 测试覆盖串口内存流、编码与节奏、端口选择、写入回执、重连版本、文件传输互斥，以及已有的 russh 模拟网络设备会话和能力隔离。
- Renderer 测试覆盖分包 ANSI、不同提示符、空行、无末尾换行、中断、错误和超时。模拟终端另核对首次提示符、跨标签隔离、方向键中断及解除输出订阅。
- 提示符匹配是启发式判断。设备回显相似文本可能造成误判，修改设备名、非标准提示符或长时间无输出也可能提前停止。返回提示符不保证配置已生效。写入回执只代表本地写入完成。
- 未用实体交换机或 USB 串口验证。相同路径被同型号无序列号设备复用时无法区分。实际流控、拔插、RS-485 换向及不同固件行为仍需硬件验收。
