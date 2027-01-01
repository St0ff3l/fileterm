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

## 第 42 批工具栏队列

基准为 `origin/main` 的 `321d4f8f`。从 [Tauri 工具栏](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar.tsx) 的禁用条件追到[工作区 queueAction](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.tsx)。同一类操作有请求在途时忽略重复点击，其他操作等待，失败释放队列。音量、静音、只读和按键组合不走该队列。

### 6.15 操作等待与重连

- [GPUI 分派](../../../apps/gpui/src/session/desktop/toolbar/queue.rs)与[会话选项](../../../apps/gpui/src/session/desktop/mod.rs)按标签串行。显示设置原先共用忙标记，现分开处理显示模式、分辨率、自定义尺寸、Retina、布局、缩放、画质、帧率和 Cmd 映射。预设和自定义尺寸仍共享一个分辨率操作。[保存和应用](../../../apps/gpui/src/session/desktop/toolbar/display.rs)保留执行权到实时调整返回或[重连](../../../apps/gpui/src/session/opening.rs)结束。
- [截图](../../../apps/gpui/src/session/desktop/screenshot.rs)轮到时再读取当前帧。[目录选择、读写切换和移除](../../../apps/gpui/src/session/desktop/shares.rs)在修改映射前等待，锁屏或切换时沿用选择任务取消机制。等待期间生成的其他请求执行前重新检查当前会话。已经交给系统的写入和共享目录通知不能回滚。
- GPUI 回归用例在持有队列时提交两次全屏、一次显示模式、两次帧率，确认三类等待，锁屏释放后不执行。另一个用例模拟重连失败后全屏只执行一次。未实测真实服务器重连期间切换布局、断线后迅速切回同标签、重新解锁或系统面板焦点。Tauri 每次执行前清除局部错误，GPUI 仍沿用工作区错误提示，消失时机待验。

### 6.16 剪贴板菜单与拖放

[文本按键输入](../../../apps/tauri/src/renderer/features/workspace/use-desktop-input.ts)按 UTF-8 每段至多 256 字节。[主动收发与拖放](../../../apps/tauri/src/renderer/features/workspace/use-desktop-clipboard.ts)和[文件行](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar-menus.tsx)对照 [GPUI 文本](../../../apps/gpui/src/session/desktop/toolbar/clipboard.rs)与[文件菜单](../../../apps/gpui/src/session/desktop/toolbar/clipboard_menu.rs)。手动发送上限 16 KiB，空文本跳过。发送和接收分开等待，拖放和选择本地文件共用发送状态，远程下载单独禁用。轮到时和选择器返回时复查连接、代次、只读方向和标准安全限制。

[三组并排预览](../region-previews/index.html?client=compare&q=desktop-rdp-clipboard-)展示发送文件、发送文本、下载含目录的文件列表。补齐打开态、文件图标、文件名悬停提示、等宽大小、行边框及已准备文件数提示。按 Tauri 保留 B、KB、MB，测试覆盖 1023 B、1.25 KB 进位、1 GiB 显示成 1024.0 MB。目录不显示下载按钮。原始夹具为合成数据，已准备数非零、真实文件交换和长列表滚动仍待验。焦点环、阴影、按钮圆角、字重和禁用透明度留在最终视觉清单。

### 6.17 重连后的首帧与后台帧

[Tauri 帧循环](../../../apps/tauri/src/renderer/features/workspace/use-desktop-frame-loop.ts)在切换时处理已预读的数据，代次变化时清除输入状态。[GPUI 同步](../../../apps/gpui/src/session/desktop/mod.rs)重新附加后请求完整帧，按代次过滤旧结果。[共享运行时](../../../crates/fileterm-runtime/src/sessions/desktop/mod.rs)先登记帧句柄，[原生读取](../../../crates/fileterm-runtime/src/commands/native_desktop.rs)在句柄关闭时结束。初查发现附加任务返回空时直接退出，同标签无句柄也可能进入复用分支。需构造延迟登记、断开重建、后台切回及锁屏时序，确认是否可达，尚未判为已修复。
