# 命令模板的稀疏参数与发送目标

第 105 批从 [Tauri 命令面板](../../../apps/tauri/src/renderer/features/commands/command-center.tsx)追到[目标分发](../../../apps/tauri/src/renderer/hooks/use-app-data-operations.ts)、[桌面和 Web bridge](../../../apps/tauri/src/bridge/shared-api.ts)以及[共享模板执行](../../../crates/fileterm-runtime/src/commands/profile_commands.rs)，并对照 [GPUI 参数替换](../../../apps/gpui/src/commands/parameters.rs)和[发送校验](../../../apps/gpui/src/commands/center/delivery.rs)。

原 Tauri 按参数出现的编号排序后压缩成数组，而共享接口按编号减一索引，因此 `[p#3]` 等稀疏参数会发送错误内容。现在面板随旧位置参数一并传递按编号索引的稀疏值和预期模板；新服务端核对模板并按编号替换，保留重复占位符与参数中的字面文本。旧参数数组和旧调用接口继续有效。远程模板编辑中、实际替换后为空或目标不可用时不发送。

Tauri 当前、全部和指定会话分发时附带每个目标的会话修订。共享服务在写入前使用已有终端输入校验，拒绝断线重连后过期的目标；不同目标分别提交，部分失败仍通过现有错误反馈报告。当前分屏子窗格仍直接发送，不额外加入广播列表。旧调用方不传修订时保持原有行为。

[浏览器实际组件回归](../../../apps/tauri/tests/browser/command-template-delivery.mjs)覆盖稀疏编号、大编号、参数字面值、编辑与空命令；[分屏和目标回归](../../../apps/tauri/tests/renderer/connection-host-trust.test.mjs)覆盖修订透传及不可用目标。[共享服务回归](../../../crates/fileterm-runtime/src/commands/tests/command_template_sparse.rs)、[Web RPC](../../../apps/tauri/src-tauri/src/web/tests.rs)与[Web bridge](../../../apps/tauri/tests/renderer/web-bridge.test.mjs)分别验证实际写入、过期拒绝、稀疏参数及旧接口。[双端空命令预览](../region-previews/index.html?client=compare&q=session-command-param-blocked)使用合成 SSH 会话，未发送真实命令。

没有连接真实 SSH 设备或测试三平台原生输入。旧服务端忽略新增字段，仍维持旧版稀疏编号行为；没有会话修订的旧快照无法使用新的目标保护。极大编号超过 JavaScript 安全整数范围时的参数输入仍待单独对照。预览使用当前工作区同期控件修改，两端截图分别为 100% 与 125% 录制，不作为像素一致证明。

本机验证：GPUI 全量 844 项通过、44 项忽略，格式、Clippy 与构建通过；Tauri Renderer 547 项、共享 Rust 1234 项通过，另有 2 项共享 Rust 测试忽略，Tauri Rust、Web 功能测试、类型、lint、格式与 Clippy 通过。Chromium 实际交互、暂存版本复验、Metal 预览、八张图片解码和预览索引通过。CSS 合约及 GPUI 新增违规检查通过；工作区既有控件清单不一致，清单一致性检查未通过。
