# RDP / VNC 支持计划

状态：桌面端核心能力已实现，待跨平台与实机回归验收。

本文记录 FileTerm 在主工作区标签页内接入原生 RDP / VNC 客户端的能力边界、架构约束、当前实现进度与后续验收计划。

## 1. 功能范围

### 共用能力

- 连接列表支持 RDP / VNC 类型，保存地址、端口及协议专有设置；凭据沿用既有 backend 存储与公开快照脱敏策略。
- 在主工作区普通标签页内显示远端桌面，支持鼠标、滚轮、键盘、等比适应窗口、实际大小（1:1）、拉伸填满、全屏、只读、断开和手动重连。
- 提供显式发送组合键（`Ctrl+Alt+Del`、`Win`、`Win+R/E/D/L`、`Alt+Tab`、`Alt+F4`、`Ctrl+Shift+Esc`、`PrintScreen`）、剪贴板按键输入与快捷键捕获/释放开关（`Ctrl+Alt+Shift` 或双击右 `Alt/Option` 释放），并支持 `Cmd → Ctrl` 映射。
- 文本与文件剪贴板按连接提供自动同步开关、手动推送/接收，并在 RDP 下通过 `CLIPRDR` 支持文件列表粘贴与下载以及画布拖拽发送本地文件。
- 支持画布截图复制 PNG 到本机剪贴板或保存为 PNG 文件。
- TCP 直连为基础，复用现有代理与 SSH 转发路由；SSH 隧道资源由桌面会话生命周期独立持有。

### RDP

- 支持主机/端口、用户名、密码、可选域及 `DOMAIN\user` / UPN 格式；支持 NLA/CredSSP 与 TLS 模式、系统证书验证与 SHA-256 指纹交互确认。对仅支持传统 RDP 的旧服务器，提供手动选择的远端登录模式。
- 支持动态自适应、适应窗口、1:1、拉伸填充、分辨率预设与自定义尺寸、Retina 高清缩放、Windows 显示缩放与多显示器布局（单显示器 / 双屏并排 / 匹配本机显示器）；优先经 `DisplayControl` 通道会话内动态调整。
- 支持通过 `AUDIO_PLAYBACK_DVC` / `rdpsnd` 通道接收远端 PCM 音频并由前端调节音量与静音。
- 支持通过 `RDPDR` 虚拟通道挂载本机共享文件夹至 Windows `\\tsclient\<名称>`，共享配置仅存本机而不参与云同步。
- 重点面向 Windows 11 / Windows Server 原生 RDP 服务与 xrdp；RD Gateway、Kerberos/SSO 等企业场景暂未纳入当前交付范围。

### Windows 键盘、全屏鼠标与断开（Refs #447）

- Windows 客户端默认在可输入的 RDP 画布获得焦点时独占键盘，按扫描码转发 Windows 键和本机组合键。焦点离开画布或窗口、启用只读、关闭标签或连接结束时释放已按下的键。可通过工具栏关闭独占，或使用现有释放组合键。Windows 安全桌面的组合键通过工具栏显式发送。
- 切换全屏时释放远端鼠标按键。鼠标移动只延续在画布内开始的按压，避免切换后把本地按压带入远端会话。
- RDP 收到协议结束消息或在完整数据包边界收到 EOF 时关闭工作区标签。主动点击断开也关闭标签；连接失败和中途破损的数据包保留错误信息供重连。
- Windows 真机验收：验证 Win、Win+R、Alt+Tab 和 Alt+F4 只作用于远端；切换焦点后本机恢复响应；释放快捷键后远端修饰键不残留；进出全屏后移动鼠标不会拖选，主动点击与拖拽正常；服务端退出和主动断开均关闭 RDP 标签。

### 共享目录验收

- 文件选择器支持批量添加。Windows 使用完整共享名访问 `\\tsclient\<名称>`，xrdp 使用独立短名并从 `thinclient_drives` 或配置的 FUSE 挂载点访问。短名、目录列表和单目录只读设置仅保存在本机。
- “服务端已接受”表示收到设备公告成功回执，仍需确认服务器创建了挂载点。无回执时检查 Windows 的驱动器重定向组策略，或 xrdp 的 `rdpdr` 通道与 chansrv 的 FUSE 配置。
- 真机待验收：Windows 11 / Server 与 Linux xrdp 各验证两个长名同前缀的目录、Unicode 名称、读写、只读拒绝写入、在线移除和重连恢复。GNOME Remote Desktop 与 KRdp 按服务端版本单独验收；共享目录不可用时可通过同主机的 SFTP 连接传输文件。

