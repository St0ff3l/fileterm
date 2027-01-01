# 串口文件传输的选择器与会话生命周期

第 101 批沿 [Tauri 传输面板](../../../apps/tauri/src/renderer/features/serial/serial-transfer-panel.tsx)、[桥接接口](../../../apps/tauri/src/bridge/shared-api.ts)、[桌面 IPC](../../../apps/tauri/src-tauri/src/commands/tauri_ipc/core.rs)和 [Web RPC](../../../apps/tauri/src-tauri/src/web/rpc/core.rs)对照 [GPUI 选择器](../../../apps/gpui/src/session/serial.rs)与[共享服务](../../../crates/fileterm-runtime/src/commands/serial_commands.rs)。旧 Tauri 选择文件后直接启动，选择器等待期间切换工作区、锁屏、断线、切协议或关闭面板仍可能使用旧选择。

两端现将可选会话修订传给共享服务，服务在确认串口状态和修订时绑定对应 worker，避免重连后将旧请求发给替换设备；不传修订的旧客户端仍可使用既有接口。Tauri/Web 选择器返回后复核可见性、连接、面板、协议和会话，同时防止同时打开多个选择请求；取消或过期选择不会启动传输。已经开始的传输不会因为切换工作区而自动取消。

取消请求同样可携带修订，避免旧会话取消新会话的传输。共享进度事件附带会话修订，GPUI、Tauri 面板和终端输入门控忽略不属于当前会话的事件；没有该字段的旧服务事件仍被兼容接收。Tauri 的异步结果在重连后不再更新新会话的状态。

[Chromium 回归](../../../apps/tauri/tests/browser/serial-transfer-picker.mjs)使用受控选择器和传输回执，覆盖模式切换、隐藏、锁屏、关闭、重连、断线、重复选择、进度和取消。共享服务模拟 worker 队列验证修订校验、重连竞争和旧接口；Web RPC 验证修订透传，GPUI 测试验证旧进度不会影响新会话。[双端入口预览](../region-previews/index.html?client=compare&q=serial-transfer-picker)使用合成会话，未展示操作系统文件选择器。

没有连接真实串口或运行实际文件传输。Windows/Linux 原生选择器和驱动、旧客户端不带修订时的跨重连竞态仍待验证。双端截图含工作区同期控件修改；细微视觉差异留到统一验收。

本机质量门禁：Tauri 类型检查、lint、Prettier、Renderer 与 Rust 测试、全特性 Clippy 和 Web 功能测试通过；GPUI 测试 841 项通过、44 项忽略，格式、全特性 Clippy 和构建通过。Chromium 生命周期回归、四主题预览解码及 macOS GPUI Metal 预览通过。
