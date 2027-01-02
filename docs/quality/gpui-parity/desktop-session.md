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
- GPUI 回归用例在持有队列时提交两次全屏、一次显示模式、两次帧率，确认三类等待，锁屏释放后不执行。另一个用例模拟重连失败后全屏只执行一次。未实测真实服务器重连期间切换布局、断线后迅速切回同标签、重新解锁或系统面板焦点。连接错误提示的作用范围与清除时机见第 75 批。

### 6.16 剪贴板菜单与拖放

[文本按键输入](../../../apps/tauri/src/renderer/features/workspace/use-desktop-input.ts)按 UTF-8 每段至多 256 字节。[主动收发与拖放](../../../apps/tauri/src/renderer/features/workspace/use-desktop-clipboard.ts)和[文件行](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar-menus.tsx)对照 [GPUI 文本](../../../apps/gpui/src/session/desktop/toolbar/clipboard.rs)与[文件菜单](../../../apps/gpui/src/session/desktop/toolbar/clipboard_menu.rs)。手动发送上限 16 KiB，空文本跳过。发送和接收分开等待，拖放和选择本地文件共用发送状态，远程下载单独禁用。轮到时和选择器返回时复查连接、代次、只读方向和标准安全限制。

[三组并排预览](../region-previews/index.html?client=compare&q=desktop-rdp-clipboard-)展示发送文件、发送文本、下载含目录的文件列表。补齐打开态、文件图标、文件名悬停提示、等宽大小、行边框及已准备文件数提示。按 Tauri 保留 B、KB、MB，测试覆盖 1023 B、1.25 KB 进位、1 GiB 显示成 1024.0 MB。目录不显示下载按钮。原始夹具为合成数据，已准备数非零、真实文件交换和长列表滚动仍待验。焦点环、阴影、按钮圆角、字重和禁用透明度留在最终视觉清单。

### 6.17 重连后的首帧与后台帧

[Tauri 帧循环](../../../apps/tauri/src/renderer/features/workspace/use-desktop-frame-loop.ts)在切换时处理已预读的数据，代次变化时清除输入状态。[GPUI 同步](../../../apps/gpui/src/session/desktop/mod.rs)重新附加后请求完整帧，按代次过滤旧结果。[共享运行时](../../../crates/fileterm-runtime/src/sessions/desktop/mod.rs)先登记帧句柄，[原生读取](../../../crates/fileterm-runtime/src/commands/native_desktop.rs)在句柄关闭时结束。初查发现附加任务返回空时直接退出，同标签无句柄也可能进入复用分支。需构造延迟登记、断开重建、后台切回及锁屏时序，确认是否可达，尚未判为已修复。

第 43 批补证。[Tauri IPC](../../../apps/tauri/src-tauri/src/commands/tauri_ipc/desktop.rs)无句柄时返回空帧或未就绪，前端继续等待。GPUI 原先只附加一次，现在每 250 ms 重试缺失或关闭的句柄，切换、锁屏、断开时释放读取任务。模拟时钟覆盖 249 ms 未重试、下一毫秒恢复与取消。运行时正常先登记，未在真实主机复现登记延迟，后台切回仍需实机压测。

### 6.18 首次失败与重连

[Tauri 工作区](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.tsx)未连接时保留工具栏。[GPUI](../../../apps/gpui/src/session/desktop/mod.rs)原来只有连上后才初始化选项，首次失败时重连找不到选项。现将工具栏状态与帧任务分离。[提示和测试](../../../apps/gpui/src/session/desktop/status.rs)覆盖离线打开菜单、重连失败、恢复和锁屏。诊断优先使用错误中报告的端点，保留隐私过滤与证书提示，区分状态和警报。

### 6.19 离线显示菜单与保存

[Tauri 菜单](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar-menus.tsx)与工作区按配置提供操作。[GPUI 菜单](../../../apps/gpui/src/session/desktop/toolbar/resolution.rs)对齐无画面尺寸、默认自定义值、图标和输入高度。[保存](../../../apps/gpui/src/session/desktop/toolbar/display.rs)切换视图不再重置跟随窗口。无帧时允许保存布局，跳过实时应用。写入经过[共享配置服务](../../../crates/fileterm-runtime/src/services/profile_ops/profiles.rs)。

