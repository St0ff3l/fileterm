# RDP / VNC 支持调研与实施建议

状态：提案，尚未实现或完成技术验证。调研日期：2026-11-17。

本文评估在 FileTerm 标签页内连接已有 RDP/VNC 服务的方案，不要求远端安装 FileTerm agent。当前架构仍将 RDP/VNC 列为本阶段范围外；本文是下一阶段候选计划，不代表已修改产品范围或支持承诺。

## 1. 推荐结论

- 保持 Rust 负责连接、认证、协议和会话生命周期，renderer 负责画面展示与输入采集。
- RDP 优先验证 IronRDP 原生 Rust 库；以 FreeRDP 为兼容性对照。关键场景不通过则改用 FreeRDP，不同时维护两套生产 RDP 引擎。
- VNC 优先验证 vnc-rs，但它只是架构匹配的候选，不能宣称具备 noVNC / LibVNCClient 同等成熟度。
- noVNC 是成熟的备选及行为参考，直接集成需要另行形成允许前端 VNC 协议引擎的 ADR；纯 TCP 转发放在 Rust 并不能消除这个架构差异。
- 先验证协议、输入与图像通道，再做完整表单。工程交付建议先 VNC、再 RDP；RDP 的可行性验证应前置，避免最后才发现认证或图形能力缺口。

## 2. 可参考项目

以下能力来自上游文档；适配成本与推荐顺序是针对 FileTerm 的工程判断。上游主分支包含某能力不表示所选发布版本已经提供，实施时须固定发布版本或提交并复核依赖许可证。

