# GPUI 终端迁移到 Alacritty

GPUI 分支已接入上游内核，正在回归。详见[复用评估与测试记录](../../quality/gpui-terminal-alacritty.md)。关联 [GPUI 前端迁移](gpui-frontend.md) 和 [业务对齐计划](gpui-business-parity.md)。

## 范围与分工

本计划覆盖 GPUI 终端模拟、绘制和交互。沿用 FileTerm 的 SSH、Telnet、串口、本地 PTY、会话事件与传输服务。Tauri 和 Docker Web 继续使用 xterm.js，保持现有配置、数据格式和部署流程。工作区负责人维护标签、分屏与焦点路由，终端负责人维护每个窗格的输入、输出和尺寸同步。变更共享接口前先对齐双方调用点。

从 [当前终端入口](../../../apps/gpui/src/session/terminal.rs)、[绘制](../../../apps/gpui/src/ui/terminal/paint.rs) 和 [依赖清单](../../../apps/gpui/Cargo.toml) 开始。保留现有会话生命周期，输出字节送入模拟器，按可见网格绘制，按键、鼠标与协议应答写回所属会话。避免第二条读写链路或重复启动 PTY。

## 参考与许可

- 直接依赖上游 [alacritty_terminal](https://github.com/alacritty/alacritty/tree/master/alacritty_terminal)，优先选兼容的稳定版。评估 [Alacritty 输入处理](https://github.com/alacritty/alacritty/tree/master/alacritty/src/input) 中独立于 winit 的编码逻辑。沿用 GPUI 的窗口、文字和绘制接口。
- 优先评估 NyaTerm的核心、绘制层和运行时能否复用。检查其 GPUI 分支、内部 UI 和核心依赖。若需要替换全局 GPUI 或引入大量无关模块，保留现有绘制层并独立适配。
- 对照 Zed 的 [terminal](https://github.com/zed-industries/zed/tree/main/crates/terminal) 和 [terminal_view](https://github.com/zed-industries/zed/tree/main/crates/terminal_view) 研究行为与模块边界。保持 FileTerm 的 MIT 发行方式，不复制、翻译或链接上述 GPL 模块。
- 引入外部实现前记录上游版本或提交、文件路径、来源和许可。逐文件检查第三方代码，保留适用的许可证、署名、NOTICE 和修改说明。来源不清的部分独立实现。

## 实施顺序

### 1. 固定基线并验证依赖

- [x] 列出当前 vt100 调用、仓库内补丁、测试和业务依赖，重点检查回滚历史裁剪、选区坐标、宽字符和 Vim 行为。记录可复用模块和需独立实现的部分。
- [ ] 使用脱敏输出建立字节回放样本，覆盖 UTF-8 跨包、分段转义序列、宽字符、组合字符、备用屏幕、颜色、光标及尺寸变化。记录原 GPUI 的网格、输入字节和性能，以 Tauri 版对照交互。
- [x] 在现有 GPUI 依赖下验证最小闭环，完成输出解析、可见行绘制、按键回传和 resize。检查 Cargo 依赖树，避免混用不兼容的 GPUI 类型。按结果确定绘制代码的复用范围。

### 2. 更换模拟内核

- [ ] 接入 Alacritty 的解析、网格、滚动历史和模式状态。处理终端查询应答、标题、响铃和光标事件。沿用现有剪贴板、链接确认和敏感操作策略。
- [ ] 对齐行列换算、历史上限、滚动锚点和选区。验证切换备用屏幕、断线重连、关闭与分屏时不会串会话、重复写入或丢失输入。
- [x] 模拟器、缓冲区和搜索匹配位于 `apps/gpui/src/services/terminal/`，绘制和键鼠位于 `apps/gpui/src/ui/terminal/`。会话入口通过 Rust 类型与事件对接。系统适配归 `platform/`，生命周期与分发归 `runtime/`。终端不单独建 crate，根目录 `crates/` 只放多端共享 Rust 后端。

### 3. 绘制与交互

- [ ] 统一字格测量、基线、物理像素取整和鼠标命中。验证中文回退、Emoji、连线符、Nerd Font、粗斜体、下划线、反色、光标、搜索和选区。按可见行绘制，测量后再优化缓存。
- [ ] 验证中文输入法预编辑和提交、修饰键、应用光标模式、鼠标报告、滚轮、拖选自动滚动、矩形选择、双击与三击。覆盖复制、右键粘贴、多行确认、括号粘贴、正则搜索、URL 和 OSC 8。
- [ ] 回归命令补全、日志、目录跟随、sudo 状态、文件区联动、AI 上下文、广播输入、后台会话、主题和缩放锁定。保持业务事件来源不变。

### 4. 验收与切换

| 场景       | 验收依据                                                                                            |
| ---------- | --------------------------------------------------------------------------------------------------- |
| 字节回放   | 核对网格内容、属性、光标、历史与回传字节。对差异给出预期和回归测试                                  |
| 本地与远程 | 实测 PowerShell、Bash 或 Zsh，以及可用的 SSH、Telnet、串口。覆盖退出、重连和调整大小                |
| 全屏与交互 | Vim、tmux、htop 或 btop、Codex CLI 中切换界面后无残影，快捷键、滚动和鼠标定位正确                   |
| 字体与缩放 | Windows 100%、125%、150%、200% 对照截图，核对中英文混排、光标和选区。记录 macOS、Linux 已测与未测项 |
| 性能       | 同设备、同构建模式、同回放样本对比输入延迟、帧耗时、CPU、内存、积压及多会话长测，说明退化和处理结果 |

- [ ] 每阶段运行受影响的 Rust 测试。切换前按根目录 AGENTS.md 执行项目门禁，另跑 GPUI crate 的测试和 Clippy。桌面验证遵守[开发版识别要求](../../quality/desktop-ui-preview.md)。未具备设备或真实会话的项目标记未验证。
- [ ] 保留可回退的独立提交。完成回归后移除 GPUI 旧路径，检查全仓引用再决定是否删除 vendored vt100。同步锁文件、第三方声明和测试记录。若出现输入丢失、会话串写或关键兼容性回归，暂缓切换并保留旧实现。
