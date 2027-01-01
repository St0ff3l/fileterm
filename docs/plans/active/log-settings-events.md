# 日志设置偏好事件

- 已对照 Tauri/Web 和 GPUI 的日志设置、偏好保存及事件路径，修复 Tauri/Web 迟到回执和旧读取覆盖新状态。
- Chromium 已覆盖保存与读取乱序、失败恢复及 API 切换；类型、lint 和 renderer 检查通过。详细证据见 [日志设置对照](../../quality/gpui-parity/log-settings.md)。
- 待补 GPUI 原生测试、两端截图及真实多窗口事件；首次读取失败的独立重试入口待设计与核对。