| 项目                                                                                 | 上游能力与授权                                                            | FileTerm 的用途与限制                                                                                |
| ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| [FreeRDP](https://github.com/FreeRDP/FreeRDP)                                        | C 实现的 RDP 库与客户端，Apache-2.0                                       | 成熟 RDP 基线与生产候选；需处理 FFI、原生依赖、回调线程及各平台构建                                  |
| [IronRDP](https://github.com/Devolutions/IronRDP)                                    | 模块化 Rust RDP，MIT OR Apache-2.0；有原生客户端及 WASM 绑定              | 首选验证其原生 connector/session/graphics 路线；借鉴 viewer 的会话驱动与输入，不嵌入现成 viewer 窗口 |
| [noVNC](https://github.com/novnc/noVNC)                                              | 浏览器 VNC，核心 MPL-2.0；多种认证、编码、剪贴板、缩放与光标能力          | 成熟 VNC 实现与兼容性对照；需要 WebSocket/RFB 通道，直接接入会改变当前 renderer 边界                 |
| [vnc-rs](https://github.com/HsuJv/vnc-rs)                                            | 异步 Rust VNC 引擎，MIT OR Apache-2.0；有 Raw、CopyRect、Tight、ZRLE 示例 | Rust 后端候选；认证、服务器扩展和维护覆盖必须实测，README 明确部分编码未实现或未验证                 |
| [LibVNCServer / LibVNCClient](https://github.com/LibVNC/libvncserver)                | 跨平台 C VNC 库，项目声明 GPL；有多种认证与编码                           | 协议与测试参考；不是可以按 MIT/Apache 条件直接链接的依赖，不默认纳入分发                             |
| [Apache Guacamole](https://guacamole.apache.org/doc/gug/guacamole-architecture.html) | JS 展示层、Guacamole 协议、guacd 原生代理的分层体系                       | 借鉴显示/输入与协议引擎隔离；整套引入会增加本地 daemon 和原生依赖，且需单独核对后端依赖授权          |
| [Remmina](https://github.com/FreeRDP/Remmina)                                        | 多协议桌面客户端，GPLv2+                                                  | 参考会话设置、全屏、快捷键和 RDP 插件边界；不复制 GPL 代码进入当前 MIT 实现                          |

补充：RustDesk 主要解决自身远控协议、ID/中继和被控端部署，可参考交互，不作为本次连接标准 RDP/VNC 服务的基础。

### 重点阅读入口

- [IronRDP README](https://github.com/Devolutions/IronRDP/blob/master/README.md)：当前列出 TLS、NLA/CredSSP、NTLM/Kerberos、剪贴板、显示控制等能力。逐项确认 native client 集成情况，不把协议结构存在等同于完整客户端支持。
- [IronRDP 架构](https://github.com/Devolutions/IronRDP/blob/master/ARCHITECTURE.md)：Sans-I/O 核心、原生 client/viewer、图形与虚拟通道拆分。
- [FreeRDP GDI API](https://pub.freerdp.com/api/gdi_8c.html)：后端解码与 framebuffer 路线的参考，避免通过操作系统窗口嵌入客户端。
- [noVNC API](https://github.com/novnc/noVNC/blob/master/docs/API.md)：每个连接一个 RFB 对象、只读模式、缩放/远端 resize、剪贴板事件。
- [noVNC 授权清单](https://github.com/novnc/noVNC/blob/master/LICENSE.txt)：核心与附带资源许可证分别核对。
- [vnc-rs README](https://github.com/HsuJv/vnc-rs/blob/main/README.md)：编码、既有验证范围及解码资源限制。
- [Guacamole 协议后端配置](https://guacamole.apache.org/doc/gug/configuring-guacamole.html)：RDP/VNC 功能与依赖边界参考。
- [RustDesk 自身架构说明](https://rustdesk.com/blog/rustdesk-vs-vnc/)：区分其远控体系与标准 VNC 服务接入。

## 3. 第一版范围

### 共用能力

- 连接列表新增 RDP/VNC 类型；保存地址、端口、协议专有设置，凭据沿用既有 backend 存储与公开快照脱敏策略。
- 在普通标签页内显示远端桌面，支持鼠标、滚轮、键盘、适应窗口、原始比例、全屏、只读、断开和手动重连。
- 提供显式发送组合键操作与释放远程输入焦点的快捷键；失焦、切换标签、断线时释放已按下的键和鼠标按钮。
- 文本剪贴板按连接开关，明确本地到远端/远端到本地的方向；通过原生 bridge 接入，限制大小并避免回传循环。
- TCP 直连为基础，复用现有代理和 SSH 路由能力；SSH 隧道资源由桌面会话持有，不依赖一个必须保持打开的 SSH 终端标签。

### RDP

- 主机/端口、用户名、密码、可选域；NLA/TLS、证书验证与交互确认。
- 单显示器、初始分辨率；服务器支持时动态调整远端分辨率，不支持时仅本地缩放。
- 重点验证 Windows 自带 RDP 服务与 xrdp；支持 Windows 的具体版本、认证组合以实测矩阵为准。
- RD Gateway、Kerberos/SSO 等企业场景先评估，不进入首版承诺；上游支持不代表 FileTerm 已适配。

### VNC

- 主机/显式端口、密码、共享会话、只读；首版明确支持经典 VNC 密码认证的已验证服务端。
- Raw / CopyRect 作为基础，Tight / ZRLE 作为性能验收项；服务器扩展须协商，不能假定全部存在。
- macOS 兼容 VNC 密码模式与 Apple 原生认证分开标记；后者未通过验证前不宣称支持。
- 加密方式必须明确：经典 VNC 认证不提供完整会话加密，公网使用走 SSH/VPN；VeNCrypt/厂商认证另列能力矩阵。

首版不加入音频、麦克风、磁盘/打印机/USB/智能卡重定向、多显示器、录像或桌面文件传输。既有 SFTP/FTP 保持自己的传输链路。

## 4. 接入当前架构

```text
RDP / VNC 服务
    ↕ TCP / 现有代理 / SSH direct-tcpip
Rust sessions/rdp/ 或 sessions/vnc/（认证、协议、完整 framebuffer）
    ↕ desktop service（输入、订阅、取消、窗口与会话归属）
Tauri commands + bridge（控制） / 独立二进制帧通道（显示）
    ↕
renderer remote-desktop workspace（Canvas、工具栏、焦点）
```

### 领域与状态

- `packages/core`：扩展 `SessionType`、`ConnectionProfile` 为独立 RdpProfile / VncProfile；增加桌面布局和 desktop capability。
- 当前 `getConnectionCapabilities` 与 `createTabLayout` 的兜底会把未知协议归入终端，必须同步改造并测试所有现有协议。
- 定义 desktop 连接状态、显示尺寸、能力和输入请求；会话状态仅含元数据。禁止把 framebuffer、密码、原始协议流放入 WorkspaceSnapshot。
- Rust `sessions/rdp/` 与 `sessions/vnc/` 分离；仅共享图形桌面的生命周期与显示契约，不模拟 terminal/file controller。
- backend 的 profile 校验、默认端口、secret 隔离、导入导出、备份同步、最近连接、标签恢复均需覆盖新类型。未知类型不得按 SSH 静默导入。
- renderer 接入连接管理器与 workspace stage；新桌面标签不显示 SFTP、CWD、sudo 或 SSH 系统指标。
- CLI/MCP 的现有会话入口要显式校验能力；本阶段不增加远控自动化或让终端命令入口误接桌面会话。

### 控制与图像通道

- 连接、断开、输入、剪贴板、resize 和证书确认继续经类型化 Tauri bridge；命令校验窗口、tab、session generation 与有效订阅。
- 先测 Tauri binary Channel 的真实复制成本及三平台表现；不使用 base64、JSON 像素数组或 workspace 广播传每帧图像。
- backend 保留最新完整 framebuffer，按脏矩形更新 renderer；帧序号、尺寸版本与 ACK 管理有限在途数据和总内存预算。
- 拥塞时在 backend 合并脏区域或重新发送完整基准帧。不能直接丢弃增量包，否则 CopyRect 和后续更新会使用错误基底。
- 隐藏标签暂停/降低展示投递；协议仍正确消费，恢复订阅时发完整基准帧。重连后拒绝旧 generation 的帧与输入。
- 只有实测 Channel 不达标再选受控 loopback 二进制 WebSocket；这只是图像传输，远端协议仍在 Rust。若采用，需限定 loopback、Origin、一次性会话授权、目标绑定及关闭回收，不提供任意 TCP 转发入口。
- 独立窗口和分屏先保证明确的输入所有者；不让跨窗口 snapshot 广播复制 framebuffer。

1080p RGBA 全帧按 30 fps 发送约 249 MB/s，4K 约 995 MB/s，均未计复制开销；因此脏矩形、有界队列和重同步是前置设计。Canvas 为初始显示实现，WebGL 或原生显示仅在测量后决定。

## 5. 实施阶段与退出条件

| 阶段              | 交付                                                                               | 通过条件                                                             |
| ----------------- | ---------------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| P0 技术验证       | 最小桌面画布、二进制通道；IronRDP / vnc-rs 各连一台真实服务端；RDP 与 FreeRDP 对照 | 三平台构建和显示输入闭环；认证、证书、资源预算可控；记录引擎选型结果 |
| P1 领域与生命周期 | profiles、secrets、capabilities、desktop layout、取消/关闭/恢复                    | 旧连接与备份不回归；标签关闭不残留 socket/task；MCP/CLI 不误路由     |
| P2 VNC MVP        | 已验证认证、基础/压缩编码、焦点、剪贴板、缩放、SSH 路由                            | TigerVNC/TightVNC 与目标 QEMU 服务端通过；不支持的认证明确失败       |
| P3 RDP MVP        | NLA/TLS、证书交互、域用户、输入、剪贴板、单屏 resize                               | Windows RDP 与 xrdp 通过；本地/域用户和失败路径可解释                |
| P4 发行验收       | 三平台打包、混合 DPI、长连接、多标签/窗口、弱网与清理                              | 干净机器安装可用，无额外运行环境；完整质量门禁与真实桌面回归通过     |

P0 时间盒建议 3–5 个工作日，仅用于形成可行性结论，不承诺完整功能。后续排期以 P0 的兼容性、图像通道和打包结果重新估算。

### P0 必测与决策

1. IronRDP：本地账号和域账号 NLA、正确/错误密码、首次证书及证书变更、1080p/4K、按键组合、中文文本输入、远端 resize。无法在合理成本内补齐的关键缺口，切换 FreeRDP 原生库路线。
2. vnc-rs：目标服务器的认证协商、Raw/CopyRect/Tight/ZRLE、像素格式、光标、文本剪贴板、桌面尺寸变更及异常消息限制。记录 Apple ARD / VeNCrypt 是否可用，不依赖 README 推断。
3. 图像通道：1080p 与 4K，静态桌面/滚动/窗口拖动；统计输入到显示延迟、CPU、内存、复制量、队列深度。建议以 1080p 滚动接近 30 fps、4K 静态管理可用作为初始目标，硬件与负载同时记录。
4. 多会话：四标签运行、后台/前台切换、断线重连、重复开关 50 次；验证总内存有界、增量正确、旧帧不串会话、焦点不遗留修饰键。
5. vnc-rs 若无法满足首批目标服务端，暂停承诺 VNC 覆盖并提交 noVNC 边界 ADR 或重新选择引擎；不默认转为自研完整 VNC 栈或链接 GPL 依赖。

## 6. 验证与文档落地

- 自动测试聚焦：profile 兼容/secret 脱敏、能力路由、输入释放、帧顺序与重同步、尺寸/压缩数据限制、重连 generation、取消与端口释放。
- 真实协议：Windows RDP、xrdp、TigerVNC/TightVNC、QEMU VNC；macOS 屏幕共享按认证模式单列，不以单个服务端成功代表整个协议兼容。
- 三平台真实 Tauri WebView 验证：输入法、AltGr、Command/Option/Windows 键、DPI、全屏、系统快捷键和原生剪贴板；浏览器预览不代替桌面验收。
- 代码实施时执行 AGENTS.md 的类型、lint、格式、renderer、Rust/contract、clippy 门禁，并验证当前全部发行架构的打包依赖。
- 原生库选型须确认许可证与可选 codec 依赖；不得只根据顶层仓库 LICENSE 推断整个安装包。
- 确定实施范围后再更新 architecture/roadmap；如引入 noVNC 前端协议例外则增加 ADR。此次仅新增调研计划，不改现有产品事实。

## 7. 同类产品补充核查（2026-11-17）

| 产品                               | 核查结果                                                                                                                                                                                                             | 参考价值                                                                                                                          |
| ---------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| Netcatty                           | 11 月 17 日核查时未发现内嵌实现。11 月 26 日发布 v1.1.92，加入内嵌 RDP/VNC。                                                                                                                                         | 见下方 v1.1.94 发布标签源码核查。                                                                                                 |
| DBX：RDP Remote Desktop 插件       | 商店已发布 0.2.8；[源码](https://github.com/caizong10/dbx-plugin-rdp/tree/v0.2.8)为 Rust/IronRDP sidecar + Canvas 2D，二进制图像/输入通道，Apache-2.0                                                                | 优先参考脏矩形、输入扫描码、证书确认、动态分辨率与剪贴板；不是独立重写 RDP 协议                                                   |
| DBX：RemoteX 插件                  | [商店元数据](https://github.com/t8y2/dbx-store/blob/main/plugins/io.dbx.remotex.json)已列出 0.1.0；[发布标签源码](https://github.com/apolloqi123/dbx-plugin-remotex/tree/remotex-v0.1.0)有实际 RDP/VNC 会话模块，MIT | RDP 使用 IronRDP，VNC 使用 vnc-rs 0.6；后端 RGBA 补丁、输入、剪贴板、resize、重连与当前提案接近；版本很新，不能据此推断生产成熟度 |
| DBX：Windows 原生远程桌面插件      | [商店元数据](https://github.com/t8y2/dbx-store/blob/main/plugins/local.rdp.manager.json)为 mstsc 管理入口                                                                                                            | 与内嵌 IronRDP 实现分开判断，不能把启动系统客户端等同于内嵌协议支持                                                               |
| WindTerm 官方 kingToolbox/WindTerm | [当前 README](https://github.com/kingToolbox/WindTerm/blob/master/README.md)未列出内嵌 RDP/VNC；[Issue #1671](https://github.com/kingToolbox/WindTerm/issues/1671)分享的是 Shell 启动 mstsc/FreeRDP 的外部客户端方案 | 可参考连接入口，不作为内嵌 RDP/VNC 引擎参考；其他同名仓库不能代表官方实现                                                         |

RemoteX 的 [Cargo.toml](https://github.com/apolloqi123/dbx-plugin-remotex/blob/remotex-v0.1.0/backend/Cargo.toml)还包含 IronRDP/SSPI/TLS 等多个本地补丁依赖。应先核对补丁动机、上游状态和必要性，不直接照搬整条 vendor 链。本次已读取相关依赖、VNC facade 和 RDP worker，未构建或实机验证这些插件。

### Netcatty 更新（2026-11-28）

官方发布说明将内嵌 RDP/VNC 列为 11 月 26 日 v1.1.92 的新功能。以下实现以 v1.1.94 发布标签的源码为准。[发布说明](https://netcatty.app/en/release-notes/)、[实现 PR #4463](https://github.com/binaricat/Netcatty/pull/4463)。

- **VNC**：Electron 主进程通过 Node.js `rfb2` 连接并解析 RFB，协商 Tight、ZRLE、CopyRect、Raw 等编码。局部像素、CopyRect 和 Tight JPEG 经自定义二进制 WebSocket 消息发给 React Canvas，键鼠从同一连接回传。WebSocket 仅监听本机随机端口，升级时验证 Origin 和一次性令牌。[主进程桥接](https://github.com/binaricat/Netcatty/blob/v1.1.94/electron/bridges/remoteDesktopBridge.cjs)、[VNC 画布](https://github.com/binaricat/Netcatty/blob/v1.1.94/components/remoteDesktop/VncCanvasView.tsx)。
- **RDP**：渲染层运行打包的 IronRDP WebAssembly，接收用户名和密码，处理 CredSSP/NLA 和后续 RDP 会话并直接绘制 Canvas。Electron 主进程经本机 WebSocket 提供 RDCleanPath 代理，负责远端拨号、X.224 协商、TLS 与证书信任确认；代理将协商结果和证书链交给 WASM 后桥接数据。两种协议的拨号均经过桥接层，可使用 SSH 路由。[RDP 画布](https://github.com/binaricat/Netcatty/blob/v1.1.94/components/remoteDesktop/RdpCanvasView.tsx)、[RDCleanPath 代理](https://github.com/binaricat/Netcatty/blob/v1.1.94/electron/bridges/rdpCleanPathProxy.cjs)。
- **自有实现范围**：Netcatty 编写了主进程代理、VNC 二进制消息、Canvas 交互与工作区集成。其 WASM 包固定 IronRDP 上游提交，并维护绘制合批及让出事件循环、JumpServer/RDS 路由参数、RDPDR 共享盘与显示器布局、旧式 RDP 安全模式等补丁。[WASM 包说明](https://github.com/binaricat/Netcatty/blob/v1.1.94/packages/netcatty-ironrdp-wasm/README.md)。

FileTerm 可以借鉴 VNC 的局部更新顺序、JPEG 解码和队列流控设计。Netcatty 的 RDP 实现证明可在 WebView 层运行 IronRDP，但它把认证和协议会话放在渲染层，与 FileTerm 当前架构边界不同。保持现有边界时，优先用 DBX 插件对照原生 IronRDP 与二进制帧的分层，用 Netcatty 对照端到端交互与兼容项。

## 8. 产品交互与协议验收细化（2026-11-30）

RDP/VNC 使用主工作区标签页里的画布。现有 AI 侧栏保持内嵌，主机工具用 [独立外扩区域](host-tools-wing.md)。三者有各自的入口与状态。桌面标签是独立连接，若需要该主机的 SSH 主机工具或文件管理，从连接列表打开对应 SSH/SFTP 会话。

### 开始、使用与结束会话

1. 新建连接时选择 RDP 或 VNC，填写地址与端口，保存凭据为可选项。连接测试只进行受控协商和身份检查，明确提示它何时需要实际认证。认证测试由用户显式触发，避免失败后反复尝试。
2. 打开桌面标签后依次显示连接中、凭据或证书交互、等待首帧和桌面。信任弹窗展示当前远端名称和指纹。已保存指纹发生变化时拒绝连接，用户先核对远端身份，再通过管理入口更新。
3. 主工具栏包含缩放、全屏、只读、特殊按键、重连和断开。辅助菜单展示协议、远端分辨率和连接信息。第一次点击进入桌面焦点，释放键盘焦点有明确的可见入口。按键提示只显示各平台真实可用的组合。
4. 工具栏并排显示本地缩放和远端分辨率。等比适应按比例缩小并居中，实际大小（1:1）超出视图时可滚动，拉伸填满可改变画面比例。远端分辨率可保留当前尺寸、跟随窗口或请求常用分辨率。窗口调整停止后再发送跟随请求，工具栏显示服务器实际返回的尺寸。
5. 首版的文本剪贴板默认关闭，开启后仍通过显式发送或取回动作交互，并显示方向。文件剪贴板、音频、多屏、远端磁盘、录屏和 AI 看屏/操作单独规划。桌面会话关闭即回收资源，应用重启仅恢复标签和连接身份，由用户重连。

### RDP 交付边界

| 项目        | 实施与验收                                                                                                                                                                                                         |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 引擎        | 优先原生 IronRDP，参考 DBX 原生集成及 Netcatty 的交互和实际兼容场景。锁定依赖后复核 NLA、图形、剪贴板的真实可用 API。若 Windows/xrdp 基线或目标打包存在阻断，验证 FreeRDP 作为单一替代引擎。                       |
| 配置        | 默认端口 3389，主机、用户名、可选域、初始分辨率、缩放、剪贴板与路由选项。`DOMAIN\user` 与 UPN 保持各自语义，避免域字段被重复拼接。`.rdp` 导入作为后续阶段，先定义允许导入的字段。                                  |
| 连接        | 直连或现有代理/SSH 路由，按原目标身份验证 TLS。先交付 NLA 常见账号场景，TLS-only 单独按服务器策略验证。失败区分证书、账号、服务端安全策略和网络。RD Gateway、JumpServer 专有 broker、旧 Standard RDP 和 SSO 延后。 |
| 输入 / 显示 | 物理扫描码与 Unicode 文本分开，验收中英文、AltGr、扩展键和组合键。通过工具栏发送 Ctrl+Alt+Del 等系统组合。默认用单屏固定分辨率加本地缩放，DisplayControl 验证通过后启用远端动态 resize。                           |
| 互通        | Windows 11 Pro、Windows Server、xrdp。覆盖 NLA、换证、锁屏解锁、重新附着远端会话、调整尺寸和 Windows 剪贴板换行。每种配置只宣称已验收的能力。                                                                      |

### VNC 交付边界

| 项目        | 实施与验收                                                                                                                                                                                                                                                        |
| ----------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 引擎        | 首个 POC 用 vnc-rs 作为 Rust 兼容基线。若最终选独立实现，以 RFC 6143 为依据，先完成握手、经典认证、Raw、CopyRect、键鼠和更新请求，用 TigerVNC、QEMU 和成熟 client 行为对照。压缩和厂商扩展逐项实现与验收。[RFC 6143](https://www.rfc-editor.org/rfc/rfc6143.html) |
| 配置        | 默认端口 5900，表单存真实端口。协议兼容测试覆盖 RFB 3.3/3.7/3.8 并记录实际覆盖版本。显示号便捷输入可以后续添加。共享会话及只读分别控制，首次默认共享并明确认证方式。                                                                                              |
| 认证        | 经典密码认证只用于已信任的网络或 SSH 路由，并让用户知道远端画面流本身的加密状态。明确处理 8 字节密码限制、无认证选项和服务器不支持的安全类型，禁止静默截断、自动降级或轮流尝试凭据。VeNCrypt、Apple ARD/RealVNC 扩展单列。                                        |
| 输入 / 显示 | 键盘采用 RFB keysym，坐标和滚轮遵循画布映射。Raw 和 CopyRect 跑通后验证 Tight/ZRLE 的性能。光标、剪贴板编码、DesktopSize/ExtendedDesktopSize 按协商能力启用，基础模式始终可用本地缩放。                                                                           |
| 互通        | TigerVNC、TightVNC、QEMU 分别连测，补互联网隔离的 SSH 路由场景。macOS 屏幕共享将兼容密码模式和 Apple 原生认证分开标记。低带宽下验证刷新、重复断连和压缩/尺寸上限。                                                                                                |

### 任务拆分与验收口径

- **共用画布先行**：在 Tauri 开发窗口用模拟 framebuffer 先验证二进制传输、坐标映射、焦点和键盘释放。限制像素数、矩形数据量、每会话及总在途字节。窗口锁屏或失焦停止输入，隐藏标签降低画面投递，恢复时从完整基准帧开始。量化以平台、分辨率、负载和同时打开的会话数记录。
- **连接层其次**：VNC 与 RDP 分别跑通一轮真实连接。验收关闭/取消时未完成的信任弹窗、握手任务和 SSH 路由都能回收。按窗口与连接代数校验输入，旧连接更换尺寸或重连后丢弃过期提交。
- **接进正常入口**：新建/编辑 profile、主机列表和最近连接、连接测试、标签恢复、同步备份和导入导出均覆盖新协议。桌面端未接入的 Web/Docker、CLI 和 MCP 不对外宣告可用图形桌面能力。使用列表和工作区中的正常入口验收，避免以工程样片代替成品路径。
- **跨平台发布**：macOS WKWebView、Windows WebView2 和 Linux WebKitGTK 各跑暗/亮主题、缩放和全屏、窗口来回切换、快捷键、剪贴板、代理/跳板以及低带宽。关闭一个正在重连的标签不得影响其他会话。Windows/Linux ARM 与现有打包目标另跑构建。

## 9. 本次调研的验证边界

已检查仓库现有领域类型、Tauri bridge、会话与工作区入口，以及上述上游文档。尚未编译候选引擎、运行协议 POC、连接真实 RDP/VNC 服务或测量桌面性能；兼容性、工作量与最终依赖版本均待 P0 确认。

## 10. 桌面端实现与验收进度

- RDP 使用 IronRDP connector 0.12、session 0.13 和相关组件。VNC 使用 vnc-rs 0.6.1。两者随 Tauri 桌面端构建。
- 名称、分组和标签之后是「端口与凭据」，集中放置协议选择、地址、端口及认证。网络设备模式属于 SSH 配置。追加协议按同一地址创建独立配置，表单保留各协议的独立草稿。现有 SSH 连接可用作 RDP/VNC 的转发入口。
- 会话画面通过有界 framebuffer 和二进制局部更新送入 Canvas。支持键鼠、显式文本输入、只读、等比适应、实际大小、拉伸填满、动态分辨率、全屏、断开和重连。文本剪贴板默认关闭。RDP 与协商支持 ExtendedDesktopSize 的 VNC 可请求单屏尺寸变更，实际尺寸由服务端确认。
- RDP/VNC 标签默认隐藏系统侧栏，标题栏可按标签重新展开。画布上方使用紧凑的远程桌面工具栏。缩放和分辨率选项保存在各自的连接配置中，重连时 RDP 直接请求保存的固定分辨率，VNC 在连接后请求调整。
- RDP 可按连接保存 Windows 显示缩放。优先通过显示控制通道在会话内请求调整，未确认时提示重连。重连时请求已保存的比例，工具栏单独显示 FileTerm 的窗口缩放。
- RDP/VNC 可按连接保存本地画面刷新上限（10、15、25、30 或 60 FPS，默认 25）。只限制 FileTerm 获取和显示画面更新的节奏，实际帧率还取决于远端更新速度和本地处理能力。
- RDP 在发送凭据前检查系统证书信任或配置的 SHA-256 指纹。系统无法验证证书时，复用主机身份确认弹窗核对 SHA-256 指纹。用户可拒绝、仅本次信任或保存指纹。连接测试只检查协商和证书，保存指纹的选择会回填正在编辑的表单。已配置指纹不匹配时停止连接。经典 VNC 根据密码是否存在选择密码认证或无认证，并接收远端画面尺寸变更。
- 本地 RFB 测试服务验证了类型协商、Raw 像素和键盘输入。真实 Windows/xrdp 与 TigerVNC/QEMU 的兼容性、跨平台打包、多会话性能和桌面应用验收仍需验证。

## 11. 画面性能与传输后续规划

| 能力                | 实施与验收                                                                                                                                                                                                               |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 编码与 CPU/GPU 解码 | 先验证 IronRDP 客户端的 EGFX 集成与 Windows H.264/AVC 互通，量化软件解码的帧率、CPU 和延迟后，再验证各平台硬件解码及回退。只有选定的远端协议与两端能协商 HEVC 时，才提供 H.265 选择。VNC 按服务端支持的 RFB 编码评估。   |
| 动态码率与固定码率  | 首先确认所用协议或被控端是否能控制远端编码器。验证目标码率、实测吞吐和弱网下的延迟；FileTerm 的刷新上限与码率分别展示。                                                                                                  |
| 隐私屏              | 验证被控端是否支持在会话期间遮住物理屏幕，并在断线或崩溃后恢复。界面应能说明当前被控端是否支持，以及物理屏幕是否已经被遮住。                                                                                             |
| P2P（仅规划）       | 以 [rust-libp2p](https://github.com/libp2p/rust-libp2p) 为传输层候选。先设计设备配对与身份验证、连接授权、NAT 穿透和直连失败后的中继路径，再评估两端组件的部署成本。图形编码、隐私屏和输入处理由各自的会话或被控端实现。 |

RDP 图形通道评估见 [IronRDP 客户端 EGFX 跟踪](https://github.com/Devolutions/IronRDP/issues/1464) 与 [微软 RDP 图形能力协商规范](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-rdpegfx/31c6e2b1-335b-4a75-9454-bb2309958c21)。优先完成现有 RDP/VNC 的缩放、重连和画面验证，再引入新图形管线或被控端组件。

### RDP 跨包条带与开源实现对照（2026-12-01）

首次调查时，FileTerm 的 RDP 会话未协商 EGFX。传统 Bitmap Update 提供的是屏幕矩形；一个 PDU 处理完毕后，仍可能有同一次画面变化的其他矩形在途。单 PDU 合批与前端刷新上限各自无法识别这个边界。[微软 Bitmap Update 格式](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-rdpbcgr/d681bb11-f3b5-4add-b092-19fe7075f9e3)

| 项目               | 源码中的提交方式                                                                                                          | 对 FileTerm 的启发                                                                                                                                                                                                                                                                                                                                                                                                    |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Netcatty v1.1.94   | IronRDP WASM 将更新矩形并入一个区域，首个更新触发 16 ms 单次定时器。高流量时每处理 16 个 PDU 就提交并让出浏览器事件循环。 | 先批量解码，再从解码图像复制最新像素。Rust 会话独立于 WebView 事件循环，继续通过 Tokio 调度网络和输入。[渲染补丁](https://github.com/binaricat/Netcatty/blob/v1.1.94/scripts/ironrdp-web-patches/0001-session-responsiveness.patch)                                                                                                                                                                                   |
| DBX RDP v0.2.8     | IronRDP session 0.11 将大矩形切成有界的二进制块。前端写入离屏画布，用 `requestAnimationFrame` 一次画出已收到的脏区。      | 适合跨进程收到多个像素块时合并呈现。FileTerm 每次取帧已只画一个脏区，先解决 Rust 过早发布的问题。[后端发块](https://github.com/caizong10/dbx-plugin-rdp/blob/v0.2.8/backend/src/frame.rs#L121) · [Canvas 提交](https://github.com/caizong10/dbx-plugin-rdp/blob/v0.2.8/src/main.ts#L158)                                                                                                                              |
| RemoteX v0.1.0     | 内置 IronRDP fork 从首个更新起合并 8 ms，再发送脏区。Vue 在动画帧绘制，按约 30 FPS 节流，并移除已被后续补丁覆盖的旧矩形。 | 最接近 FileTerm 的 Rust 和 WebView 分工。FileTerm 保留已发布的画面，由 Rust 确定下一批何时可读，继续由现有 FPS 上限控制取帧。[Rust 合批](https://github.com/apolloqi123/dbx-plugin-remotex/blob/remotex-v0.1.0/backend/vendor/ironrdp-client/src/rdp.rs#L995) · [Vue 绘制](https://github.com/apolloqi123/dbx-plugin-remotex/blob/remotex-v0.1.0/frontend/src/features/remote-desktop/components/RdpSurface.vue#L116) |
| Drift              | Tauri 会话将同一 PDU 的脏矩形持锁写入 GPU 共享缓冲。可见的 WebView Canvas 仍接收每个 PDU 的像素包。                       | GPU 和合并加锁可降低重复上传或锁开销。跨 PDU 的呈现时机仍需另行处理。[Tauri 会话](https://github.com/CREVIOS/drift-rdp/blob/427936d51283bdd21150fd64a3549159c044d28b/src-tauri/src/rdp/session.rs#L578)                                                                                                                                                                                                               |
| IronRDP 官方客户端 | 注册 `GraphicsPipelineClient` 后，EGFX compositor 可在 `EndFrame` 输出已完成的更新区域。H.264 能力由可用解码器决定。      | 支持 EGFX 的服务器可以按协议边界呈现。FileTerm 锁定的 session 0.13 已有 compositor 接口；接入需连测协商、图形重置、解码和传统 Bitmap Update 回退。[原生通道注册](https://github.com/Devolutions/IronRDP/blob/8fa6bdea82f28b27dd39e86d5cd6d80a99685077/crates/ironrdp-client/src/rdp.rs#L2494) · [上游实现记录](https://github.com/Devolutions/IronRDP/issues/1464)                                                    |

- 本次按最后一个有效图形更新后 16 ms 或第一个更新后 40 ms（取先到者）提交。只合并脏矩形坐标，提交时才从 IronRDP 的解码图像复制像素。图形更新之间的输入和协议应答照常处理，同尺寸重新激活保留已解码像素。
- 两个 Fast-Path Bitmap PDU 的回归测试覆盖中间取帧、条带像素顺序与一次提交，连续更新测试覆盖 40 ms 上限。Windows 实机需核对开始菜单、滚动和拖窗，记录实际条带间隔与输入到显示延迟。传统路径上超过合批窗口的条带仍可能分批呈现。

后续先用 Windows 的开始菜单、连续滚动、拖窗测量 1080p 和 4K 的图形包间隔、单批矩形数、解码与提交耗时、IPC 字节数和输入到显示的延迟。对照 EGFX 的 `EndFrame` 提交和传统路径的跨包合批。若主要耗时在 IPC，先去除响应组包时的整块重复拷贝，再根据脏区实际分布评估多矩形传输。相距很远的小矩形合成一个包围盒时，会复制两者之间的像素；整个 4K 包围盒约为 31.6 MiB。

### Netcatty 源码复核与 EGFX 接入

用户在 Netcatty 未看到条带。按 v1.1.94 构建脚本固定的 IronRDP 提交应用了四个补丁，检查实际的 React 连接入口、RDCleanPath 代理、WASM 配置和 Canvas 提交。Netcatty 默认开启 EGFX 并注册 `GraphicsPipelineClient`，没有安装 H.264 解码器，由 IronRDP 只宣告可用能力。普通连接还会宣告传统 RemoteFX bitmap codec，React 默认请求 32 bpp。代理只转发协议数据。WASM 的 EGFX 合成器在 `EndFrame` 交付像素后，Canvas 再按其绘制节奏刷新。它与 FileTerm 锁定的 IronRDP crate 版本号相同，传统 interleaved RLE 源文件逐字节相同。[Netcatty 连接入口](https://github.com/binaricat/Netcatty/blob/v1.1.94/components/remoteDesktop/RdpCanvasView.tsx#L1008) · [锁定的 IronRDP 图形能力和通道](https://github.com/Devolutions/IronRDP/blob/293cb4bee90baddfd7b8ea08d2f46e31947a3888/crates/ironrdp-web/src/session.rs#L2135) · [RDCleanPath 代理](https://github.com/binaricat/Netcatty/blob/v1.1.94/electron/bridges/rdpCleanPathProxy.cjs#L1208)

FileTerm 在现有 IronRDP 上启用同类无 H.264 的 EGFX 通道，保持原有传统 Bitmap Update 协商和 16–40 ms 跨包合批作为回退。EGFX 协商成功后记录 `graphics pipeline EGFX active`，把 IronRDP 已合成的更新直接交给取帧端。处理独立于重新激活的 `ResetGraphics` 尺寸变更，丢弃旧尺寸待提交的脏区。修复效果仍需在出现条带的同一 Windows 主机上确认，同时核对日志中的实际协商路径。上游已记录 16 bpp xrdp 的传统 RLE 缺陷和大尺寸的 EGFX Progressive 裁剪问题，分别有具体触发条件。[16 bpp xrdp 报告](https://github.com/Devolutions/IronRDP/issues/1693) · [大尺寸 EGFX 报告](https://github.com/Devolutions/IronRDP/issues/2547)

### 内网串流与本机画面吞吐

实机确认 EGFX 消除了逐块刷出的现象，但 2560×1440 的会话仍然卡。截图中 60 FPS 是取帧上限，1 FPS 是最近采样内实际画出的更新，本地数据量也只统计 Rust 到 WebView 的像素。单张同尺寸 RGBA 全帧为 14.06 MiB，60 张全帧约为 844 MiB/s，发生在本机进程边界。40–108 ms 的取帧读数包含 Rust 组包和 IPC，单凭截图无法判断服务端生成帧率或网络吞吐。

| 源码参考             | 借鉴点                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Netcatty             | IronRDP WASM 在 WebView 内直接向 Canvas 写已解码的局部像素。其 RDCleanPath 代理转发 RDP 字节，没有 Rust 到 WebView 的全帧 RGBA 传输。[Canvas 入口](https://github.com/binaricat/Netcatty/blob/v1.1.94/components/remoteDesktop/RdpCanvasView.tsx#L1008) · [代理转发](https://github.com/binaricat/Netcatty/blob/v1.1.94/electron/bridges/rdpCleanPathProxy.cjs#L1194)                                                                                                                                                                |
| FreeRDP              | EGFX 的 `EndFrame` 提交可见 surfaces，`gdi_OutputUpdate` 逐个处理实际脏区。通道只在解码能力与设置匹配时宣告 AVC 能力。[GDI 提交](https://github.com/FreeRDP/FreeRDP/blob/master/libfreerdp/gdi/gfx.c#L214) · [能力和帧确认](https://github.com/FreeRDP/FreeRDP/blob/master/channels/rdpgfx/client/rdpgfx_main.c#L475)                                                                                                                                                                                                                |
| Apache Guacamole     | RDP 的 GDI 更新记录脏区，显示计划保留复制和纯色填充等绘制指令，只把图像编码作业交给工作线程。仅在测得大块本机传输仍占主要开销时比较压缩图像等方案。[GDI 脏区](https://github.com/apache/guacamole-server/blob/main/src/protocols/rdp/gdi.c#L95) · [显示计划](https://github.com/apache/guacamole-server/blob/main/src/libguac/display-plan.c#L373)                                                                                                                                                                                   |
| Sunshine / Moonlight | Sunshine 的 NVENC 走低延迟编码。Moonlight 将接收、解码、排队、绘制分别计量，对已解码视频帧的排队设上限。RDP 的合成过程依赖先前更新，FileTerm 应继续按序解码，只合并已解码的画面更新供显示端读取。[NVENC](https://github.com/SunshineStream/Sunshine/blob/master/src/video.cpp#L891) · [排队与丢帧](https://github.com/moonlight-stream/moonlight-qt/blob/master/app/streaming/video/ffmpeg-renderers/pacer/pacer.cpp#L440) · [性能统计](https://github.com/moonlight-stream/moonlight-qt/blob/master/app/streaming/video/ffmpeg.cpp) |

- 本次保留 IronRDP 输出的独立脏矩形，只在合并不增加像素量时常规合并。最多保留 32 个区域以限制开销。一次 IPC 返回一批更新，Canvas 同步绘完。首次连接与恢复可见时仍读取完整画面。当分块数据量不划算时直接发送全帧。
- 2560×1440 开发构建微基准中，Rust 全屏组包由约 39–43 ms 降为 1–3 ms。使用 rustc -O 的热缓存样本中，Rust 组包及响应数据复制从约 1.3–2.5 ms 降为 0.4–0.7 ms。组包计时不包含 WebView IPC、透明度处理和画布绘制。两个远隔像素的合成样例由约 14 MiB 降为 36 字节。
- 内网回归应使用同一台 Windows、同一路由，在 1080p 与 1440p 记录持续滚动和拖窗。分别测量 EGFX 完成帧率、解码/合成时间、Rust 组包和 WebView 传输时间、Canvas 绘制时间，以及实际 RDP 网络字节。若实测主要耗时在 Rust 解码，先验证发布构建及可用的 AVC420/AVC444 解码器。若主要耗时在 WebView 仍接收的大幅更新，再比较跟随窗口的远端分辨率、紧凑图像编码和直接渲染的成本。视频或游戏需要高帧率时，另行评估 Sunshine 这类发送端配合的低延迟串流架构。

### 取帧恢复后的输入与图形调度

2560×1440 的实机截图显示，本地取帧降到 2 ms 后仍观察到 1 FPS，并出现 `Remote desktop input busy`。这个错误来自 Rust 的 64 条输入队列，命令等待可用位置 500 ms 后超时。图形解码和输入发送由同一个 RDP 会话循环推进；目前的截图无法区分长时间处理图形 PDU、网络写阻塞或输入生产过快各占多少。

- Netcatty 的画布每个动画帧最多送一次最新的移动位置，点击和释放有各自的即时提交，触控板滚动保留原始滚动量。WASM 构建采用发布优化，协议网络写使用独立任务。图形处理仍由 IronRDP 独立于 React 控件执行。[鼠标与滚轮](https://github.com/binaricat/Netcatty/blob/v1.1.94/components/remoteDesktop/RdpCanvasView.tsx#L1733) · [WASM 构建](https://github.com/binaricat/Netcatty/blob/v1.1.94/scripts/build-ironrdp-wasm.sh#L133)
- Moonlight 在独立的输入发送线程里合并绝对鼠标位置，按钮事件建立合并边界。视频解码和呈现各有独立调度，呈现队列有上限。Sunshine 端配合捕获和编码；可复用的是输入合并、有界队列和分段测量。RDP 图形 PDU 继续按序处理，避免丢失后续帧依赖的状态。[输入发送](https://github.com/moonlight-stream/moonlight-common-c/blob/master/src/InputStream.c#L355) · [帧队列](https://github.com/moonlight-stream/moonlight-qt/blob/master/app/streaming/video/ffmpeg-renderers/pacer/pacer.cpp#L440)
- FileTerm 在前端合并连续移动和兼容的 RDP 滚动事件，保留按键、按下和释放顺序。Rust 每轮最多批量编码 16 个连续输入，在控制命令边界停下。RDP 会话日志会限频记录耗时较长的 PDU 和高水位输入队列，用于确认是否需要拆分原生读取、编解码和网络写任务。复测需要同一 Windows 主机上持续滚动和拖动，对照 FileTerm 与 Netcatty 的发布优化构建、分辨率、路由、实际图形帧率和响应时间。