### VNC

- 支持主机/显式端口、经典密码与无认证模式、共享会话、只读以及 `Raw`、`CopyRect`、`Tight`、`ZRLE` 编码与 `ExtendedDesktopSize` 尺寸协商。
- 明确安全与加密边界：经典 VNC 认证不提供完整会话加密，公网访问通过 SSH 转发或代理隧道保障传输安全。

### 非目标边界

本阶段不包含麦克风采集、打印机/USB/智能卡重定向及会话录像。既有 SFTP/FTP 保持独立传输链路。

## 2. 架构与数据边界

```text
RDP / VNC 服务
    ↕ TCP / 现有代理 / SSH direct-tcpip
Rust sessions/desktop/（rdp/ 与 vnc/ 分离；认证、协议、有界队列与背压）
    ↕ Tauri commands + bridge（控制、输入、二进制帧 / GPU 指令通道）
renderer remote-desktop workspace（WebGL2 + WebCodecs GPU 合成 / Canvas 回退、工具栏、焦点管理）
```

- **领域与状态**：`packages/core` 维护独立 RdpProfile / VncProfile 与 `DesktopInput` 契约，会话状态仅保留元数据，framebuffer、凭据与原始协议流不进入 `WorkspaceSnapshot`。
- **协议隔离与连接生命周期**：`apps/tauri/src-tauri/src/sessions/desktop/` 中 `rdp/` 与 `vnc/` 各自独立实现，共享会话注册表、输入限流和取消清理逻辑；测试、导入导出、备份同步与标签恢复均按桌面能力路由。
- **图像通道与流控**：
  - 渲染端支持 WebGL2 与 WebCodecs H.264 时，RDP 启用 EGFX GPU 指令透传，通过有界 `GpuQueue` 与动态 `QueueDepth::Suspend` / `AvailableBytes` 背压向前端按序交付 H.264 码流与 Surface 合成指令；浅队列下逐帧派发并标记后续待取标志，避免空取帧往返与突发合帧掉帧。
  - 当宿主 WebView 不满足 WebCodecs H.264 或 WebGL2 条件时，自动回退到 Rust 侧解码（macOS 支持 VideoToolbox H.264 硬解）+ 有界 RGBA 脏矩形/完整帧传输，最终由 WebGL2 或 Canvas 2D 绘制。
  - RDP 安全模式默认为自动。先请求 NLA，收到明确的协议不匹配或 TLS 要求后用新连接请求 TLS，并使用非 AVC 的软件 EGFX 合成。证书验证和固定指纹规则适用于两种模式。手动选择 NLA 或 TLS 时只请求选定模式。使用 xrdp 登录窗口时，可选“TLS（显示远端登录窗口）”，让服务端交互式登录；会话初始化保留用户名，省略密码与自动登录标志，并使用非 AVC 的软件 EGFX 合成。
  - 传统 RDP 只允许双向 128 位加密与专有 RDP 证书。它不能验证服务器身份，限可信网络。自动模式不会降级到传统 RDP，已固定 TLS 指纹的连接也不能选此模式。传统连接不传保存的凭据，不启用重定向或 EGFX，分辨率在重连时应用。会话统计按实际模式显示 RC4 或 TLS。
  - TLS 兼容会话在连接时协商分辨率和显示布局。手动选择分辨率、布局或远端缩放时保存设置后重连；按窗口分辨率重连时以 Retina 物理像素计算目标尺寸，避免在线 Display Control 调整导致 xrdp 会话卡住。
  - VNC 按 RFB FramebufferUpdate 提交，支持矩形计数及 LastRect 结束标记。解码时先在独立缓冲区按协议顺序应用矩形，更新结束后一次发布脏区域。收到尺寸变更但尚无新像素时保留上一帧。后续增量请求由更新结束事件驱动，空闲时等待服务端响应。
  - 标签页隐藏时保留 GPU 上下文与解码状态、暂停取帧读取；重新激活或触发恢复请求时请求服务端重绘并立刻重画当前表面。

## 3. 产品交互与协议边界

RDP / VNC 使用主工作区标签页画布。AI 侧栏保持内嵌，主机工具使用 [独立外扩区域](host-tools-wing.md)。桌面标签为独立会话；需要同主机的终端或文件管理时，从连接列表打开对应的 SSH/SFTP 会话。

### 会话流程约束