### 6.20 旧版 RDP 离线跟随窗口

Tauri 的 ResizeObserver 在等待与失败状态继续测量，[尺寸换算](../../../apps/tauri/src/renderer/features/workspace/desktop-display.ts)拒绝零尺寸。GPUI 原先只在有画面时测量。现在状态页也记录工具栏下方区域，沿用[原有换算](../../../apps/gpui/src/session/desktop/resize.rs)。断线时不主动发起重连。真实旧版服务端及混合 DPI 待验。

[六组并排预览](../region-previews/index.html?client=compare&q=desktop-rdp-status)包括连接中、等待画面、断开、拒绝、证书和离线显示菜单。Tauri 使用真实工具栏并在夹具中复现状态区，GPUI 渲染工作区。预览使用合成会话，不能证明真实认证、后台恢复和跨屏操作。

离线回归使用临时目录和 GPUI 原生运行时，分别保存双屏布局和实际尺寸，重新读取后验证字段与原来的 follow。默认 Web 测试运行时不提供原生桌面命令。另验状态页视口非零和尺寸换算，未模拟旧版服务器端重连结果。

### 6.21 匹配本机显示器

[Tauri 原生枚举](../../../apps/tauri/src-tauri/src/commands/tauri_ipc/desktop_media.rs)逐屏读取物理位置、尺寸与缩放。[GPUI](../../../apps/gpui/src/session/desktop/toolbar/display.rs)在 Windows 询问各屏 DPI，其他平台沿用窗口缩放。继续核对屏幕插拔、主屏变更、应用失败和裁切的坐标映射。

第 44 批沿 [Tauri 工具栏](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar.tsx) → [工作区](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.tsx) → [IPC](../../../apps/tauri/src-tauri/src/commands/tauri_ipc/desktop_media.rs) → [运行时布局](../../../crates/fileterm-runtime/src/sessions/desktop/rdp/monitors.rs) 核对。两端都在用户应用时读取屏幕，不自动响应插拔重排。无屏回退基础尺寸，单屏使用本屏尺寸，多屏以当前屏为原点，布局不合法时运行时再处理。

- macOS 的 gpui_platform_macos 0.3.0 把 bounds.origin 置零。对照 Tao 0.38.0，GPUI 现在从 NSScreen 读各屏缩放、CoreGraphics 读全局坐标与像素数，用当前窗口的显示器 ID 标主屏。测试覆盖负偏移、100% 和 200% 混用。Windows 的 GPUI 以 HMONITOR 为 ID，已有逐屏 DPI 换算。Linux 单列 6.23。
- [双屏选择](../../../apps/gpui/src/session/desktop/toolbar.rs)在断线与等待首帧时可用。同标签重连保留所选屏，切换非双屏时立即切回全部。验证离线点击第二屏、恢复及锁屏。输入边界按半宽向下取整，奇数宽的第二屏 GPUI 绘制多一列，Tauri 的输入范围包含该列但可视区取整，留在最终视觉验收。
- [原生显示请求](../../../crates/fileterm-runtime/src/commands/native_desktop.rs)原用 try_send，队列暂满时布局与缩放直接失败。现等待原代次通道接收，再等最多五秒确认。测试先占满单槽、腾出位置后确认并验证通道关闭。按键释放仍保留容量。Tauri 对返回 false 的布局不另提示，GPUI 保留重连提示与按实际代次记录的双屏状态，这一差异须继续核对应用失败后的状态与重试。
- [双屏等待首帧](../region-previews/index.html?client=compare&q=desktop-rdp-status-waiting)仅模拟选择，未使用真实外接屏或 RDP 服务端。

### 6.22 会话统计与安全提示

[Tauri 弹层与采样](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar-popover.tsx)及[样式](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.css)对应 [GPUI 统计](../../../apps/gpui/src/session/desktop/stats.rs)。修复两列间距、表头分隔线、帧率徽标、数值等宽字、TLS 锁标记、RC4 悬停说明。后者复用[连接配置提示](../../../apps/gpui/src/editor/options.rs)。未就绪时统计值为空，等待连接时外部信号和卡片内信号区分。每秒采样，GPUI 从第一帧开始计数，Tauri 从激活后建立基线，首秒样本可能不同。已有模拟时钟验空闲帧和吞吐量，焦点返回、真实采样与重连代次另查。预览见[断线](../region-previews/index.html?client=compare&q=desktop-rdp-status-stats)与[传统安全模式](../region-previews/index.html?client=compare&q=desktop-rdp-stats-standard)。

