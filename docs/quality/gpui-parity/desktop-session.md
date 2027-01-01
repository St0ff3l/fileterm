# 远程桌面会话

## 6.11 工具栏 → 只读与剪贴板 → 重连或断开

- [Tauri 工作区](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.tsx) → [同步](../../../apps/tauri/src/renderer/features/workspace/use-desktop-clipboard.ts)与[菜单](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar-menus.tsx)对应 [GPUI 同步](../../../apps/gpui/src/session/desktop/clipboard_sync.rs)和[剪贴板菜单](../../../apps/gpui/src/session/desktop/toolbar/clipboard_menu.rs)。原来只读直接取消同步。现允许已开启同步的只读会话接收远端文本，禁止读取并上传本地文本。恢复可写后只在首次轮询采样。保留锁屏、窗口激活、协议安全和会话代次检查。GPUI 对接收方向也限制 16 KiB，Tauri 前端仅显式限制发送方向。
- [原版工具栏](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar.tsx)对应 [GPUI 工具栏](../../../apps/gpui/src/session/desktop/toolbar.rs)及[请求处理](../../../apps/gpui/src/session/opening.rs)。原先可连续点击重连和断开。现连接中及请求未结束时两项共同禁用，发送前释放按键与指针，成功或失败都清除当前标签的忙碌状态。沿用快照更新，不激活后台标签。
- [模拟请求](../../../apps/gpui/src/session/opening/tests.rs)覆盖连接中、重复提交、失败释放。同步测试检查首次可写、重复轮询和只读切换。无真实主机数据，未录制这两项运行时状态。

## 6.01 尚未闭合

[显示设置](../../../apps/gpui/src/session/desktop/toolbar/display.rs)另有保存后按旧协议重连的入口。待继续跟踪显示模式与分辨率并发、显示设置重连与手动重连交错、断开后的第一帧、文件选择器取消及远端代次变化、键盘焦点返回。真实 RDP、VNC、混合 DPI 与三端系统剪贴板均待实测。

## 第 37 批显示切换和共享目录

- 6.01 从 Tauri 的 [桌面工作区](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.tsx) 追到帧循环和剪贴板。GPUI 的 [显示菜单](../../../apps/gpui/src/session/desktop/toolbar/display.rs) 将旧版分辨率、画质及缩放布局的重连纳入手动重连的忙状态。连接切换时拦截旧画布输入、文本发送、延迟尺寸回调和剪贴板同步。旧帧结束前核对标签和会话代次，新帧到达前保持等待状态。
- 6.12 从 [工具栏菜单](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar-menus.tsx) 添加目录、取消选择、切换只读到移除，追到 [运行时映射](../../../crates/fileterm-runtime/src/services/rdp_shared_folders.rs)。移除仅取消映射，不删本地文件。GPUI [共享面板](../../../apps/gpui/src/session/desktop/shares.rs) 去掉额外确认，区分远程输入只读和目录写权限，选择期间防重复，锁屏或切换标签后丢弃过期响应。
- [六组并排对照](../region-previews/index.html?client=compare&q=desktop-) 只录制工具栏及其弹层，涵盖空目录、有目录、忙、剪贴板、VNC 只读与重连。测试用临时目录检查取消、锁屏后迟到响应与移除后文件留存，另测文本菜单 Esc 返回焦点。实际远端重新挂载、原生文件拖放中断、跨屏 DPI 和键盘遍历待实机。

第 41 批补充[截图和剪贴板文件另存](native-save.md)，跨操作队列单独跟踪。
