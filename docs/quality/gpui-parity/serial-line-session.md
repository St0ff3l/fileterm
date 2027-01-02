# 串口线路控制的重连边界

## 调用链与修复

- Tauri/Web 从[线路工具栏](../../../apps/tauri/src/renderer/features/serial/serial-toolbar.tsx)发起 DTR、RTS、脉冲、Break、状态查询和清空/复位确认，经过[共享桥接](../../../apps/tauri/src/bridge/shared-api.ts)及各自 RPC 入口；GPUI 从[线路控制](../../../apps/gpui/src/session/serial/lines.rs)调用同一[共享命令](../../../crates/fileterm-runtime/src/commands/serial_commands.rs)。
- 原先共享命令按标签查找 worker，重连后相同标签可能指向新 worker；Tauri/Web 的确认、状态查询与操作回执也未绑定原会话。现在两端携带会话版本，共享命令在标签与版本读锁内验证并捕获该 worker，再释放锁发送。没有版本的旧调用继续沿用原有行为；两端交互等待版本可用后才启用。
- Tauri/Web 在连接状态或版本改变时丢弃旧确认、状态与操作结果；新操作的忙态不被旧回执解除。状态查询不覆盖更晚的线路操作，也不在同一会话重叠轮询。GPUI 保留原代次保护，在实际命令中传入版本，并按弹窗 ID 关闭该会话的过期确认。

## 验证与边界

- [共享运行时测试](../../../crates/fileterm-runtime/src/commands/tests/mod.rs)用受控队列验证旧版本拒绝、等待入队时替换 worker、断线拒绝与旧调用兼容。[GPUI 测试](../../../apps/gpui/src/session/serial/lines.rs)打开复位确认后替换会话，检查旧弹窗关闭、上方其他弹窗保留且新会话没有执行操作。
- [Tauri/Web 浏览器测试](../../../apps/tauri/tests/browser/serial-line-lifecycle.mjs)覆盖旧确认关闭、状态与错误迟到、旧请求未完成时新操作的忙态、断线和缺失版本；[Web 桥接测试](../../../apps/tauri/tests/renderer/web-bridge.test.mjs)检查版本参数及旧调用。使用修改前组件的同一夹具复现了重连后旧复位确认仍存在。测试使用合成会话和 Promise，没有连接串口。
- 最终 GPUI 全套 853 通过、46 忽略；renderer 554 通过，共享运行时 1243 通过、2 忽略，Tauri 自身测试续跑通过。类型、lint、源码 Prettier、GPUI 格式、两端 Clippy 和 GPUI 构建通过。构建曾因磁盘不足产生无效文件，清理后重新链接并检查为可执行 arm64 Mach-O。
- [双端既有确认预览](../region-previews/index.html?client=compare&q=workspace-serial-)补充重连操作说明；四种外观各四张图片在 Chromium 中解码通过，沿用原截图。未验证物理串口、断线瞬间设备行为、Windows/Linux 原生窗口及系统焦点。