### 6.23 Linux 显示器枚举

Tao 通过 GDK 读取每屏位置与缩放。GPUI 的 [Wayland 输出](../../../vendor/gpui_platform_linux/src/linux/wayland/client.rs)按 output.scale 返回逻辑尺寸，[X11](../../../vendor/gpui_platform_linux/src/linux/x11/display.rs)按根屏枚举。第 45 批在[平台枚举](../../../vendor/gpui_platform_linux/src/gpui_platform_linux.rs)中同步取回每个输出的缩放，按枚举顺序与当前屏 ID 配对，每次重新读取。[X11 查询](../../../apps/gpui/src/session/desktop/toolbar/display/x11.rs)在后台用窗口 ID 读取 RandR 1.5 活跃监视器，按窗口交叠面积指定当前屏，同面积优先系统主屏。无数据、查询失败或低版本回退至 GPUI 屏幕。X11 仍沿用桌面统一缩放。独立测试工程引用真实 X11 源文件和共享结构字段，以 x11rb 0.13.2 交叉检查 x86_64-unknown-linux-gnu，宿主测试覆盖负坐标、跨屏、拔屏及空列表。未编译整套 Linux 应用或连接真实 Wayland/X11。

### 6.24 布局应用失败与统计重连

第 45 批修正 6.21、6.22 的遗留项。对应 [Tauri 布局回调](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.tsx)、[RDP 实际写入与确认](../../../crates/fileterm-runtime/src/sessions/desktop/rdp/mod.rs)、[GPUI 保存及回调](../../../apps/gpui/src/session/desktop/toolbar/display.rs)。旧版服务端、能力约束、编码失败或超时均可能返回 false。Tauri 不将该返回值转换成错误。现在按已保存配置显示双屏操作，不再另存相反的实时布局或弹出额外重连提示。选中项可再点，保存失败沿原错误路径，保存和应用间检查锁、标签与代次。缩放独立处理，重新提交时清除旧提示，只有当前代次失败时显示重连提示。尚未真实注入服务端拒绝和确认超时。

[首帧计数](../../../apps/tauri/src/renderer/features/workspace/use-desktop-frame-loop.ts)先更新计数再标记就绪。[统计面板](../../../apps/gpui/src/session/desktop/stats.rs)以首帧为基线，模拟首帧 4096 字节、后续 1024 字节、下一秒空闲。原回归期望把激活前帧也计入首秒，现同时验证帧数、字节量和读取耗时。实际两端本地帧数据格式不同，不据合成数据判断吞吐量相同。

[Tauri 弹层](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar-popover.tsx)在 Escape 后聚焦入口。GPUI 组件按钮阻止默认鼠标聚焦，导致弹层恢复此前的其他控件。统计测试复现后新增[工具栏共用触发处理](../../../apps/gpui/src/session/desktop/mod.rs)，将焦点交给入口再打开，沿用弹层的关闭逻辑，不强制抢回外部点击。覆盖统计、分辨率、音量、共享目录、剪贴板、截图和设置。直接测试前三者 Escape 及断线状态点击剪贴板和截图不会打开。

### 6.25 RDP 音量与静音

[原版音频菜单](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar-menus.tsx) → [音量状态](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.tsx)对应 [GPUI 滑块](../../../apps/gpui/src/session/desktop/toolbar/volume.rs)和[事件分派](../../../apps/gpui/src/session/desktop/toolbar.rs)。仅非传统安全模式 RDP 可见。对齐标题、等宽百分比、按钮、打开态和尺寸。静音保留之前的值，调至零不自动设静音，静音中向右一步恢复到 1%。验证连续静音、取消、再次静音、键盘调节及返回焦点。未打开音频设备。[三种并排预览](../region-previews/index.html?client=compare&q=desktop-rdp-audio)分别展示 63%、静音、零音量。

### 6.26 设置中的下拉菜单

