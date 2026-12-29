# Tauri 2 稳定版升级

- 保持 Wry，更新 Tauri 2 核心、构建依赖、前端 API 和锁文件。同步 Linux GTK、GDK 和 WebKit 绑定，避免混用不兼容的原生类型。
- 本机更新 Rust stable，CI 沿用 stable 通道。其他依赖仅随兼容性要求变更。
- 验证锁文件、类型、静态检查及测试。平台回归关注 Linux 托盘恢复、窗口和 WebKit 渲染，Windows 快捷键及 macOS 标题栏。

## 结果

- Tauri 2.13.1、tauri-build 2.8.1、前端 API 2.13.0。保留 CLI 2.13.1 和 updater 2.14.1。macOS 使用新的 `icon_templated`，其余平台沿用普通托盘图标。
- macOS 使用 Rust 1.101.0 通过类型、Lint、格式、Renderer、Rust 和 Clippy 检查。Linux 与 Windows 已核对锁定依赖树，跨平台原生构建和桌面交互仍待验证。
