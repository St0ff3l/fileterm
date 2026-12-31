# GPUI 终端内核评估与回归

## 复用决策

核查 [NyaTerm e8039e3](https://github.com/nyakang/nyaterm/tree/e8039e3f6795ac6dccdcf4cdf7c81446905f70be) 的根 Cargo.toml、Cargo.lock、LICENSE 和以下三个 crates 下的 Cargo.toml。项目使用 Apache-2.0，未复制或链接其实现。

| 模块                     | 直接复用的成本                                                                                     |
| ------------------------ | -------------------------------------------------------------------------------------------------- |
| nyaterm-terminal         | 引入 nyaterm-core 和 nyakang/alacritty 0.26.1-dev（3fbe2533）                                      |
| nyaterm-terminal-gpui    | 引入 nyaterm-ui、nyakang/gpui（29c2a6fd）与 nyakang/gpui-kit（fc510b2f），与本项目同名类型来源不同 |
| nyaterm-terminal-runtime | 引入传输和录制依赖，与现有会话服务重叠                                                             |

采用 [alacritty_terminal 0.26.0](https://github.com/alacritty/alacritty/tree/94e7c8874e526b1e67b349d9ba30ddf81669119e/alacritty_terminal) 的未修改 crates.io 包，关闭默认功能，遵守 [Apache-2.0](alacritty-terminal-LICENSE-APACHE.txt)。使用其 src/term/mod.rs、src/term/cell.rs、src/grid/mod.rs、src/event.rs 和重导出的 vte 解析器。包内无独立 NOTICE。FileTerm 代码保持 MIT。Cargo 树中 GPUI 仍为原有 0.3.0。Alacritty 前端的输入处理关联 winit，继续使用本项目的键鼠编码。Zed 的 terminal 和 terminal_view 仅作模块边界参考，未复制、翻译或链接。

## 模块与回退

- 原 vt100 0.18.1 路径涉及 session/terminal.rs、actions、mouse、paint、selection、search、vim。仓库补丁涉及宽字符换行、历史行裁剪和动态容量。保留 vendor/vt100 供回退。协议设置中的 vt100 名称仍有效。
- [模拟器](../../apps/gpui/src/services/terminal/mod.rs) 按窗格持有网格、模式和事件。选区与正则匹配沿用历史行坐标。显式空格与宽字符填充格分开处理。Vim 仍根据可见选区和模式提示判断。X10 仅监听私有模式，未创建第二套网格。
- [会话入口](../../apps/gpui/src/session/terminal.rs) 沿用原订阅、输入队列和尺寸同步。[应答](../../apps/gpui/src/session/terminal/replies.rs) 按来源窗格发送，SSH 和串口保留版本校验。禁止远程剪贴板读取和写入。标题与响铃只保存在窗格内，不改连接名称或触发系统通知。
- 迁移前基线为 4ee682dc。回退时先逆序撤销终端分层及后续适配提交，再撤销 bbf96062，保留回放测试。Tauri 和 Web 继续走 xterm.js。

## 2026-12-30 回归

在 apps/gpui 运行以下命令。原生截图仅使用独立开发测试进程和虚构工作区，不能替代真实远程验收。

```sh
cargo tree --locked -i gpui
cargo test --locked
cargo test --locked terminal -- --include-ignored --nocapture
cargo clippy --locked --all-targets --no-deps
cargo test --locked native_frames -- --ignored --nocapture
```

Windows 和 WSL Ubuntu 的常规测试分别通过 515 和 508 项，原生帧测试各通过一项。另测分包、光标位置查询、分屏回写、组合字符、选区、备用屏幕、粘贴和同步刷新。Windows 本地 cmd 与 PowerShell 通过启动、尺寸调整、写入、回显与退出检查。

Windows debug 单次回放 1,170,000 字节，旧版 325.85 ms，迁移后 139.41 ms。样本只测解析与历史写入。仍需同机多轮输入延迟、帧耗时、CPU、内存和多会话长测。真实 SSH、Telnet、串口、全屏程序、中文输入法、各档 DPI 和 macOS 未验收。

补充筛选测试在 Windows 通过 67 项，WSL Ubuntu 通过 66 项，均包含忽略项。Bash 首次测试因自动添加的 -l 排在长选项前而退出。测试通过 /usr/bin/env 启动禁用个人配置的交互式 Bash 后，尺寸调整、写入、回显与退出均通过。未改变应用的登录 Shell 参数策略。