[Tauri 工具栏](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar.tsx) → [设置](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-settings-menu.tsx) → [通用下拉](../../../apps/tauri/src/renderer/components/common/dropdown-select/dropdown-select.tsx)。[GPUI 工具栏](../../../apps/gpui/src/session/desktop/toolbar.rs) → [显示选项](../../../apps/gpui/src/session/desktop/toolbar/display.rs) → [通用下拉](../../../apps/gpui/src/ui/select.rs)。补回设置入口的 Retina 开关、三个图标和分隔线。标签与控件横排，菜单按文字宽度展开，避免 H.264 说明被截断。普通 RDP 有三项，传统安全模式隐藏画质，VNC 仅帧率。只读可离线切换，禁用 DPI，保留画质和帧率。等待缩放及已连接未就绪也禁用 DPI。断线可保存 DPI。重复选择当前画质不重连。

交互测试覆盖三种协议分支、离线保存 125%、只读拦截缩放、画质仍可选、两次 Escape 分层关闭并回焦。四套外观各五组[设置并排预览](../region-previews/index.html?client=compare&q=desktop-rdp-settings)含只读、传统安全、画质菜单和[独立 VNC 对照](../region-previews/index.html?client=compare&q=desktop-vnc-settings)。选中底色、边框、阴影与字重仍需最终视觉验收。

### 6.27 重连期间的设置队列

[Tauri 工作区](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.tsx)按操作去重后串行处理。[GPUI 连接](../../../apps/gpui/src/session/opening.rs)持有队列期间，[设置分派](../../../apps/gpui/src/session/desktop/toolbar/queue.rs)原来直接丢弃变更。现允许设置排队，执行时检查队列身份、目标配置、锁定及活动标签，保存返回时复查归属。模拟重连失败后帧率落盘为 15 FPS，排队时更换配置则取消。实际服务端重连成功、混合屏幕和长延迟尚待实机。

## 第 75 批 · 连接错误与队列

[Tauri 的 queueAction](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.tsx)在任务实际执行时清除错误，失败信息显示在当前桌面工具栏下方。GPUI [连接回调](../../../apps/gpui/src/session/opening.rs)按标签与操作队列归属记录错误，锁屏或队列替换后丢弃旧失败。[桌面面板](../../../apps/gpui/src/session/desktop/mod.rs)保留断线状态卡与独立 alert。重试、全屏、显示设置、剪贴板、共享目录和截图在开始执行时清除旧连接错误。

[连接测试](../../../apps/gpui/src/session/opening/tests.rs)断言失败留在会话内。[全屏队列](../../../apps/gpui/src/session/desktop/toolbar/queue.rs)和[帧率保存](../../../apps/gpui/src/session/desktop/toolbar/display.rs)覆盖重连失败后执行已排队操作。[四种外观](../region-previews/index.html?client=compare&q=desktop-rdp-status-retry)使用模拟拒绝信息。尚未实测真实 RDP/VNC 断线，也未覆盖全部非连接类错误的显示位置。

## 第 85 批 · 旧操作队列和目录选择器返回

- 6.15、6.27。[Tauri 工作区](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.tsx)的全屏操作由组件队列执行，使用当前 section。GPUI 按标签保存队列，标签移除后[快照同步](../../../apps/gpui/src/session.rs)会删掉设置。复用相同 ID 时，[旧全屏任务](../../../apps/gpui/src/session/desktop/toolbar/queue.rs)曾进入新 VNC 会话。回归测试让 RDP 全屏排队，重建同名标签后释放旧任务，断言新窗口不展开、忙状态和错误仍保留。文本剪贴板任务在检查画面代次前也先核对队列归属。
- 6.12。[GPUI 共享目录](../../../apps/gpui/src/session/desktop/shares.rs)在排队结束和原生选择器返回时检查操作队列。模拟选择器实验在修复前写入了临时目录映射，修复后映射为空，仍可重新选择。
- [Tauri 工具栏](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar.tsx) → 工作区 → [bridge](../../../apps/tauri/src/bridge/tauri-api.ts) → [原生命令](../../../apps/tauri/src-tauri/src/commands/tauri_ipc/desktop_media.rs)。添加目录传入标签与配置 ID，打开前及返回后匹配活动 RDP 标签、配置和安全模式，画面代次变化时丢弃选择。未连接时仍可为下次连接设置目录。桥接测试断言实际 invoke 参数，原生测试覆盖前台、切换、配置替换、VNC 和关闭。原生选择器与远端挂载待实机。
- 复用[选择目录中](../region-previews/index.html?client=compare&q=desktop-rdp-folders-busy)和[重连失败](../region-previews/index.html?client=compare&q=desktop-rdp-status-retry)的双端截图，卡片下方补充交互验证步骤。截图不证明异步回调结果。

