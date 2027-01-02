# 串口线路控制的会话身份

## 已发现

Tauri/Web 的 [SerialToolbar](../../../apps/tauri/src/renderer/features/serial/serial-toolbar.tsx) 将线路确认保存在组件中，确认时按当前 `tabId` 操作；确认框打开后同一标签重连时，没有校验打开确认框时的会话版本。轮询与操作回包也没有校验会话版本。[共享命令](../../../crates/fileterm-runtime/src/commands/serial_commands.rs)按标签读取 worker，未接收预期版本。GPUI 的[确认回调](../../../apps/gpui/src/session/serial/lines.rs)检查界面代次，但发送命令时尚未把该代次绑定到共享 worker。

这些结论来自源码调用链；尚未使用真实串口或受控测试复现。受影响的可能是清空、复位、DTR/RTS、Break 和状态回写，不能仅靠关闭确认框修复命令与重连之间的竞争。

## 完成

1. 复用串口传输的会话版本和 worker 绑定方式，为两端线路控制提供原子身份检查，保留旧调用兼容。
2. Tauri/Web 保存确认时版本，失效时关闭或拒绝旧确认；隔离过期状态、错误和忙态回执。
3. GPUI 在线路命令中传递原会话版本，核对确认、轮询、操作和重连交错。
4. 使用受控 worker 和双端界面测试覆盖断开、重连、过期确认及迟到回执，更新进度与现有预览；真实串口另列待实机。

实现和测试范围见[串口线路重连对照](../../quality/gpui-parity/serial-line-session.md)。原生物理串口、跨平台焦点与重连仍待实机验证。