1. 连接测试仅完成受控协商与证书指纹检查，不保存未确认的新指纹；指纹变更时阻止连接并提示人工核对。
2. 打开桌面标签后依次经历连接中、证书确认（按需）、等待首帧与桌面就绪状态。
3. 工具栏提供等比适应、1:1 实际大小、拉伸填满、分辨率与缩放调节、帧率上限、只读、组合键、`Ctrl+Alt+Del`、显式文本输入、重连与断开；紧凑标签栏模式下隐藏左上角 `FileTerm` 品牌文案以释放横向空间。
4. 关闭桌面会话即回收底层 socket 与解码任务；应用重启只恢复标签元数据与连接身份。

### 协议交付边界

| 协议 | 引擎与协商                                        | 配置与安全                                                       | 输入与显示                                                                         |
| ---- | ------------------------------------------------- | ---------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| RDP  | 基于 IronRDP 原生通道与 EGFX / 传统位图回退路径   | 默认 NLA/TLS，支持 SHA-256 证书固定。传统 RDP 需手动选择         | 物理扫描码与 Unicode 文本分离；按协商支持单屏 DisplayControl resize 与远端界面缩放 |
| VNC  | 基于 `vnc-rs`（RFC 6143），支持多种编码与扩展协商 | 按服务端能力选择密码或无认证，禁止静默截断密码或隐式降级安全模式 | 按 RFB keysym、指针边界和像素格式映射；支持 `CopyRect` 与远端/本地缩放             |

### 验收口径

- **多平台 WebView**：在 macOS WKWebView、Windows WebView2 与 Linux WebKitGTK 下验证明暗主题、高 DPI 缩放、全屏、输入法/快捷键、剪贴板以及能力探测/RGBA 自动回退行为。
- **稳定性与隔离**：覆盖四会话并发、前后台切换、断线重连、旧 `generation` 帧/输入丢弃与跨窗口输入边界隔离。
- **真机互通**：覆盖 Windows 11 / Windows Server 原生 RDP、xrdp、TigerVNC/TightVNC、QEMU VNC 与 macOS 屏幕共享的实际支持能力矩阵，仅对外宣称已验收的场景。

## 4. 桌面端实现与当前进展

- **协议栈**：RDP 采用 `ironrdp-connector` 0.14、`ironrdp-session` 0.15 与 `ironrdp-egfx` 0.6。VNC 采用 `vnc-rs` 0.6.1。`Cargo.toml` 为开发构建开启热路径解码/协议包 `opt-level = 3`。
- **配置与表单**：新建/编辑表单集中呈现协议、端口、凭据、路由（直连/代理/SSH 转发）及独立草稿状态；支持同一主机追加 RDP/VNC 独立配置。
- **低开销显示与控制闭环**：
  - RDP EGFX 透传端（`EgfxPassthroughClient`、`EgfxOpBuffer`、`GpuQueue`）向服务端通告完整位图缓存与 `AVC_THIN_CLIENT` 能力集，透传 H.264 帧与 Surface 合成指令；前端通过每 Surface 独立 `WebCodecsH264Decoder` 与 WebGL2 离屏 FBO 流水线合成，并用 `texSubImage2D` 复用硬件帧上传纹理。
  - 前后端配合合并高频移动与滚轮事件，Rust 主事件循环通过 `biased;` 优先消费网络图形帧与背压排空信号，并周期性输出 `egfx stats` 遥测区分服务端发帧与本地渲染表现。
  - 会话统计浮层实时展示远端分辨率、本地缩放、刷新上限（10/15/25/30/60 FPS）、实时 FPS、本地画面数据量与取帧/绘制耗时。
- **自动化验证覆盖**：已有 Rust 与前端单元测试覆盖证书确认流程、capabilities 协商与 EGFX 透传入队、`QueueDepth::Suspend` 背压流控、GPU 包编解码、H.264 `avcC` 解析/流水线提交、VNC 协商、输入合批和契约检查。

## 5. 后续规划与验收项

- **跨平台真机回归**：补齐 Windows 11 / Server（含启用 RDS 硬件编码与 `DWMFRAMEINTERVAL=15` 场景）、xrdp、Linux WebKitGTK（WebCodecs 不可用回退链路）及三平台安装包验收记录。
- **后续演进规划（未立项细节按需另行设计）**：
  - 动态码率 / 画质档位协调与弱网自适应策略。
  - 会话级隐私屏能力（需评估对应服务端或被控组件支持）。
  - 独立低延迟 P2P / UDP 实时采集编码传输方案（按独立架构规划，不改变现有标准 RDP/VNC 免安装客户端路径）。