## 剪贴板异步返回

第 97 批追踪 Tauri 的[剪贴板同步](../../../apps/tauri/src/renderer/features/workspace/use-desktop-clipboard.ts)、[输入队列](../../../apps/tauri/src/renderer/features/workspace/use-desktop-input.ts)与 GPUI 的[活动会话与画面代次检查](../../../apps/gpui/src/session/desktop/clipboard_sync.rs)。Tauri 的后台单次读取原先没有清理回调，旧响应可能在切页或断开后写入本机剪贴板；自动推送的本机读取也可能在焦点或画面代次变化后发送。现对异步读取复核生命周期和代次，并阻止较早请求覆盖已返回的新结果；慢请求不会因轮询重叠而一直被丢弃。手动推送和接收在结果返回时也复核目标与组件状态。

[Renderer 回归](../../../apps/tauri/tests/renderer/desktop-clipboard-lifecycle.test.mjs)以受控 Promise 模拟取消、画面重建、回包乱序、慢读取、手动操作和卸载。GPUI 复核其既有活动窗口、会话 ID、画面代次与只读测试。无界面变化，沿用现有剪贴板预览；真实 RDP 和系统剪贴板的跨窗口时序仍待实机验证。

本机工作区 renderer 542 项通过，新增生命周期定向 10 项通过，GPUI 剪贴板定向 2 项通过；类型、lint 和格式检查通过。上述测试使用模拟剪贴板与受控回包。

## 第 103 批：显示操作队列与会话切换

从 Tauri 的 [工具栏队列与显示回调](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.tsx)对照 GPUI 的 [连接队列](../../../apps/gpui/src/session/opening.rs)和[显示队列](../../../apps/gpui/src/session/desktop/toolbar/queue.rs)。Tauri 原先在组件卸载后仍执行等待中的重连；GPUI 在旧队列释放时可能清除同标签新会话的等待状态，并启动旧连接操作。

Tauri 现在跳过离开工作区、锁屏、卸载或配置变化前排队的操作；手动连接操作及分辨率、布局、缩放、画质保存后的运行时操作还检查会话修订。已经提交的设置保存仍会完成，但过期结果不会继续重连或操作新会话。GPUI 等待连接队列时检查队列归属、配置及会话修订，旧请求不得清除新队列状态；普通排队、失败释放和离线显示设置保持原有路径。

[Chromium 实际组件回归](../../../apps/tauri/tests/browser/desktop-connection-queue.mjs)覆盖卸载、隐藏或锁屏后返回、配置及修订变化、过期显示保存、正常排队和 StrictMode；[GPUI 回归](../../../apps/gpui/src/session/desktop/toolbar/queue.rs)覆盖同标签队列、配置和修订被替换。修复前两端定向用例分别复现旧重连执行与新状态被清除。已有[重连状态](../region-previews/index.html?client=compare&q=desktop-rdp-reconnecting)和[离线显示设置](../region-previews/index.html?client=compare&q=desktop-rdp-status-display)预览继续适用，截图不展示队列过程。

验证使用模拟会话与受控回执，没有连接真实 RDP/VNC。Docker Web 与 Tauri 共用 renderer，但运行时不支持远程桌面连接，本项不作为 Web 实机验证。已经提交给后端的重连或断开无法由前端撤回；Windows/Linux 原生窗口、真实服务器拒绝和快速重连仍待实机。

本机 GPUI 全量 843 项通过、44 项忽略，格式、Clippy 和构建通过。Tauri Renderer 547 项通过，共享 Rust 1232 项通过、2 项忽略，Tauri Rust、类型、lint、格式及 Clippy 通过；锁屏接入后重新运行类型、lint、格式和 Renderer。双端预览索引与 CSS 合约检查通过。控件新增违规为零，工作区既有清单与控件修改尚未同步，清单一致性检查未通过。
