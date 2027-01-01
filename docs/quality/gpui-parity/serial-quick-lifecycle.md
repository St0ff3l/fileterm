# 串口快捷发送的循环生命周期

第 100 批沿 Tauri [快捷发送面板](../../../apps/tauri/src/renderer/features/serial/serial-quick-send-panel.tsx)、[缓存工作区](../../../apps/tauri/src/renderer/features/workspace/workspace-stage.tsx)与[锁屏状态](../../../apps/tauri/src/renderer/features/layout/app-main-workspace.tsx)对照 GPUI [串口快捷发送](../../../apps/gpui/src/session/serial/quick.rs)。原 Tauri 面板收起后仍继续循环，旧写入失败也可能停止后来启动的循环；缓存工作区切走或锁定时未主动终止。GPUI 在收起、离开可见会话或锁定时停止循环。

Tauri 和共用 renderer 的 Web 现在在收起、切走工作区、锁屏、断线或串口文件传输占用时停止循环；重新显示或解锁后需手动启动。同一会话的旧写入尚未返回时不重叠发送，旧循环的错误不会停止新循环。已经交给底层的写入不可撤回。

[Chromium 回归](../../../apps/tauri/tests/browser/serial-quick-lifecycle.mjs)使用受控写入回执，复现收起后仍发送，验证收起、重启、旧失败、后台和锁定状态；[工作区回归](../../../apps/tauri/tests/renderer/serial-quick-activity.test.mjs)验证只有可见且解锁的工作区允许循环。GPUI 既有测试验证回执、重试和隐藏停止。[双端循环预览](../region-previews/index.html?client=compare&q=serial-quick-loop)使用相同文本与模拟会话，四种外观分别由 Chromium 和 Metal 渲染。截图包含工作区同期控件修改；细微视觉差异留待统一验收。

没有连接真实串口设备。锁屏组件到工作区的参数已按源码核对，真实平台锁屏与串口驱动、Windows 和 Linux 原生键鼠仍待验证。

本机工作区 GPUI 全量 841 项通过、43 项忽略，新增 Metal 场景另行通过；renderer 546 项通过。类型、lint、项目规定的 Prettier 检查、GPUI 格式、Clippy 和构建通过。共享后端未改，沿用第 99 批的 Tauri Rust 和 Clippy 结果。
