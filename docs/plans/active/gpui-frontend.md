# FileTerm 原生 GPUI 前端迁移

## 2027-01-01 深层入口复核

第 38 批核对[打开弹窗时切换语言与长菜单跨屏定位](../../quality/gpui-parity/paths.md#第-38-批验证)，真实混合 DPI 屏及三端键鼠待验收。

第 37 批核对[远程桌面重连与共享目录](../../quality/gpui-parity/desktop-session.md)、[锁屏重试与原生菜单](../../quality/gpui-parity/lock-screen.md)，补八组四外观预览。系统托盘和远端挂载待实机。

第 36 批核对[模型能力](../../quality/gpui-parity/providers.md)和[协议草稿、远程桌面代理切换](../../quality/gpui-parity/editor-drafts.md)。真实模型请求和远端转发待实机。

第 35 批核对[AI 服务商与审批](../../quality/gpui-parity/providers.md)，更新[九组清单和优先顺序](../../quality/gpui-parity/paths.md)，补充凭据清除、测试和删除状态。

第 34 批对照[版本控制深层入口](../../quality/gpui-parity/version-tabs.md#变更与历史)，补齐变更操作、半选与 SVN 修订读取顺序，增加四组并排预览。

第 33 批对照[标签关闭](../../quality/gpui-parity/tab-close.md)和[分屏任务](../../quality/gpui-parity/terminal-search.md)，验证双窗口取消，补三组关闭快捷键截图。

第 32 批核对[设备粘贴失败](../../quality/gpui-parity/terminal-paste.md)、深色确认框和关闭测试表单后的迟到请求，新增写入失败对照。

第 31 批隔离[跳板认证和独立测试窗口](../../quality/gpui-parity/ssh-login-response.md)，补三组双端预览。实机重连待验证。

第 30 批对照[独立隧道和会话隧道](../../quality/gpui-parity/proxy-manager.md)。分开处理操作失败、后台状态错误和删除弹窗反馈，补充七组双端预览。

第 29 批补查[容器详情、统计和 sudo](../../quality/gpui-parity/host-tools.md)。保留上一轮统计，区分已存凭据与会话授权，并增加日志拖选和授权失败预览。

第 28 批追踪[服务、容器与进程](../../quality/gpui-parity/host-tools.md)，补齐 macOS 关闭入口和重连时的模块选择，修正筛选与授权缓存。

第 27 批追踪[主机工具](../../quality/gpui-parity/host-tools.md)的 tmux 二次确认和异常重试，复核编辑器预览并新增底色回归。

第 26 批追踪[网络连接](../../quality/gpui-parity/network-connections.md)的双层表格、提权取消和采集重试，并复核进程详情共享组件。

第 25 批核对[进程详情](../../quality/gpui-parity/processes.md)和[放弃修改确认](../../quality/gpui-parity/file-editor.md)，更新监控中断、长命令、窄窗口和键盘焦点预览。

第 24 批核对[跨栏复制、冲突与断点](../../quality/gpui-parity/transfer-home.md)和[终端修饰键](../../quality/gpui-parity/command-panel.md)，补齐复制确认忙态与窗口失焦重置。

第 23 批核对[编辑器读取与保存](../../quality/gpui-parity/file-editor.md)，补齐编码重试，修正离屏布局尺寸，保留外部改写保护。

第 22 批核对[文件编辑器](../../quality/gpui-parity/file-editor.md)，补充保存状态、错误反馈和放弃更改的二级确认。

第 21 批核对[命令面板](../../quality/gpui-parity/command-panel.md)，补充参数输入、清空、焦点和多参数预览。

第 20 批核对[终端查找和分屏](../../quality/gpui-parity/terminal-search.md)，关闭失败与过期响应继续跟踪。

第 19 批将密钥目录与代理、隧道管理纳入[九组路径跟踪](../../quality/gpui-parity/paths.md)，未枚举分支继续单列。

[覆盖清单](../../quality/gpui-parity/README.md)按实际操作路径记录本轮对照。主线基准为 `321d4f8f`。历史交接批次的测试数只代表当时的范围。

- [密钥管理器右键与引用状态](../../quality/gpui-parity/key-menu.md)核对列表、引用中禁删、删除前再次检查、文件夹重命名和取消、备注编辑与重复私钥导入。[11 组对照](../../quality/region-previews/index.html?client=compare&q=home-keys-)。真实删除、失败重试及跨窗口拖放待验。
- [SSH 登录](../../quality/gpui-parity/ssh-login-password.md)追到[多连接排队、提交和取消](../../quality/gpui-parity/ssh-login-response.md)，从登录和连接编辑器分别进入[私钥导入子窗](../../quality/gpui-parity/ssh-key-import.md)。[登录预览](../../quality/region-previews/index.html?client=compare&q=ssh-login)使用合成凭据。实机认证与原生文件选择仍待验。
- [串口设备选择](../../quality/gpui-parity/editor-serial-picker.md)继续追到[半双工与冲突提示](../../quality/gpui-parity/editor-serial-mode.md)、[输入与保存](../../quality/gpui-parity/editor-serial-data.md)、[终端与重连上限](../../quality/gpui-parity/editor-serial-terminal.md)。[串口 16 组并排预览](../../quality/region-previews/index.html?client=compare&q=auth-serial)含原密码场景及 15 个新增状态。设备来自合成样本，实际热插拔和驱动适配待验。
- [编辑连接](../../quality/gpui-parity/editor-general.md#编辑连接的身份与凭据)分开核对了[SSH 与 SFTP 重新验证](../../quality/gpui-parity/editor-trust.md)、[RDP 高级设置](../../quality/gpui-parity/editor-rdp-security.md)与[密码和 OTP](../../quality/gpui-parity/editor-secrets.md)。补入[24 组双端预览](../../quality/region-previews/index.html?client=compare&q=auth-)。临时库测试覆盖取消、保存与旧指纹保护。实际换钥、登录挑战、串口设备和桌面协议协商待验。
- [新建连接](../../quality/gpui-parity/editor-general.md)从[分组和标签](../../quality/gpui-parity/editor-identity.md)追到设备模式、路径、[SSH 别名](../../quality/gpui-parity/editor-alias.md)和 FTP 认证。补齐[协议草稿与保存校验](../../quality/gpui-parity/editor-drafts.md)及[16 组双端图](../../quality/region-previews/index.html?client=compare&q=profile-)。仍需核对其他认证方式、键盘焦点和跨平台原生交互。
- [SVN 仓库配置和命令行工具](../../quality/gpui-parity/version-tabs.md#svn-连接配置与命令行工具)单独对照本地提交 `0e02c5af`。修正缺少工具的识别和状态提示。[五组双端预览](../../quality/region-previews/index.html?client=compare&q=version-svn-cli)用模拟安装响应，系统安装与提权待验。
- [连接导入与导出](../../quality/gpui-parity/manager-exchange-paths.md)追踪多选、目录递归、取消、导出与锁屏。[预览](../../quality/gpui-parity/manager-import-list.md)对齐布局、条件和冲突策略，[提交](../../quality/gpui-parity/manager-windows.md#导入预览的提交取消与反馈)保留等待状态、过期选择与来源窗口提示。[八组对照](../../quality/region-previews/index.html?client=compare&q=connection-import)仍有投影、字体和滚动条差异。三端原生选择器待验。
- [管理器窗口](../../quality/gpui-parity/manager-windows.md)复核了标题栏、窄窗操作区和跨窗排序。从[目录](../../quality/gpui-parity/manager-tree.md)跟到[行内按钮和拖动](../../quality/gpui-parity/manager-rows.md)、[右键与删除重试](../../quality/gpui-parity/manager-actions.md)。新增[28 个双端状态](../../quality/region-previews/index.html?client=compare&q=manage-)。导入导出、原生焦点及区域排序仍待核对。
- [传输操作](../../quality/gpui-parity/transfer-actions.md)补齐暂停、终止、继续、清理和强制丢弃确认。[任务行](../../quality/gpui-parity/transfer-rows.md)、[会话底栏](../../quality/gpui-parity/transfer-strip.md)和[事件处理](../../quality/gpui-parity/transfer-events.md)记录分屏、远程桌面、SVN 与下载刷新。新增[十二组双端预览](../../quality/region-previews/index.html?client=compare&q=tasks-)。真实传输和平台差异仍待验证。
- [工具标签](../../quality/gpui-parity/tool-tabs.md)补齐普通首页原位替换、回到首页和服务器管理模式的分支。[文件传输](../../quality/gpui-parity/transfer-home.md)对照双栏与首次目录，[版本控制](../../quality/gpui-parity/version-tabs.md)分离多标签状态并校验 SSH 来源。补录[十组工具页](../../quality/region-previews/index.html?client=compare&q=tool-)。真实远端操作与原生窗口仍需单独验证。
- [首页](../../quality/gpui-parity/home.md)补齐内外层按钮的键盘触发、跨屏焦点和区块排序。不同连接同时打开见会话回归。
- [图标](../../quality/gpui-parity/file-icons.md)复核两项独立设置和文件表、传输、书签、权限及拖动预览的调用点。
- [MCP / CLI](../../quality/gpui-parity/agent.md)修复载入期间可操作、复制反馈位置与切换页签丢失提示。保留独立注册名和扩大权限前的确认。
- [调用记录](../../quality/gpui-parity/call-records.md)修复行键盘触发、详情分组、来源标签、执行命令和元数据滚动。新增[双端对照](../../quality/region-previews/index.html?client=compare&q=home-call-)。
- [会话打开](../../quality/gpui-parity/session-open.md)按连接去重，修复并发启动、终端归属及激活失败回退。[标签关闭与恢复](../../quality/gpui-parity/tab-close.md)记录分组选择、首页持久化和外部会话转后台，右键关闭确认仍有差异。
- [后台会话](../../quality/gpui-parity/background.md)对齐筛选、排序、重连和关闭确认。[外部审批](../../quality/gpui-parity/approval.md)补齐风险、忙态与危险操作。新增[后台五组](../../quality/region-previews/index.html?client=compare&q=home-background)和[审批四组](../../quality/region-previews/index.html?client=compare&q=home-approval)同数据对照。
- [独立管理器](../../quality/gpui-parity/manager-windows.md)对齐标题图标、搜索焦点、排序箭头和分组页脚。连接与命令预览使用共同的目录和条目。

Tauri 和 GPUI 独立维护，默认开发、构建和发布入口保留 Tauri。根目录执行 `npm run dev:gpui`、`npm run build:gpui` 和 `npm run test:gpui` 分别启动、构建和测试 GPUI。两端共用 Rust 服务与数据格式，默认数据目录隔离，详见[架构](../../architecture.md)。

本轮将本地与 SSH 版本控制、SVN 连接和打包传输接入 GPUI。优先验收首页和成功连接后的工作区。原生代码对比视图、历史图、键盘操作与 React 版的视觉和交互一致性仍需逐项验收。下文记录各阶段工作。

## 首页、版本控制与归档传输复核

- [对照合集](../../quality/region-previews/index.html?client=compare)新增 17 组。Tauri 使用 Chromium 渲染真实组件，GPUI 使用 macOS Metal 离屏渲染，分别核对深浅主题及两种按钮形状。截图仅使用合成数据。
- 对照 `foundations.css` 与 `font-stacks.ts` 区分 macOS 默认字体与手动指定的系统字体。首页、外观页和 SVN 表单按实际字体调整标题行高、字距和分隔线。Git 历史图和差异视图核对了深浅主题的线条、缺行斜纹、语法颜色和行内替换。GPUI 继续使用原生分词和差异算法，复杂多行编辑的范围、字形抗锯齿及分数缩放下的像素取整可能与 Monaco 和浏览器不同。
- 对照 Tauri 的 `home-workspace.tsx`、`workspace-stage.tsx` 和 `features/version-control`，核对首页卡片和悬停、普通与服务器模式侧栏、工作树、提交、历史图、SSH 工作副本，以及 SVN 目录、预览、检出、导出。GPUI 原生差异视图沿用文件编辑器高亮，行号、增删顺序和行内标记按 Monaco 版核对，复杂语法着色与换行仍需实测。历史图按可见范围前后各预留 12 行，展开时测量提交说明高度。回归用例覆盖展开、复制、滚动至末尾、筛选和返回工作树。
- 对照连接编辑器和 `interface-settings-panel.css`，核对 SVN 地址变更后的凭据操作、连接管理器和图标设置。文件区域与版本控制图标主题分两列，在 560 逻辑像素及以下纵向排布。
- 对照 `file-manager.tsx` 与 `file-context-menu.tsx`，核对 SSH Shell 能力、普通用户与 root、选择多项、上传格式、下载位置和压缩任务进度。远端 SVN 与 SSH 归档传输仍需联机验证。

## 连接反馈与 MCP / CLI 复核

- [连接提示对照](../../quality/region-previews/index.html?client=compare&q=连接%20·)使用相同的独立窗口。核对保存成功 2.5 秒后消失，测试失败气泡右对齐、可关闭、悬停暂停、移出后 10 秒消失，按钮位置保持不变。
- 新建 SSH 连接测试接受目标主机指纹后，继续认证，指纹留在表单中，随连接保存。回环 SSH 服务器测试覆盖交互和认证，编辑器测试覆盖保存与换主机清除。单独检查已保存连接、跳板机及严格校验策略。
- [MCP / CLI 对照](../../quality/region-previews/index.html?client=compare&q=settings-agent)使用同一份合成数据，覆盖权限、连接范围、本机桥接、客户端配置与 CLI。截图可核对布局，真实客户端的注册和启动需另行验证。

## 首批验收

- 首页按原版检查标签栏、导航、欢迎区、统计、最近使用、全部连接、空态和窄窗口。连接管理器和独立编辑器需要核对分组、筛选、表单、协议切换与保存回读。
- 在同一份会话数据下，核对连接状态、侧栏监控、进程排序、网络曲线、终端字格与光标、命令栏、文件区、传输条。切换选中项后检查颜色与边界，收起文件区后终端应占满可用高度，展开后恢复原位置。
- 检查输入法组合、复制粘贴、查找、目录跟随、双栏文件操作、切换标签和锁定。会话模拟数据测试与真实 PTY 测试方法见[开发版识别与预览](../../quality/desktop-ui-preview.md)。

## 后续验证与迁移

- 继续对照原版的终端分屏、系统详情、文件权限与归档、提权交互、隧道创建和监控指标排序。用明确授权的 SSH/SFTP、FTP、Telnet 和串口环境验证实际连接与传输，覆盖断线和重连。
- 继续迁移远程桌面、设置、多服务器管理、AI 上下文及其他独立窗口。核对 Windows、macOS、Linux 的缩放、原生菜单、按键和字体后再切换发布与打包链。

## 2026-12-29 源码基准与验收矩阵

原版取迁移前提交 `9d94149c`，与 `c888e4f8` 工作树中的 renderer 对照无差异。GPUI 以 `feat/migrate-to-gpui` 的 `c888e4f8` 加本机未提交改动为准。当前处于第一阶段。下表中静态通过只指所列子项经过编译和自动化检查，所有项目均待实际验收。未列出验证结果的入口均为未检查。

| 页面                   | 当前代码与证据                                        | 未完成或待验收                                       |
| ---------------------- | ----------------------------------------------------- | ---------------------------------------------------- |
| 首页、工作区与标签栏   | overview、chrome、tabs 已实现部分。布局与悬停测试通过 | 入场、标签增删排序、快捷键、跨窗口焦点               |
| 连接管理、表单         | manager、editor 已实现部分。分段、缩放与保存测试通过  | 全部协议字段、测试连接、凭据交互、分组拖拽           |
| 命令管理               | commands 有增删改移测试                               | 独立窗口实测、变量、批量操作                         |
| 代理、隧道、密钥       | library 抽屉入口测试通过                              | 表单生命周期、实际连接、转发规则与安全提示           |
| 后台、记录、传输       | library 有列表与操作                                  | 筛选、排序、取消、重试、进度与错误                   |
| 设置                   | settings 切页、筛选、偏好持久化测试通过               | 自定义变体、预设切换视觉、各设置项即时生效、重启回读 |
| 终端                   | 独立色板、分屏、快捷键与选区部分静态通过              | 分屏、查找、IME、字体、滚动、PTY、快捷键             |
| 文件管理、文件传输     | 会话文件面板、权限矩阵与独立双栏复制部分静态通过      | 右键菜单、跨主机、权限、拖放、同步目录与进度实测     |
| 服务器监控、主机工具   | 监控、主机工具、多服务器和拓扑部分静态通过            | 多服务器、排序、曲线、指标配置                       |
| 远程桌面、AI 侧栏      | 远程桌面、纯对话、历史与终端引用部分静态通过          | RDP/VNC 画面输入、AI 上下文与审批                    |
| 锁屏、更新、通知、串口 | 部分入口存在                                          | 生命周期、错误反馈、设备与平台差异                   |

### 本轮源码变更

- 共用分段控件负责覆盖文字的裁剪与中断续动。编辑连接和路由的操作继续使用原有回调。协议切换和垂直导航复用同一个位置插值函数。键盘、不同缩放下的逐帧裁剪仍待复核。
- 从 `packages/core` 同步四份基准配置，命令为 `node apps/gpui/scripts/sync-gpui-themes.mjs`。直接读取六组 iTerm2 主题的十二份 CSS。单测核对两种变体、字体保留、Dracula 混色与 Rust 配置反序列化。终端按独立主题解析 ANSI、光标、搜索命中、滚动尺和选区。
- 文件编辑器已接入本地和远程读写服务。使用独立 GPUI 编辑器、行号、查找、换行切换、快捷保存及关闭保护。保存前回读只能发现回读时已经发生的更改。接入编码重载、换行格式和编辑菜单。语言模式、完整菜单和真实远程保存尚待核对。
- 主窗口与独立管理器共享数据。菜单入口由 `chrome/menubar.rs` 调用，管理器回调显式传递页面类型，连接操作回到主窗口。命令、代理、隧道与文件窗口共用 `form_window.rs`，连接表单保留已有创建链路。所有窗口均待原生平台实测。

### 多服务器模式

- 参照 workspace-mode-settings-panel、host-rail、host-groups、server-management-sidebar 及 server-management-overview。已接入模式预览、间隔偏好、目录折叠、连接状态过滤、主机记忆、分组标签快捷键和右侧监控。待查窄屏、后台会话、临时会话与多窗状态。
- 总览使用共享的搜索框、下拉选择、分段选项、连接树、会话指标源、菜单和滚动条。已接入卡片、列表、目录、标签、状态筛选、自然排序和详情栏。批量操作、拖动排序、悬停与尺寸仍待对照。未进行原生窗口验收。
- 虚拟窗口及模型测试覆盖模式切换、间隔保留、主机分组、在线条件、视图切换、临时排序、文件夹过滤和侧栏折叠。Windows 在 GPUI 子目录运行 cargo test --locked，91 项通过、2 项忽略。

### 拓扑画板与服务器记录

- 依照 server-topology-model、server-topology-page、node-card、use-node-drag、topology-canvas-viewport 和 server-insights-store 实现手动节点、三档尺寸、指标显隐及排序、节点拖动与键盘移动、备注、手动连线、代理和跳板关系、画布缩放与平移。GPUI 使用 Rust UI 状态存储。WebView localStorage 原有画板尚未迁移。服务状态、连线直接选中、菜单、错误恢复、触控板及像素细节待查。
- 复用会话指标与 UI 状态键，配置延时写入，保留最近 12 次连接结果。仅在失败行有明确前缀时记录摘要。Windows 虚拟测试及模型验证 97 通过、2 忽略。未发起真实连接。

### 原生远程桌面接入计划

1. 分离 Tauri 窗口和已有远程桌面协议的编译条件，维持 Web 端禁止打开、后台与分屏限制。保留协议验证、会话生命周期及信任交互。
2. 在 Rust 命令边界复用既有帧通知、会话代数和输入校验。GPUI 使用软件解码图像并映射坐标。验证帧更新、断开、重连、键盘与只读。
3. 补查工具栏、分辨率和缩放、全屏、剪贴板、声音、文件夹、跨屏、窗口快捷键和平台行为。实机操作留到统一验收。

### 独立窗口

基准为 `src-tauri/src/lib/windows.rs`、`platform.rs` 与 `window_geometry.rs`。逐项核对 renderer 调用点、bridge 参数、重复打开、主窗锁定、焦点归还、缩放、关闭与退出清理。

| 原版标识           | 尺寸 / 最小尺寸     | GPUI 状态                                                                                                        |
| ------------------ | ------------------- | ---------------------------------------------------------------------------------------------------------------- |
| main               | 按显示器及记忆尺寸  | 已实现部分，待实测                                                                                               |
| connection-manager | 860×680 / 760×520   | 菜单打开独立管理器，侧栏保留页面导航。双窗口同时打开、同类复用、关闭与主页面保留测试通过。搜索和滚动状态仍需分离 |
| command-manager    | 860×680 / 760×620   | 菜单打开独立管理器，侧栏保留页面导航。双窗口同时打开、同类复用、关闭与主页面保留测试通过。搜索和滚动状态仍需分离 |
| connection-form    | 860×680 / 760×620   | 已有独立窗口。按父窗口居中与工作区裁切测试通过，待核对复用、切换目标与焦点                                       |
| command-form       | 860×680 / 760×620   | 改为独立窗口，按种类复用。新建、编辑、关闭、保存失败与异步回写待实测                                             |
| proxy-form         | 860×680 / 760×620   | 改为独立窗口，按种类复用。新建、编辑、关闭、保存失败与异步回写待实测                                             |
| tunnel-form        | 860×680 / 760×620   | 改为独立窗口，按种类复用。新建、编辑、关闭、保存失败与异步回写待实测                                             |
| file-editor        | 1220×780 / 1040×620 | 按来源、标签和路径分别打开或复用。关闭保护、本地 BOM 与冲突测试通过，远程读写待实测                              |

### 公共组件

| 原版组件                         | 当前状态                                                       |
| -------------------------------- | -------------------------------------------------------------- |
| button                           | 操作与图标圆角已接入部分调用方，继续核对尺寸、状态与其余入口   |
| card                             | 未检查                                                         |
| confirm-action-dialog            | ui/confirm 已共用，待验焦点、按钮与退场                        |
| dialog                           | 待核对遮罩、焦点、进出动画                                     |
| dropdown-select                  | ui/select 已共用常规与紧凑选择器，方向键测试通过，菜单动画待核 |
| feedback-bubble                  | 未检查                                                         |
| icon-label                       | 未检查                                                         |
| input                            | 需核对中性焦点环及复合输入                                     |
| manager-sort-header              | 五页共用 ui/select，键盘切换及后台行高已测，菜单视觉待核       |
| material-icon                    | 未检查                                                         |
| panel-action-button              | 拓扑共用 32px 面板按钮，SSH 路由待核                           |
| segmented-control                | 连接、路由及仪表盘复用，键盘和滑块裁剪单测通过，缩放待实测     |
| selection-indicator              | 共用中断续动逻辑，几何测试通过                                 |
| sensitive-input-dialog           | 未检查                                                         |
| sidebar-toggle                   | 未检查                                                         |
| sidebar-update-hint              | 未检查                                                         |
| subtab-bar                       | 未检查                                                         |
| table-column-resizer             | 未检查                                                         |
| tag-input                        | 未检查                                                         |
| toggle-switch                    | 远程桌面设置与文件夹复用，指针、键盘、禁用和滑块尺寸单测通过   |
| transfer-sidebar-setting-control | 未检查                                                         |

### 主题与动画

`styles/tokens/foundations.css`、`semantic.css` 与主题 CSS，经 `app/theme-config.ts` 和 `packages/core/src/index.ts` 核对。GPUI 的 `ui.rs`、`ui/theme.rs`、`ui/terminal.rs` 处理内置主题、紧凑皮肤的部分派生色、十六进制覆盖与终端颜色。待核对非十六进制覆盖、透明效果、控件局部覆盖、跨窗口主题刷新与系统变体。

下表按 CSS 源文件枚举关键帧及过渡。数量为源码声明数，不代表已迁移。除首页悬停、抽屉和分段控件已部分实现外，逐项覆盖仍待检查。

| 原版 CSS                                                                    | 关键帧                                                                                               | transition 声明 |
| --------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- | --------------- |
| `components/common/button/button.css`                                       | ft-btn-spin                                                                                          | 3               |
| `components/common/card/card.css`                                           | —                                                                                                    | 1               |
| `components/common/confirm-action-dialog/confirm-action-dialog.css`         | —                                                                                                    | 2               |
| `components/common/dialog/dialog.css`                                       | ft-dialog-fade-in, ft-dialog-pop-in, ft-dialog-fade-out, ft-dialog-pop-out                           | 0               |
| `components/common/dialog/form-dialog.css`                                  | —                                                                                                    | 1               |
| `components/common/dropdown-select/dropdown-select.css`                     | ft-dropdown-fade-in, ft-dropdown-reduced-fade-in, ft-dropdown-fade-out, ft-dropdown-reduced-fade-out | 6               |
| `components/common/feedback-bubble/feedback-bubble.css`                     | feedback-bubble-enter, feedback-bubble-exit                                                          | 1               |
| `components/common/input/input.css`                                         | —                                                                                                    | 2               |
| `components/common/segmented-control/segmented-control.css`                 | —                                                                                                    | 2               |
| `components/common/sidebar-update-hint/sidebar-update-hint.css`             | —                                                                                                    | 1               |
| `components/common/subtab-bar/subtab-bar.css`                               | —                                                                                                    | 1               |
| `components/common/tag-input/tag-input.css`                                 | ft-tag-input-menu-in                                                                                 | 3               |
| `components/common/toggle-switch/toggle-switch.css`                         | —                                                                                                    | 2               |
| `features/commands/command-editor-modal.css`                                | —                                                                                                    | 4               |
| `features/common/button/button.css`                                         | ft-btn-spin                                                                                          | 1               |
| `features/common/card/card.css`                                             | —                                                                                                    | 1               |
| `features/common/input/input.css`                                           | —                                                                                                    | 2               |
| `features/connections/connection-modal.css`                                 | connection-section-enter                                                                             | 0               |
| `features/files/path-bookmarks-button.css`                                  | —                                                                                                    | 1               |
| `features/files/remote-directory-tree.css`                                  | remote-directory-spin                                                                                | 0               |
| `features/layout/app-main-workspace.css`                                    | —                                                                                                    | 5               |
| `features/layout/host-tools-wing.css`                                       | —                                                                                                    | 1               |
| `features/layout/tab-bar.css`                                               | —                                                                                                    | 1               |
| `features/proxies/ssh-route-manager.css`                                    | —                                                                                                    | 1               |
| `features/server-management/server-management-list.css`                     | —                                                                                                    | 1               |
| `features/server-management/server-management-overview.css`                 | —                                                                                                    | 4               |
| `features/server-management/server-topology-page.css`                       | —                                                                                                    | 7               |
| `features/settings/settings-modal/panels/interface-settings-panel.css`      | —                                                                                                    | 1               |
| `features/settings/settings-modal/panels/updates-settings-panel.css`        | —                                                                                                    | 3               |
| `features/settings/settings-modal/panels/web-login-settings-panel.css`      | —                                                                                                    | 1               |
| `features/settings/settings-modal/panels/workspace-mode-settings-panel.css` | —                                                                                                    | 1               |
| `features/settings/settings-modal/settings-disclosure-summary.css`          | —                                                                                                    | 2               |
| `features/system/monitoring-overlay.css`                                    | monitoring-overlay-spin                                                                              | 0               |
| `features/system/process-workspace.css`                                     | —                                                                                                    | 1               |
| `features/system/system-resource-meters.css`                                | —                                                                                                    | 2               |
| `features/system/system-sidebar-controls.css`                               | —                                                                                                    | 2               |
| `features/workspace/overview-page.css`                                      | —                                                                                                    | 1               |
| `styles/features/ai-copilot.css`                                            | ai-copilot-panel-enter, ai-copilot-loading-spin, ai-copilot-indicator-pulse                          | 13              |
| `styles/features/close-button.css`                                          | —                                                                                                    | 2               |
| `styles/features/commands.css`                                              | —                                                                                                    | 14              |
| `styles/features/common-controls.css`                                       | —                                                                                                    | 6               |
| `styles/features/component-skins/forms-skin.css`                            | —                                                                                                    | 7               |
| `styles/features/component-skins/light-skin.css`                            | —                                                                                                    | 2               |
| `styles/features/file-editor.css`                                           | —                                                                                                    | 5               |
| `styles/features/home.css`                                                  | page-card-in-up, page-card-in-down, dot-glow, status-pulse                                           | 14              |
| `styles/features/modal-components.css`                                      | —                                                                                                    | 21              |
| `styles/features/modals.css`                                                | button-spinner-rotate                                                                                | 12              |
| `styles/features/overview.css`                                              | —                                                                                                    | 6               |
| `styles/features/proxies.css`                                               | —                                                                                                    | 1               |
| `styles/features/security.css`                                              | session-lock-shake                                                                                   | 7               |
| `styles/features/session.css`                                               | workspace-loading-state-rotate                                                                       | 40              |
| `styles/features/shell.css`                                                 | workspace-stage-fade-in                                                                              | 7               |
| `styles/features/ssh-keys.css`                                              | —                                                                                                    | 1               |
| `styles/features/theme-custom-skin.css`                                     | —                                                                                                    | 6               |
| `styles/features/workstation-skin.css`                                      | —                                                                                                    | 11              |
| `styles/global.css`                                                         | —                                                                                                    | 2               |

### 弹窗、菜单、浮层、快捷键与事件入口

按 renderer 静态扫描建立索引。文件名或源码命中只说明需要审计，动态调用链待逐项核实。

| 目录                       | 弹窗与浮层相关文件                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | 键盘与窗口入口文件                                                                                                                                                                                                                                                                          |
| -------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| components                 | `common/sidebar-update-hint/sidebar-update-hint.tsx`, `terminal-context-menu.tsx`, `terminal-view.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `common/confirm-action-dialog/confirm-action-dialog.tsx`, `common/dialog/dialog.tsx`, `common/dropdown-select/dropdown-select.tsx`, `common/table-column-resizer/table-column-resizer.tsx`, `common/tag-input/tag-input.tsx`, `terminal-find-bar.tsx`, `terminal-lifecycle-interactions.ts` |
| features/ai                | `ai-copilot-panel.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `ai-copilot-composer.tsx`                                                                                                                                                                                                                                                                   |
| features/commands          | `command-manager-modal.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | `command-center.tsx`, `command-code-editor.tsx`, `command-manager-modal.tsx`, `command-preview-pane.tsx`                                                                                                                                                                                    |
| features/common            | `portable-update-dialog.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | `context-menu.tsx`, `manager-inline-folder-row.tsx`, `vertical-scrollbar.tsx`                                                                                                                                                                                                               |
| features/connections       | `config-input-prompt-modal.tsx`, `connection-form-host.tsx`, `connection-manager-modal.tsx`, `connection-proxy-section.tsx`, `connection-tunnel-section.tsx`, `external-operation-confirmation.tsx`, `ssh-private-key-field.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | `backup-password-modal.tsx`, `connection-manager-modal.tsx`, `ssh-config-host-field.tsx`, `ssh-key-passphrase-modal.tsx`, `ssh-keyboard-interactive-modal.tsx`, `sudo-password-prompt-modal.tsx`                                                                                            |
| features/file-transfer     | `file-transfer-workspace.tsx`, `transfer-pane-context-menu.tsx`, `transfer-pane.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `file-transfer-workspace.tsx`, `transfer-pane.tsx`                                                                                                                                                                                                                                          |
| features/files             | `file-context-menu.tsx`, `file-editor-modal.tsx`, `file-manager-context-menu-host.tsx`, `path-bookmark-provider.tsx`, `path-bookmarks-button.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `file-action-modal.tsx`, `file-editor-modal.tsx`, `file-manager.tsx`, `file-permission-modal.tsx`, `file-tables.tsx`, `path-bookmarks-button.tsx`, `remote-directory-tree.tsx`, `root-access-modal.tsx`, `smb-credentials-modal.tsx`, `smb-share-picker-modal.tsx`                          |
| features/host-tools        | `host-tools-content.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | —                                                                                                                                                                                                                                                                                           |
| features/layout            | `app-modal-portals.tsx`, `app-standalone-windows.tsx`, `modal-portal-manager.tsx`, `tab-context-menu.tsx`, `web-window-overlay-host.tsx`, `window-menubar.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `host-rail.tsx`, `tab-bar.tsx`, `use-workspace-tab-shortcuts.ts`, `web-window-overlay-host.tsx`                                                                                                                                                                                             |
| features/proxies           | `proxy-form-host.tsx`, `proxy-manager-page.tsx`, `ssh-proxy-assignment-dialog.tsx`, `ssh-route-manager.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | `proxy-manager-page.tsx`                                                                                                                                                                                                                                                                    |
| features/security          | `security-settings-panel.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | `session-lock-screen.tsx`                                                                                                                                                                                                                                                                   |
| features/serial            | `serial-toolbar.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `serial-quick-send-panel.tsx`                                                                                                                                                                                                                                                               |
| features/server-management | `server-command-batch-dialog.tsx`, `server-management-overview.tsx`, `server-profile-context-menu.tsx`, `server-topology-page.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | `server-topology/node-card.tsx`, `server-topology/node-display-settings.tsx`, `server-topology/node-memo.tsx`, `server-topology/topology-canvas-viewport.tsx`, `server-topology-page.tsx`                                                                                                   |
| features/settings          | `settings-modal/panels/ai-settings-panel.tsx`, `settings-modal/panels/app-icon-picker.tsx`, `settings-modal/panels/connections-settings-panel.tsx`, `settings-modal/panels/diagnostic-log-settings.tsx`, `settings-modal/panels/interface-display-settings.tsx`, `settings-modal/panels/interface-settings-panel.tsx`, `settings-modal/panels/local-terminal-settings-panel.tsx`, `settings-modal/panels/open-source-notices.tsx`, `settings-modal/panels/overview-content-settings-section.tsx`, `settings-modal/panels/shortcut-settings-panel.tsx`, `settings-modal/panels/sync-settings-panel.tsx`, `settings-modal/panels/terminal-display-settings-section.tsx`, `settings-modal/panels/terminal-interaction-settings-section.tsx`, `settings-modal/panels/update-route-settings.tsx`, `settings-modal/panels/updates-settings-panel.tsx`, `settings-modal/panels/workspace-mode-settings-panel.tsx` | `settings-modal/panels/ai-settings-panel.tsx`, `settings-modal/panels/connections-settings-panel.tsx`, `settings-modal/panels/shortcut-settings-panel.tsx`, `settings-modal/panels/terminal-interaction-settings-section.tsx`, `settings-modal/panels/update-route-settings.tsx`            |
| features/ssh-keys          | `ssh-key-manager-page.tsx`, `ssh-key-note-dialog.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | `ssh-key-manager-main.tsx`, `ssh-key-note-dialog.tsx`                                                                                                                                                                                                                                       |
| features/system            | `monitoring-toggle.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | `network-socket-table.tsx`, `process-workspace.tsx`, `system-resource-meters.tsx`                                                                                                                                                                                                           |
| features/terminal          | —                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `autocomplete/use-terminal-completion.ts`, `terminal-dock.tsx`, `use-network-device-paste.ts`                                                                                                                                                                                               |
| features/transfers         | `transfer-center.tsx`, `transfer-popover.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | —                                                                                                                                                                                                                                                                                           |
| features/tunnels           | `tunnel-form-host.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | —                                                                                                                                                                                                                                                                                           |
| features/workspace         | `background-sessions-page.tsx`, `home-workspace.tsx`, `mcp-call-log-page.tsx`, `remote-desktop-toolbar.tsx`, `ssh-tunnel-panel.tsx`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | `background-sessions-page.tsx`, `mcp-call-log-page.tsx`, `overview-page.tsx`, `remote-desktop-toolbar-popover.tsx`, `remote-desktop-workspace.tsx`                                                                                                                                          |
| hooks                      | `file-operations-transfers.ts`, `file-operations-types.ts`, `use-file-operations.ts`, `use-workspace-tabs.ts`, `workspace-tabs-types.ts`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | `use-file-operations.ts`, `use-session-security.ts`                                                                                                                                                                                                                                         |
| lib                        | —                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `renderer-interaction-performance.ts`                                                                                                                                                                                                                                                       |
| xterm-adapters             | —                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `terminal-input-compat.ts`                                                                                                                                                                                                                                                                  |

### 验证记录

Windows，Rust 1.101.0，`npm run test:gpui` 87 通过、0 失败、2 忽略。忽略项为 Windows PTY 和原生窗口。尚无运行截图、录屏、性能或跨平台证据。下一步继续核对窗口、控件复用和业务入口，完成源码复查后再进入集中实测。

本轮 Windows 门禁通过 `npm run typecheck`、`npm run lint`、全仓指定路径 Prettier、renderer 测试 484 项、`npm run test:tauri` 1177 项（另 2 项忽略）和 Tauri 全特性 Clippy。GPUI 单独执行 `cargo fmt --check`、`cargo check --tests --locked` 和 `cargo clippy --locked --all-targets --no-deps`。后端在 GPUI 关闭默认特性时仍有 26 条警告。

### 远程桌面与公共控件增量

- 已接入 RDP/VNC 原生会话、增量图块、鼠标键盘与失焦释放、只读、缩放和尺寸变更、PNG、手动文本剪贴板、共享目录状态与 PCM 播放。Windows 全局按键捕获、双击右 Alt、文件剪贴板、重连后分辨率、音量滑块和多显示器仍待核对。
- 连接目标、路由及仪表盘视图共用分段控件，覆盖方向键选择、禁用项和中性色。焦点与动画实效留待集中验证。
- GPUI 102 通过、2 忽略，后端 1180 通过、2 忽略。两端 Clippy 通过，GPUI 依赖的后端仍有 35 条警告。Linux 需 ALSA 开发包。尚未运行应用、连接远端或测试音频设备。
- 接下来按 split-pane-layout.tsx、session.css 与 tab_layout.rs 核对终端树、激活、拖动比例与关闭提升，保留顶层标签身份。

### 终端窗格增量

已按原版树结构分配窗格、8px 拖动区、10% 至 90% 比例与 2px 激活边框。子窗格单独初始化缓冲、绘制和接收输入，顶层只显示根标签。视图菜单与终端菜单支持水平和垂直分屏。关闭快捷键优先处理当前窗格。GPUI 模拟测试 104 通过、2 忽略，覆盖双窗格写入目标和拖动轴，菜单调整后 Clippy 通过。待复查快速切换后的异步快照、悬停滚轮、关闭提升和多层拖动。下一批统一快捷键设置与运行时分发。

### 快捷键设置增量

按 keyboard-shortcuts.ts 与 shortcut-settings-panel 对照实现 18 个动作、按平台展示、录制、退格停用、恢复、保留键和冲突校验。标签栏与终端读同一绑定，数字 9 指向最后一个可见标签。覆盖 GPUI 模拟录制、停用、重置及别名测试（106 通过、2 忽略）。本机配置写入 Rust UI 状态 fileterm.shortcuts，旧 WebView 数据未迁移。实际物理键位、系统快捷键、焦点切换和输入法仍待集中验证。后续处理动态菜单提示和日志导出。

### 终端菜单增量

菜单栏与终端共用带快捷键的菜单项。补入粘贴选区、清屏、经 Rust 会话日志服务导出后由 GPUI 选择路径。清屏测试覆盖光标行及未接收完整的控制序列，GPUI 107 通过、2 忽略。导出保留独占新建保护，未验证原生文件对话框，默认使用文档目录。下一步对齐表单下拉。

### 下拉控件增量

GPUI ui/select 统一选项模型与 36px 触发器、13.5px 字号、10px 内边距和 280px 菜单上限，连接、认证、密钥、代理、设置和仪表盘使用同一字段。修复仪表盘筛选区域占用过大拦截侧栏点击。设置模拟测试验证 120 经方向键与 Enter 保存为 300，切换模式后保留。107 通过、2 忽略。弹层动效、展开箭头、macOS 系统选择行为仍待核对。

### 窗格焦点回归

悬停滚轮直接路由到对应窗格，保留键盘焦点。临时 SSH 沿用原版分屏限制。根标签内合并连续激活请求，避免旧快照将输入切回之前的窗格。GPUI 107 通过、2 忽略，Clippy 未报告 GPUI 源码问题。尚需实测并发关闭、切换首键和远端回执。下一步核对 AI 侧栏对话管理与现有服务边界。

### AI 侧栏对话记录增量

本地历史标题搜索、当前对话和消息计数、切换提供商对应会话、新建、删除前确认、请求中止及关闭取消已接入。锁定时释放侧栏状态。GPUI 108 通过、2 忽略，模拟验证筛选及确认前不删除。未发送模型请求。上下文预览、审批、重试、消息排版与工具活动仍需还原。继续对照 app-shell-utils、use-app-resize 和 host-tools-wing 的宽度约束。

### 主机工具、设置窗口和 AI 侧栏

GPUI 的主机工具使用独立原生窗口，按当前 SSH 会话和连接版本更新。打开时优先贴近主窗口右侧，其次左侧。两侧空间都不足时靠工作区右边缘显示，允许覆盖主窗口。窗口关闭时沿用原有宽度存储键。主窗口尺寸保持不变，AI 侧栏仍可调宽。

右上角齿轮和 AI 配置入口复用同一设置子窗口。左侧导航的设置页保留。隔离测试覆盖独立窗口、重复打开、会话保持、主机工具重连、折叠监控和本地终端尺寸。跨屏及真实 SSH 服务列表仍需实测。

### 消息呈现增量

按 ai-copilot-message-list 和 ai-copilot-markdown 使用 GPUI TextView 处理助手 Markdown，用户消息保留纯文本。禁止文档自动加载图片，点击链接前复用后端 HTTP/HTTPS 校验，提供消息与代码复制。输入框处理 Enter、Shift+Enter 和组合输入。GPUI 109 通过、2 忽略，增加无可用提供商时历史消息可见、不可发送的检查。尚未验证实机 IME、长文本滚动和复制反馈。

### 模型选择增量

提供商、模型和推理强度复用 ui/select 的 27px 紧凑样式。按 ai-reasoning.ts 优先使用显式能力，再匹配已知模板，强度落盘使用 ai-copilot.reasoning-effort.v1。GPUI 110 通过、2 忽略，覆盖模型族与键盘换模。未发起实际请求。下一步处理失败后草稿、重试及单条消息管理。

### AI 重试和删除

只有错误后最后一条为用户消息时提供重试，沿用 Rust retry 流程，启动失败保留草稿。删除单条消息使用确认框并核对当前会话身份。测试覆盖确认取消、失败状态、生成中不可重试，GPUI 110 通过、2 忽略，未对真实提供商执行。下一步接入原有参考终端开关和一次性预览。

### 参考终端增量

对话模式默认关闭参考终端，启用后发送或重试才调用既有 Rust 一次性上下文服务。提交前复查提供商、连接、主标签、窗格和会话版本。GPUI 111 通过、2 忽略，覆盖已断开时阻止发送并保留草稿，以及过期版本和其他窗格的预览拒绝。未读取真实终端或上传数据。继续核对工具活动展示及人工审批。

### 工具活动卡片

历史与流式工具活动共用卡片，按提案 ID 更新状态，显示风险、解释、命令复制、结果说明与 stdout。公共滚动条增加按内容高度布局，输出上限 144px。GPUI 111 通过、2 忽略，覆盖历史卡片与错配结果。当前保持纯对话，人工审批和模式切换仍待接入，未执行工具命令。

### 公共确认框

14 个确认入口接入 ui/confirm，覆盖关闭、退出、放弃更改、删除、导出、停止监控、切换文件访问模式等。采用原版 540px 宽、18px 圆角、标题与正文行高、主题弹窗色，保留 GPUI 默认页脚与焦点处理。带输入表单与导入预览独立。GPUI 111 通过、2 忽略。页脚按钮样式、间距、弹窗动画、缩放和键盘焦点仍需核对。

### 文件权限

本地与远端菜单接入权限矩阵、3/4 位八进制输入、目录递归与应用范围。路径、访问模式、文件记录与远端版本复查后复用既有变更和刷新流程。显式保留高位权限。非 Unix 本地后端原本空操作返回成功，GPUI 改为明确提示不支持。GPUI 113 通过、2 忽略，含权限解析、矩阵和取消，Clippy 未报告 GPUI 警告。未实改权限，符号链接语义、递归错误、设备与实机外观待验。

### 独立文件传输工作区

Page::Transfers 提供两侧独立目录、来源选择、路径输入、筛选、排序、多选、拖动、复制确认、覆盖或跳过、进度队列入口与返回。沿用现有 Rust 浏览、上传、下载与跨服务器复制接口。复用 Pane、确认框和虚拟列表，公共下拉支持单项禁用。断开和 root 模式拒绝复制，目录请求序号和连接版本防过期，按完成事件匹配刷新目录。GPUI 115 通过、2 忽略，Clippy 无 GPUI 警告。未实际传输。右键、键盘、路径细节、跨页生命周期、并发刷新与实机验收仍待补。

### 双栏文件操作

右键菜单与焦点列表接入打开、刷新、新建、重命名、复制路径、剪切、粘贴、权限、删除、跨侧复制和全选。文件权限弹窗共用，原有会话列表与双栏共用重名分配、读写及编辑器。115 项通过、2 忽略，含 F2、Delete、取消、同目录重名和原地剪切检查。跨目录剪贴板、文件与目录选择器、书签及实际文件读写仍待验证。

### 文件选择器、粘贴和过期确认

双栏菜单新增远端上传和下载选择器、路径收藏。剪贴板按来源和会话版本保存快照，跨目录粘贴不再要求来源文件可见。拖动、方向复制、跨端粘贴与选择器共用提交前复查和覆盖提示。115 项通过、2 忽略，包括模拟在确认期间目录请求变化、焦点就绪后确认、拒绝入队并提示。真实文件选择器、平台路径、跨端队列和冲突策略仍待实测。

### CSS 主题回查

12 个 iTerm2 变体直读原始 CSS 界面色，复用基本主题令牌读取器与预乘混色。保留同变体显式覆盖，支持十六进制、RGB、RGBA、百分比和透明色。危险按钮四态独立于错误文字，主题安装补充遮罩、选区、插入光标、标题栏与状态。GPUI 116 通过、2 忽略。自定义主题编辑、逐变量继承、阴影和跨平台视觉待核。

### 自定义主题编辑

51 项界面、语义、终端、搜索和 ANSI 颜色共用 GPUI 颜色选择和 HEX 控件，接入即时首选项、保存、原位更新、删除确认、双变体字体同步和保存上限。自定义 FileTerm 仅替换相对基准变化的颜色，HEX 大小写归一比较，终端支持显式覆盖。GPUI 120 通过、2 忽略，覆盖字段序列化、双变体更新与取消删除。未实测取色弹层、焦点、变体预览和系统跟随。

### 2026-12-29 字体库

- GPUI 启动及解锁注册本地字体，设置页接入导入、字重与格式、删除确认和同族最后一份删除后的主题回退。共用 Rust 字体索引检查，Tauri 保留数据 URL。
- 隔离字体往返测试通过。GPUI 未提供卸载已注册字形的接口，进程内缓存可能保留到重启。平台回退和实际排版待核对。

### 2026-12-29 界面缩放与字体回退

- 依据 ui-font-scale.ts、ui-zoom.ts 统一换算设计尺寸、视口、拖动坐标和文字，保留系统 DPI 与窗口逻辑尺寸。首页、导航、管理器、设置、表单、终端、侧栏、拓扑和文件区已接入。连接管理行高及目录宽度使用字号增量。代码字体测量与绘制共用回退列表。
- GPUI 122 通过，2 忽略。新增模拟 125% DPI 下 150% 界面缩放与字号组合、200% 封顶和字号独立变化，几何允许一个物理像素取整误差。其余组件尺寸增量、组件库内部尺寸、缩放极值溢出、真实显示与不同平台字体尚待对照。

### 2026-12-29 远程桌面设置与音量

- 公共 ToggleSwitch 按 32×18、12px 滑块、14px 位移与 150ms ease-out 实现，保留 GPUI 的空格及回车合成点击，支持无障碍状态。设置浮层使用只读、Retina 和按键映射开关，并复用下拉选择刷新上限、远端缩放、画质。
- 复用显示设置服务。缩放按当前连接代次等待最多 5 秒，未确认时显示重连提示。旧会话调整分辨率或缩放及画质切换按原版触发重连。音量改用 GPUI Slider，支持百分比、静音恢复和键盘步进。
- GPUI 125 通过 2 忽略。后端 1180 通过 2 忽略，全特性 Clippy 通过。仍需核对弹层焦点、忙碌态、动态分辨率、跨代次更新、音频设备与实机 RDP。GPUI 未声明 WebCodecs H.264 解码支持，保存画质选项不等于已验证解码效果。

### 2026-12-29 共享文件夹浮层

复用 140px 限高滚动、开关、图标按钮和确认弹窗。打开时按连接读取配置，锁定和切换标签清空菜单缓存，修改后通知原生会话。分离本地保存与服务端接受、等待、拒绝码、不可用及未确认。GPUI 127 通过、2 忽略，覆盖旧确认失效、拒绝码补零和菜单缓存。未连接真实主机或共享本机目录。

### 2026-12-29 管理器与后台会话

统一连接、命令、代理、密钥和后台会话的排序选择器、列头箭头和持久化入口。后台会话复用原有会话动作，补齐七列、连接状态优先级、筛选、行激活、状态点及 ID。脱敏时不以原始主机和用户名匹配。代理按协议及更新时间默认排序，支持手动排序并保留筛选隐藏行位置。GPUI 129 通过、2 忽略，验证键盘排序、44px 行、屏蔽字段和移动算法。窄布局手动拖动、系统区域排序差异、旧 WebView 存储兼容待核。

### 2026-12-29 拓扑详情与手动连线

- 按 NodeIdentitySettings 与 NodeMemo 分开处理即时名称、恢复原名、五行备忘和 Ctrl/Cmd+Enter 保存。共用 32px 高、最小宽度 72px 的面板按钮，按中文与 DPI 选择字号。
- 新增手动连线独立详情和编辑草稿，20px 命中带、可聚焦中点、虚线、方向箭头、标签、Esc 取消选中和确认移除。绘制配置路由在手动线下层。仍需对照复杂交叉线、悬停与焦点高亮、文字描边、状态色和窄面板。
- GPUI 131 通过 2 忽略，覆盖恢复原名、保存冲突、连线命中、点选、保存与字段保留。未执行原生窗口验收。

### 2026-12-29 标签顺序、菜单和状态

- 标签支持拖动排序、滚轮横向滚动、中键关闭、按可见分组编号和滚动。当前标签关闭优先向右再向左找邻居。服务器管理下最后一个活跃的普通主机会话按原版隐藏至后台，排除远程桌面、临时 SSH 和仍有同主机根标签的情况。
- 标签右键菜单复用会话操作、日志导出和确认弹窗。批量关闭按列表快照校验，保留监控页时保护关联主机。标签、主机树、仪表盘、拓扑共用状态点和发光参数。按皮肤区分浅色高度与激活色。
- GPUI 135 通过、2 忽略，模拟拖动和重复首页、分组邻居、隐藏条件、批量确认过期和重连资格。尚未验证真实连接、并发关闭、跨重启顺序、原生窗口焦点和平台菜单。

### 2026-12-29 草稿交接基线

独立传输标签按原版只创建一次，跟随首次来源主机分组，关闭清理双栏状态。后台完成事件标记目录待刷新。GPUI 单测 136 通过、2 忽略，包含标签单例、分组和关闭检查。并发完成事件和真实传输待验证。上方矩阵为分批记录，后续增量见各节，全部仍在源码阶段。对照基线为 9d94149c，尚未整合 main 后续文件图标主题。

### 2026-12-29 主线公共确认框

按 confirm-action-dialog.css 和 foundations.css 复核页脚。ui/confirm.rs 共用面板按钮，最小宽度 68、高度 32、间距 10、水平内边距 14，补页脚分隔线、窄屏按钮纵排和双层阴影。保留 AlertDialog 的事件、焦点和关闭处理。模拟窗口用完整按键验证普通确认框初始 Enter 取消，GPUI 137 通过、2 忽略。窄屏卡片尺寸、动效、真实键盘及跨平台视觉未验收。协作者五组业务文件未修改。

主线 6 个确认入口已接入 `.in_window(w)`，在 640 设计像素及以下使用 360 宽、16 圆角、20 上侧与左右内边距。协作者可在业务确认框构建回调中传入窗口复用同一方法。断点单测通过，GPUI 共 138 通过、2 忽略，fmt 和 Clippy 通过。协作者入口接线及实际窄屏布局仍待验收。

### 2026-12-29 主线传输中心与会话底栏

- 对照 transfer-scope、transfer-history、transfer-center、transfer-popover、transfer-bar 和 session.css。library/transfers 按会话与配置过滤、识别复制来源和已关闭标签，独立传输页显示全部。历史限制 200，保留未完成、可恢复与待清理项。先筛选再按时间取 24 条。状态和方向复用公共 Segments，补 25 和 18 高度选项，列表复用滚动条。
- 新任务自动展开、切换范围关闭。补进度、方向、大小、时间、路径和消息。操作按任务去重，调用前复核当前任务，待清理断点走强制丢弃二次确认。session/transfer_strip 增加来源标识、外部会话隐藏入口、跳板名称和共享状态点。仅解析本地配置，不建立连接。
- GPUI 模拟测试 144 通过、2 忽略，含同配置多标签隔离、孤立任务、历史保留、传输页全部任务、浮层原地切换和跳板冲突。fmt、Clippy 通过。独立双栏原有队列入口仍并存，需与协作者统一。真实传输、后台切换、清理失败、浮层遮挡和窄屏仍未实测。未修改业务分支独占文件。

### 2026-12-29 Windows 公共字体回归

用户截图反馈文本发虚、连接名称中文异常。主线移除强制 Grayscale，交给 DirectWrite 按系统设置和窗口透明度选择。GPUI 0.3 Windows 的 generate_font_fallbacks 只查系统集合，内置 HarmonyOS Sans 的 cmap 不含抽查的常用汉字，SC 版本同时覆盖中英文。默认及显式 HarmonyOS Sans 在 Windows 使用内置 SC 主字体，保留自选字体并加微软雅黑回退。GPUI 145 通过、2 忽略，fmt、Clippy 通过。未实机确认文字边缘或连接名称，未读写用户连接数据。协作者负责的表单、设置、AI 布局未修改。

### 2026-12-29 主线公共按钮与窗口控制

- 同步主按钮常态、悬停、按下和前景色。Windows 标题栏把拖动区与关闭按钮分开，悬停使用原版 danger-surface 和 danger-text，保留忙碌及未保存文档保护。模拟窗口覆盖点击关闭，原生命中和退出仍待第二阶段验证。
- 原版首页切到设置包含 420ms 入场。设置页的开关、布局、预览裁剪与图标边缘由协作者处理。
- 密钥管理接入分组、排序、拖放、重命名及上下文菜单，删除分组保留密钥。模拟测试覆盖分组元数据和重命名。
- 补齐默认、次要及危险按钮的独立主题色，保留 FileTerm 浅色次要按钮底色。模拟测试覆盖三套主题连续切换及自定义错误色对关闭键悬停底色的影响。

### 2026-12-29 主窗口关闭与托盘

- 标题栏、系统关闭请求和窗口菜单共用关闭确认，文件菜单退出与退出快捷键只显示退出确认。按原版检查 connecting 和 connected 标签，提示连接中断风险。保留未保存文档与忙碌窗口保护，托盘强制退出同样保留该保护。
- Windows 复用 tray-icon 0.27.0，按应用语言和图标更新。成功创建后才提供托盘隐藏操作，记录并恢复原来可见的子窗口。锁定时禁止托盘打开管理器。macOS 无活动连接时关闭走应用隐藏。Linux 托盘及 macOS 菜单栏集成待补。
- 模拟测试覆盖关闭、取消、再次确认及托盘图标加载。第二阶段需核验实际系统关闭、窗口最小化后恢复、托盘菜单、锁定状态、活动连接和未保存编辑器。

### 2026-12-29 主窗口尺寸恢复

- 读取原版 window-state.json 的 width、height 和 maximized。仅 rememberWindowSize 开启时恢复，默认 1280 × 820，最小尺寸按 1150 × 790 与可用工作区取小值。按原版预留横向 24、纵向 48 逻辑像素，居中打开。
- 变更后延迟 300ms 原子写入，关闭请求时立即保存。跳过隐藏、全屏、无效尺寸及非主窗口。第二阶段核对多显示器、混合 DPI、最大化还原及各平台最小化事件。
- 小屏适配、异常尺寸、开关和文件往返测试通过。首轮字体测试删除临时目录返回 Windows 145，未修改字体实现，整套重跑通过。

### 2026-12-29 主线标签恢复与会话侧栏

- 静态对照 use-workspace-tabs.ts、workspace-tabs-utils.ts、workspace-tabs-context-actions.ts。通过原有 UI 状态命令读写 main.tab-ui。普通首页按唯一编号恢复，文件传输页去重，按 tabOrder 排列并恢复选中项。无有效会话时丢弃历史会话及其监控页，不根据旧 ID 建立连接。
- 会话侧栏按标签保存显式折叠状态，默认值按协议、配置和偏好计算。协作者的 session/sidebar.rs 继续使用 sidebar_collapsed 字段，未改动其模块。待集成时核对主机切换、传输来源路径和后台会话恢复。
- 隔离测试覆盖同名标签重排、关闭与新增、过期会话、选中传输页、切换 SSH 与 RDP 后折叠状态和存储记录。尚未实机验证。

### 2026-12-29 主线启动检查与更新入口

- 静态核对原版 runtime.rs、SidebarUpdateHint 和 services/updates.rs。启动一秒后根据 autoCheckUpdates 和当前状态决定是否调用共享更新服务，通道与并发由后端处理。主窗口监听 app:update-status，事件积压后重新读取状态。普通和服务器管理侧栏均提供发布页提示、失败重试及折叠图标，便携版先确认保留配置。
- GPUI 当前构建未启用 Tauri desktop 更新插件，实际走 release-page。应用内签名安装、下载进度与重启路径尚未实现。协作者负责 settings/services.rs 的手动检查与说明文案，集成时可调用 Workspace::check_updates 并读取 update_status。
- 隔离测试使用模拟事件，不发起真实联网检查或打开发布页。第二阶段核验启动偏好、通道切换、错误重试和便携版提示。

### 2026-12-29 主线工作区状态提示

- 静态对照 AppMainWorkspace、use-app-resize、uploadFailureBanner 和 use-workspace-ipc-sync。首页与会话内容区使用顶部状态条，复用警告背景、文字和边框语义。错误优先显示，15 秒后收起，支持手动关闭。
- 传输事件按任务 ID、状态、时间和消息去重，区分目标已更新、禁止删除模式、权限不足及提权失败。锁屏不展示传输详情。JumpServer 资产菜单通知按活动标签及监控不可用原因显示，恢复后重置。
- 模拟测试覆盖计时替换、重复事件、锁屏、错误分类与路由变化。协作者的文件视图和监控页面未改动。待集成核对实际事件顺序、长文本换行、分屏和浮层遮挡。

### 2026-12-29 主线服务器管理失败标签

- 静态对照 use-workspace-tabs.ts 与 workspace-tabs-utils.ts。仅服务器管理模式自动清理未显示的失败标签，排除后台、外部来源、分屏、仍在线和自动重连中的会话。按标签与会话版本去重。锁屏或正在打开连接时不启动清理。
- 共享命令 app_close_failed_tab 在重连使用的标签锁内复查运行状态与实时会话版本，成功取得该标签后复用现有关闭流程。暂停传输失败且会话尚在时恢复原位。关闭成功才显示错误详情，使用最后一行非空终端失败消息。
- 已用隔离工作区验证旧版本、重连、重复通知和成功移除的路径。实际网络断开、快速切换、重连与传输暂停仍待第二阶段。协作者模块未修改。

### 2026-12-29 主线锁屏

- 静态核对 SessionLockScreen 与 security.css。补齐 340px 卡片、盾牌、42px 密码栏、内嵌提交按钮、局部错误、错误摇动和减少动态效果支持。网格按 42px 绘制，背景光晕用 GPUI 阴影近似，待实机对照。
- 后台调用已有验证命令，成功后读取连接库，数据有效才解除锁定。禁止重复提交，输入变化清除提示。锁定期间隔离工作区快捷键，保留主窗口退出确认。解锁后按交互请求、活动会话或主页恢复焦点。
- 模拟测试覆盖卡片和输入栏尺寸、初始焦点、空输入提示、修改后清错、快捷键隔离、测试工作区密码验证与连接恢复。未改协作者设置模块。待集成验证独立窗口、系统输入法、多平台焦点与屏幕缩放。

### 2026-12-29 标签侧栏与专注模式

- 主线已对照 use-workspace-sidebar-width、use-app-resize 和 app-main-workspace。普通首页与会话的宽度、专注模式按稳定标签 ID 保留，关闭清理，不写入 main.tab-ui。服务器管理的主机栏单独共享宽度。普通首页专注保留 44px 导航，退出重置当前标签的宽度。拖拽在默认宽度两侧 10px 内吸附。
- 模拟覆盖窄窗限宽、重排切换、主机栏与资源栏独立恢复。原有窄窗用例按 190px 导航加 440px 内容区调整。实机拖拽、缩放及右停靠布局待第二阶段验证。
- 待协作者集成。settings.rs 在专注或折叠时按 0px 扣减侧栏，窄窗切换专注后需核对 715px 和 565px 断点，按实际 44px 导航或 host_width() 扣减。未改协作者文件。未发现业务计划或目标为迁移分支的子 PR。

### 2026-12-29 会话文件面板比例

- 主线 session/layout 已对照 use-app-shell-state、use-app-workspace、session-workspace 和 file-panel-snap。沿用 ui.file-panel-preferences.v1 的 profileId 条目，比例使用百分数并保留两位小数，0 表示折叠。兼容布尔吸附标志和四个命名目标。读取失败禁止回写。开关关闭后不写入，重新启用时恢复已保存配置。
- 拖拽结束提交，单击不写，切换会话取消拖拽。同配置的其他会话重新读取缓存。模拟测试检查旧格式、吸附目标、拖拽提交、最小高度和关闭记忆后的存储结果。
- 协作者负责文件表格列宽和监控侧栏实际吸附点。待集成验证设置页切换、相同连接多标签、极窄窗口、跨重启和缩放。未运行真实客户端。

### 2026-12-29 终端字号与滚轮

- 主线已核对 terminal-font-size-store、terminal-lifecycle-core、terminal-lifecycle-interactions 和 split-pane-layout。按 profileId 共享 ui.terminal-font-sizes.v1，默认 12，取整限制 8 至 28。分屏子会话缺少配置时沿用可见根标签。渲染不读取磁盘，连续调节在后台串行合并写入。底层读取失败时只修改内存，避免覆盖未读出的记录。
- 终端普通滚动和字号累积值分离，缩放每行按 4 像素计算，单次事件最多一级，阈值 12 像素。模拟测试覆盖锁定、重置、异常值、根标签回退、余量隔离、连续写入及重新读取。
- 未改协作者模块。第二阶段验证真实 Windows 滚轮、macOS 触控板、Linux 行滚动、混合 DPI、多终端同步及快速退出时的最后一次写入。

### 2026-12-29 终端命令历史

- 主线 session/dock 对照 terminal-dock.tsx、session.css 和 i18n。按过滤结果上下循环选行、左右循环选词，Enter 或点击词追加到草稿，输入法组字期间不截获确认键。行单击选择，双击或播放按钮沿用现有发送路径，复制按钮回填整条。离线点击历史发送不会触发重连。
- 恢复时间、悬停操作、单条删除、清空及选中项滚动。成功写入后同步同配置的其他面板，避免另一面板保存旧列表时恢复已删除项。配置 ID 缺失时回退标签数据，配置改变时重新加载。
- 模拟窗口使用本地夹具验证中英文选词及草稿内容、删除和清空。未连接服务器，未发送历史命令。第二阶段需实机核验悬停、输入法、双击和长命令布局。协作者命令管理模块未改。

### 2026-12-29 终端与命令栏焦点切换

- 主线对照 terminal-modifier-tap.ts 和 terminal-dock.tsx。将按键捕获移到终端与命令栏共用容器，按同一 Control 或 Meta 键两次独立释放、间隔小于 400ms 切换焦点。普通按键及组合键中断计数，在全局快捷键消费事件前处理。
- 历史打开期间，双击修饰键在搜索和终端间切换，Esc 关闭历史并恢复终端焦点。命令栏未聚焦且历史未打开时不拦截终端的 Enter 和 Esc。模拟窗口与时间边界测试覆盖焦点往返、组合键和历史退出。真实键盘、系统保留组合键及输入法待第二阶段。
- 协作者 settings/fonts.rs 的测试清理临时目录偶发 Windows 145，已记录，未修改。当前未发现协作者业务计划或目标为迁移分支的子 PR。

### 2026-12-29 终端重连与断线反馈

- 主线对照 terminal-dock、session-workspace、local-terminal-workspace 与 terminal-lifecycle-input/core/output。终端和命令栏的回车重连遵循 enter 或 auto，本地退出后支持回车重启。显式连接按钮独立于回车偏好。分屏分别拦截重复请求，不随激活标签改变重连目标。命令栏保留草稿并在空白时提供 1200ms 重连提示。
- terminal:state 同步标签列表及分屏快照，断线退出备用屏，显示关闭信息和适用的重连提示，重复错误不叠加提示。恢复连接后重新上报尺寸。
- 隔离测试使用本地快照、模拟事件和时钟，不调用重连服务。原生 Shell 重启、真实连接失败与恢复、断线期间分屏切换待第二阶段实机验证。未修改协作者模块，未发现业务子 PR。

### 2026-12-29 终端查找

- 主线对照 terminal-find-bar、terminal-view-actions、use-terminal-view 和 session.css。补齐大小写、正则、查找提交、前后跳转、空计数隐藏及 350ms 未命中提示。关闭时清理查询、选区并恢复终端焦点，保留本分屏搜索选项。输入法组字期间不接管 Enter 和 Esc。
- 匹配逻辑合并终端自动折行并保留硬换行边界，按 UTF-8 字节映射宽字符所在网格。高亮包含起点位于视口上方的跨行结果。沿用 2000 项限制，跳过零长度匹配。
- 复用现有 Rust regex，暂不支持 JavaScript 的前后查找与反向引用。待集成验证长滚动缓冲区性能、持续输出下的结果更新、窄分屏与不同系统输入法。未改协作者模块。

### 2026-12-29 终端输出后的查找刷新

- 主线对照本地 @xterm/addon-search 的 SearchAddon._updateMatches。终端解析输出、网格尺寸变化后标记查找结果失效，可见分屏在最后一次变化后 200ms 刷新。查询变化或关闭时取消旧任务，刷新按分屏 ID 定位，无需切换焦点或滚动到结果。未显示的分屏恢复渲染时再调度。
- 隔离窗口和虚拟时钟测试连续两次输出、合并刷新、两处新增命中及滚动位置保持。实机长日志开销和持续不断输出时的延迟待第二阶段核验。未修改协作者模块。

### 2026-12-29 终端字体测量与跨行查找边框

- 主线对照 ui-zoom、terminal-lifecycle-core 和 font-metrics。界面缩放仅改变终端外围布局，字号独立。网格测量和字形绘制共用字体，移除 Windows 下仅绘制时应用的 Consolas 额外放大与纵向偏移。Windows 等宽字体回退增加系统微软雅黑。
- 查找命中的首列可能大于末列，改为每个可见行单独裁剪和绘制边框，避免列号相减下溢。模拟覆盖首行在视口外、末行不足整行、空交集和三种 DPI 下的三档界面缩放。
- 静态与模拟检查不能证明实际清晰度。第二阶段核对 Windows DirectWrite、中文宽字符、光标基线、导入字体粗体及不同显示器。未修改协作者模块。

### 2026-12-29 导入字体粗体字重

- 主线对照 imported-fonts.ts 和 font-metrics.ts。复用共享字体服务读取的家族和字重，按运行时保存每个家族不低于 600 且最接近 700 的候选，相同距离保留索引中第一项。无候选时使用 700。终端只将该字重用于粗体片段，常规网格宽度仍按终端基础字重计算。
- Rust 单测覆盖常规字重、距离相同、非整百和精确匹配。使用已有索引元数据，不解析可变字体的额外轴。待第二阶段验证原生字体加载、同家族增删、可变字体实际字形与粗体中文。未修改协作者的设置模块。

### 2026-12-29 关闭确认与子窗口保护

- 主线对照 use-app-resize 和 app-modal-portals。关闭时从完整快照检查连接中及已连接的标签，覆盖后台会话和非根分屏。重复关闭请求不叠加弹窗。
- GPUI 独立窗口存在忙碌或未保存文档时，确认框说明原因并提供查看窗口操作。锁定时仅提示返回解锁，不展示文件名。即使弹窗期间保存结束，查看操作也不会变成退出。
- 模拟窗口覆盖隐藏标签、重复请求、取消和未保存文档保护。第二阶段核验原生标题栏、锁定态及托盘窗口激活。协作者文件编辑器未改。

### 主线 · 独立窗口定位

- 静态对照 lib/windows.rs 和 lib/platform.rs。独立管理器新开窗口时按主窗口位置与可用工作区计算，主窗口不可用时沿用发起窗口。模拟测试区分两个不同尺寸窗口，验证结果与主窗口直接打开一致。
- 协作者模块未改。待集成核对 editor.rs 已有连接表单时再次打开不同目标只激活旧窗口，与原版按目标导航存在差异。主线仍需核对复用窗口重新居中。多屏、混合 DPI 和原生恢复实机未验。

### 主线 · Windows 复用窗口

- 静态对照 center_child_window_position 与 GPUI Windows activate。通过 open_child 再次打开管理器、通用表单和同一文档时，先恢复最小化窗口，读取主窗口与工作区物理坐标，移动后激活。保留窗口尺寸，跳过全屏和最大化。主窗口最小化或无原生句柄时仅激活。
- 协作者 editor.rs 中连接表单的独立激活路径待集成。macOS、X11 复用定位仍待处理，Wayland 遵循原版不强制定位。原生恢复、跨屏 DPI 变化及事件重入待第二阶段实机核验。

### 主线 · Windows 托盘与关闭确认

- 静态对照 lib/runtime.rs 和 lib/windows.rs。托盘左键仅在主窗口可见且聚焦时隐藏，其他状态恢复。菜单显示操作始终恢复。多次隐藏保留之前隐藏的子窗口记录，恢复后清空。
- 请求退出或在隐藏、最小化时请求关闭，先恢复主窗口及随主窗口隐藏的子窗口，再检查已有弹窗。托盘安装失败时仍可恢复原生最小化窗口。
- 隔离测试覆盖四种窗口状态的点击及关闭决策。协作者模块未改，待集成后实机验证系统托盘焦点切换、子窗口恢复及任务栏关闭。

### 主线 · 托盘独立管理器

- 对照 lib/runtime.rs 与 lib/menu.rs，恢复显示主窗口菜单项下的分隔线。Windows 托盘打开连接或命令管理器时只唤起目标窗口，从隐藏列表移除该窗口，保留其他窗口的隐藏状态。锁定时返回主窗口解锁，独立连接管理器发起连接时恢复工作区。
- 隔离检查覆盖两个菜单项的锁定与解锁分发。协作者页面未改，当前未发现目标分支子 PR。待集成后实测隐藏窗口复用、焦点及从独立管理器打开连接。

### 主线 · 锁定子窗口返回入口

- 对照 use-session-security 的 pointerdown，改为捕获所有鼠标按键活动。仅主窗口渲染时计算导航和会话侧栏尺寸，避免独立窗口改写主窗口布局。
- 保留 GPUI 子窗口锁定遮挡，增加返回主窗口解锁按钮。Windows 复用托盘恢复，主窗口已有弹窗时不抢密码焦点。双窗口模拟验证点击后仍锁定并聚焦主窗口密码框。
- 协作者页面未改。待集成实测隐藏时自动锁定、原生焦点和多窗口缩放，当前模拟测试未覆盖托盘原生调用。

### 主线 · 锁定期间关闭子窗口

- 锁定时通用子窗口和连接编辑器的原生关闭请求转回主窗口，不丢弃内容。与返回解锁按钮共用延后激活逻辑，待当前窗口事件结束再检查是否仍锁定，避免嵌套窗口更新丢失焦点。
- 隔离模拟覆盖文档修改、打开丢弃确认、锁定撤销弹窗、重复关闭保留文档、密码框焦点及窗口数量。协作者编辑器内容未改。待集成后实测原生关闭回调和隐藏主窗口恢复。

### 主线 · 独立编辑器和主窗口输入

- 独立连接编辑器完成创建后恢复主窗口导航、终端输入和会话焦点。内嵌编辑器、打开中、锁定和连接提示仍保护输入。子窗口按键不触发主窗口录制、标签快捷键和命令栏双击修饰键状态更新。
- 对照 profile_commands.rs 中的 connection-test- 前缀。普通会话提示归主窗口，连接测试优先归编辑器。已有队列沿用首项窗口，确保渲染、输入订阅和解锁后焦点一致。
- 模拟双窗口测试覆盖新建标签按键隔离、编辑器保留、请求来源和排队归属。协作者表单未改，当前未发现目标分支子 PR。待集成后实测并发连接提示、输入法和终端焦点。

### 主线 · 连接提示队列焦点

- 将 interaction.rs 的流程结束和队列移除逻辑移到 interaction/queue.rs。锁定期间队首结束仍向后传递原焦点，禁止新队列保存解锁密码框焦点。无原焦点时按当前窗口回到编辑器、会话或工作区。
- 模拟测试使用虚构流程，覆盖锁定期间换队首、清空后重新入队、模拟解锁后恢复工作区。通过流程结束调用验证共享移除逻辑，未实际等待网络超时。协作者代码未改，待集成验证实机焦点和并发事件。

### 主线 · 离线字体清单

- 构建脚本从 renderer/styles/text-fonts.css 生成 GPUI 字体列表，校验每个声明对应一个本地 TTF。当前由 13 个增至 59 个，包含 Cascadia Code 斜体、Inter 多字重与斜体、Outfit、Geist、Hanken Grotesk。原始资源由 41,267,276 增至 48,321,800 字节，启动成本和打包体积待测。
- 静态读取两套中文字库的 Unicode cmap，GPUI Rust 源码中 711 个不同的基本区汉字均有映射。此结论不覆盖用户数据、实际字形选择或渲染清晰度。协作者页面未改，待集成后核对 Windows 实际回退、混合 DPI、中文输入与保存重开。

### 主线 · 中文存储和终端预编辑

- 使用隔离目录创建 Telnet 配置，保存含中文、拉丁字母及扩展汉字的名称，销毁 Store 后用 GPUI runtime 重开并逐字比对。验证的是存储路径，未复现截图的输入框乱码。协作者 editor 模块未改。
- 终端预编辑按 UTF-16 范围局部更新，记录选区并在取消时清除，失焦或锁定时不返回标记范围。模拟覆盖代理对后替换、非法截断、提交前不发送和提交后单次写入。
- 待集成后实测 Windows 中文输入法、候选框、连接名称编辑及原生字形回退。

### 主线 · 终端预编辑选区及候选框

- 静态核对 GPUI Windows events.rs 请求的 UTF-16 选区。输入法候选框和预编辑绘制按同一终端字体、字重和实际字形位置计算，空间不足时向左调整显示，限制在当前分屏文字区域，保留滚动条空间。
- 隔离测试覆盖预编辑首尾位置及窄窗口边界。协作者页面未改。待集成后实测 Windows 中文输入法候选框、宽字符、长拼音与多屏缩放。

### 主线 · 终端预编辑归属

- 记录预编辑开始的分屏标识和可用会话版本，提交前比对当前目标，目标不一致时丢弃迟到的结果。取消和锁定清空原分屏预编辑及选区。
- 扩展已有模拟测试，覆盖分屏切换后提交和取消、相同分屏版本变化、锁定时清除。没有版本的会话仅按分屏标识判断。协作者模块未改，当前无目标分支子 PR。待集成后实测 Windows 输入法取消事件顺序、切换标签及重连。

### 主线 · 网络设备和串口多行粘贴

- 对照 use-network-device-paste.ts、terminal-view.tsx 和 use-terminal-view.ts。剪贴板及选区粘贴统一经过设备判断，串口和网络设备 SSH 的多行输入先确认，保留每个原始行尾。直接发送沿用括号粘贴，逐行模式等待写入回执且间隔至少 250 ms。
- SSH 默认等待提示符，串口默认关闭。等待模式检查初始提示符、100 ms 稳定窗口、10 秒超时、分页、交互问题、错误和输出缺口。按键、锁定、切换分屏及标签、会话版本变化或串口传输启动会停止后续行。已提交的当前行不能撤回。
- 隔离测试覆盖换行、异常优先、取消、直接发送、版本变化阻断、切到本地页面取消任务。未向设备发送数据，实际回执时序、对话框视觉和设备输出兼容性待第二阶段实测。协作者模块未改。

### 主线 · 逐行粘贴写入顺序

- 逐行粘贴和键盘共用有界终端输入队列。逐行请求携带一次性回执，写入成功才开始间隔计时。队列不可用或写入失败时停止，取消后工作线程跳过仍在排队的行。已开始写入的行无法撤回。
- 模拟窗口验证无提示符时按回车保留确认框且不写入。模拟时钟和内存通道验证先前按键排在首行之前、无回执不继续、回执后 249 ms 不发送及 250 ms 继续、切走时撤销等待。协作者代码未改，真实串口和网络设备的回执与中断时序待集成实测。

### 主线 · 终端右键菜单选区

- 对照 terminal-lifecycle-interactions.ts 和 terminal-context-menu.tsx，打开菜单时读取选区，粘贴选中文字使用打开时的文本并经过统一粘贴路径。菜单操作检查活动分屏及可用会话版本，拒绝重连前的旧菜单。
- 模拟测试检查选区清除后快照仍保留、非目标分屏和版本变化被拒绝。协作者 settings/fonts.rs 测试临时目录清理首次出现 Windows 145，单独与全套重跑通过，未修改该模块。待集成后实测菜单打开期间滚屏和重连。

### 主线 · Vim 可视选区复制

- 对照 terminal-vim-selection.ts、terminal-lifecycle-interactions.ts 和 terminal-view-actions.ts，同步 84 个本地化模式标签。鼠标协议开启且可视模式标记匹配时，显式复制可读取光标附近连续高亮行或单字符。常规选区优先，自动复制和粘贴选中文字仅使用终端自身选区。
- vt100 夹具覆盖中文宽字符、块选、行选、单字符、独立高亮面板和插入模式。模拟工作区确认复制可用、选区粘贴禁用及剪贴板内容。协作者代码未改，真实 Vim 主题、不同语言状态栏及滚屏仍待集成核验。

### 主线 · 终端历史淘汰与选区

- 对照 xterm SelectionModel.handleTrim，使用 vt100 的 on_scroll 统计普通和备用屏幕淘汰行。同步移动选区两端，部分淘汰从剩余首行开始，全部淘汰清除选区。同步移动搜索命中并移除失效项，切换备用屏时清空旧高亮。
- 隔离测试覆盖满容量下的反向选区、连续输出、清空历史保留可见选区和搜索刷新前清除旧命中。协作者模块未改，目标分支当前没有子 PR。待集成后实测高吞吐滚屏与拖选。

### 主线 · 终端越界拖选

- 对照 xterm SelectionService 的拖动计时和速度曲线。鼠标越过内容上下沿时按距离每 50 ms 滚动 1–15 行，端点延伸到视口首列或末列。拖选期间在窗口捕获阶段接收终端区域外的移动，计时器检查起始分屏和焦点，松手释放任务。
- 单测覆盖上下边缘和速度上限。模拟窗口验证上方越界拖选 50 ms 后滚动 15 行，松手再等 100 ms 不再移动。协作者模块未改，待集成后核验原生窗口外捕获与混合 DPI 拖动。

### 主线 · 终端跨行选取

- 按 xterm 默认单词分隔符处理双击，三击按逻辑行向前后扩展，读取历史后恢复原视口。覆盖含中文与等号的跨页文本，保留显式换行。
- GPUI 单独使用 vendor/vt100，来源为 crates.io vt100 0.18.1（上游 fb0f54ec7222f4805f33cd3ca530229e0a0fe6ad，保留 MIT 许可）。升级时复核 screen.rs 的双宽自动折行和 row.rs 的历史行裁剪。仅剩一列时在解析阶段标记软换行，历史回读保留填充格，搜索与选词跳过该空格，显式空格和 CRLF 仍然分隔。回归样本为五列「x 中文a=b! z」及显式换行对照。
- 双击、三击后拖动分别按词和逻辑行扩展。反向拖动保留起始选区，历史淘汰同步平移起始位置，越界滚动保留选择粒度。单测覆盖中文词左右反转、回到原词和上下选行。GPUI 199 通过，2 忽略。

### 主线 · 已打开终端的回滚容量

- 对照 terminal-lifecycle-core.ts 的交互偏好订阅。保存设置后更新全部现有分屏，vendor/vt100 的 Screen 和 Grid 新增 set_scrollback_capacity，调整普通缓冲区容量并返回淘汰行数。保留当前屏幕和剩余历史，约束滚动偏移，复用选区与搜索位置修正。备用屏幕不启用回滚。
- 内存测试覆盖历史缩减、归零、备用屏幕中恢复无限容量和后续输出。GPUI 202 通过、2 忽略。设置页未改，第二阶段验证多分屏操作。

### 主线 · 终端选中复制

- 对照 terminal-lifecycle-interactions.ts，在左键按下时记录选中复制偏好，仅在匹配的左键释放且窗口活跃、终端仍有焦点时复制。中键上报支持区域外释放，松开其他按键不会提前结束拖选。
- 模拟窗口覆盖按下后变更偏好、中键先释放、终端失焦与剪贴板保留。GPUI 203 通过，2 忽略。原生多键鼠标事件待第二阶段验证。

### 主线 · 公共下拉框交互状态

- ui/select.rs 的标准 Dropdown 按原版触发器补齐悬停边框、聚焦底色与亮色外阴影。用外层边框近似 CSS 内阴影，保留紧凑模式、排序表头和直接使用 field 的独立控件。模拟窗口验证打开前后 36 px 高度不变及方向键、回车确认。
- GPUI 首次字体测试清理目录报 Windows 145，全量重跑 204 通过、2 忽略。尚待第二阶段对照原生缩放、焦点可见性与阴影。

### 主线 · 下拉菜单初始焦点与设置测试分歧

- 对照 dropdown-select.tsx 的 focusMenuItem('first')，公共 Dropdown 每次展开后将键盘焦点移至首个可用项，Esc 不提交。禁用期间阻止确认回调，排序表头名称变化时重建显示项。模拟窗口覆盖禁用首项、方向键、Esc 重开、Enter、Home 和 End。
- 跨界待协作者处理。settings/tests.rs 的 settings_tabs_filter_and_persist 第 67、75 行期望 300。workspace-mode-settings-panel.tsx 使用公共 DropdownSelect，packages/core/src/index.ts 选项为 20、30、60、120、300。当前值 120 时打开后 Down Enter 应得到 30，若要继续验证 300 持久化应改用 End Enter。未修改 settings/。全量 203 通过、1 失败、2 忽略。当前未见业务计划或以迁移分支为基线的子 PR。

### 主线 · 自定义主题按钮颜色

- 公共 Palette 支持主按钮、危险按钮和次要按钮的 action 语义覆盖，优先于对应 ref 变量。保留其他状态与明暗主题默认值，浅色次要按钮前景跟随自定义 ink。settings/appearance.rs 的保存主题图标已传入 on_accent，尚未实机确认截图问题。
- 明暗主题覆盖和主题切换测试通过。GPUI 204 通过、2 忽略、1 失败，仍为 settings/tests.rs:67 的下拉焦点预期差异。

### 主线 · Windows 和 Linux 窗口菜单

- 对照 window-menubar.tsx，退出显示可配置的 quit，关闭窗口固定显示 Alt+F4。视图菜单从重新加载开始，分屏仍通过终端上下文菜单和快捷键执行。锁定界面缩放时禁用对应项，终端缩放锁定由终端处理函数拦截。
- 自定义退出键、关闭确认和界面缩放锁定测试通过。GPUI 205 通过、2 忽略、1 失败，仍为 settings/tests.rs:67。未运行原生窗口。

### 主线 · 主窗口重新加载

- 菜单 Reload 先读取 UI 偏好与快捷键，再刷新连接库。读取成功后重新应用主题、语言、字体缩放、回滚容量及快捷键。继续保留现有窗口、会话、表单实例，不重建运行时。其他只刷新连接库的 Store::reload 调用语义不变。
- 模拟窗口覆盖外部写入语言、缩放锁与 F7 后重新加载并保留活动会话。GPUI 206 通过、2 忽略、1 失败，仍为 settings/tests.rs:67。跨界待协作者提供 Settings 搜索框占位符刷新接口，外部变更语言后该私有输入框可能仍显示旧语言。真实多窗口和草稿保留待第二阶段验证。

### 主线 · 子窗口原生标题

- 每个子窗口按渲染状态缓存原生标题。连接编辑器、连接管理和命令管理标题跟随语言，锁屏后子窗口渲染统一显示 FileTerm，解锁后恢复对应标题。保留业务表单传入的标题与文件路径，不重建表单。编辑命令和代理等业务标题仍为打开时的语言。
- 模拟连接编辑器验证中英文切换、锁屏与解锁。首次字体测试临时目录清理报 Windows 145，重跑通过。GPUI 重跑 207 通过、2 忽略、1 失败，仍为 settings/tests.rs:67。待实机验证最小化和隐藏窗口的任务栏刷新时机。

### 主线 · 代理与隧道表单语言同步

- 公共 FormTitle 区分固定标题与双语标题，原生标题和表单标题共用语言选择。代理与隧道表单保留输入实体，随主窗口语言更新选项、标签、凭据占位符及仍然有效的本地校验错误，保留后端原始错误。下拉框读取当前全局调色板。命令和文件编辑器继续传固定标题，未修改协作者模块。
- library/route.rs 从 775 行变为 792 行，选择项与语言更新放在 route/locale.rs。模拟测试覆盖中文草稿、失效连接 ID、两条转发规则及独立窗口语言切换后取消。GPUI 207 通过、2 忽略、1 失败，仍为 settings/tests.rs:67。原生多窗口验证待第二阶段。

### 主线 · 路由保存期间锁屏

- 代理与隧道后台保存成功时关闭对应表单，避免锁屏拦截普通关闭后留下可重复提交的新增草稿。锁屏期间只记录路由类型、ID 和来源草稿版本，解锁后合并列表刷新，并只向版本仍匹配的连接编辑器回填。失败仍保留表单和错误提示。
- 模拟子窗口覆盖锁屏时收到成功回调、关闭已提交表单、锁屏不刷新、解除锁定后只刷新一次。GPUI 208 通过、2 忽略、1 失败，仍为 settings/tests.rs:67。未连接真实代理或隧道。

### 主线 · 锁屏期间的管理列表刷新

- 库请求在锁屏期间返回时丢弃结果，只保留请求对应的页面和原始分页游标。解锁时仅重读仍在查看的页面。锁屏期间发生的列表变更以完整刷新覆盖旧分页请求，旧请求版本失效。代理与隧道保存完成和待重读请求合并刷新，保留连接草稿版本检查。
- 模拟测试覆盖分页延后、完整刷新优先、离开页面丢弃旧请求、保存与重读合并。未触及协作者业务文件，真实窗口切换与并发时序仍需第二阶段验证。

### 主线 · 调用记录分页与错误状态

- 对照 mcp-call-log-page.tsx，限制重复加载，保留每页 60 条。完整刷新成功回到顶部，追加分页保留偏移，空游标隐藏加载更多。加载失败在页内显示持续警报并保留旧记录，重试时清除，区分首次加载与已有空结果的刷新。
- 模拟窗口验证警报与记录共存、分页追加和完整刷新偏移。GPUI 210 通过、2 忽略、1 失败，仍为 settings/tests.rs:67。未读取真实调用记录，原生滚动待第二阶段验证。

### 主线 · 调用详情与复制

- 用公共确认框和分区滚动替换简短摘要，显示本地时间、来源、动作、审批、客户端会话、结果、耗时、退出码、目标、错误、命令和参数元数据。普通模式按原版复制所选记录的格式化 JSON。延续 GPUI 原有地址隐藏范围，隐藏时仅复制白名单字段并明确标为脱敏，确认时再次检查锁屏和隐藏状态。
- 模拟点击记录与确认按钮验证完整及脱敏 JSON、退出码 0 和弹窗关闭。GPUI 211 通过、2 忽略、1 失败，仍为 settings/tests.rs:67。未读取真实日志。原生剪贴板写入接口无错误返回值，写入失败提示及长文本滚动视觉待核。

### 主线 · 调用记录列与状态提示

- 按 mcp-call-log.css 的列宽、间距与内边距给常规和紧凑表格设置 630 与 474 px 下限。补齐时间、动作、审批和结果悬停信息，隐藏地址时结果提示仅显示状态。同步 i18n.ts 英文状态、详情等宽字段和来源徽标边框。旧时间字符串保留原值。
- 模拟测试覆盖未知状态、错误隐藏、时间回退和详情复制。首次字体用例临时目录清理报 Windows 145，重跑 212 通过、2 忽略、1 失败，仍为 settings/tests.rs:67。系统日期区域格式及窄窗口视觉待核。

### 主线 · 后台会话筛选和空状态

- 按原版后台页限制搜索字段，保留隐藏地址时的主机与用户名保护。恢复打开会话图标、筛选占位、空列表提示和 CLI/MCP 说明，移除多余刷新按钮。整行点击和状态排序沿用已有实现。
- 模拟筛选增加名称、来源、主机和状态排除断言。GPUI 212 通过、2 忽略，仍有 settings/tests.rs:67 一项失败。未启动桌面，键盘操作仅核对 GPUI 源码。

### 主线 · 发布页启动与错误反馈

- 将共享浏览器启动器从 desktop 特性中独立出来，Tauri 和 GPUI 复用同一套 URL 校验、异步启动和 Linux 回退。按原生桌面标记区分 GPUI 和纯 Web，纯 Web 仍拒绝系统启动。侧栏和便携版确认后均检查锁定状态，失败显示本地化提示。键盘激活交给 GPUI 行为，避免重复打开。
- 更新相关模拟测试 4 项通过，含 Web 模拟启动失败，未实际打开浏览器。GPUI 213 通过、2 忽略、1 项已有设置页失败。签名下载安装与真实平台启动仍待验证和补齐。

### 主线 · 首页与侧栏外部链接

- 首页文档、侧栏 GitHub 共用启动请求，发布页独立处理。打开期间忽略同组请求，重试清除该组错误。按原版在侧栏底部显示单行错误详情，恢复展开与折叠下的间距。
- Web 模拟依次点击三个入口，检查重试及两个错误并存。GPUI 首轮字体临时目录清理报 Windows 145，重跑通过。最终 213 通过、2 忽略、settings/tests.rs:67 仍失败。未实际启动浏览器。

### 主线 · 首页标题字号与换行

- 欢迎标题和分区标题按实际排版宽度回退为可换行文本。标题与协议标签字距按当前字号缩放，保留 Windows 中文标题的已有校准。
- 模拟 724 px 窗口将英文界面字号从 100% 调到 150% 再调回，验证标题换行、恢复以及与按钮的间隔。GPUI 214 通过、2 忽略，仍有 settings/tests.rs:67 一项失败。字形清晰度及中文实机显示待第二阶段验证。

### 主线 · 调宽时窗口失焦

- 参照 use-app-resize.ts 的 blur 处理，在窗口失焦或收到窗口外松开事件时结束导航、会话分隔条、分屏和侧翼拖动，沿用原有保存条件。导航条收到无左键移动时也清除过期状态，并补齐分隔条角色与本地化名称。
- 模拟导航条拖到 300 px 后窗口失焦，继续移动到 335 px 不再改宽。GPUI 215 通过、2 忽略、settings/tests.rs:67 仍失败。实际跨窗口捕获及会话侧翼保存仍待实机验证。

### 主线 · 上传失败横幅的事件顺序

- 对照 use-workspace-ipc-sync.ts，将通知去重从列表快照独立出来，避免快照先到吞掉首次失败。按任务 ID、状态、更新时间和消息去重，重试和历史清理释放记录，保留旧事件拒绝与锁屏保护。更新任务时复用已定位的行。
- 隔离模拟覆盖快照先到、过期事件、相同失败重试、清理后复用 ID、锁屏及解锁重复事件。GPUI 216 通过、2 忽略、settings/tests.rs:67 仍失败。未发起实际上传。

### 主线 · 快照和传输进度乱序

- 保留快照的任务集合与顺序，同 ID 按更新时间择新，缺失时按创建时间比较，相同时采用后到的状态。快照和增量都执行 200 条历史保留规则，优先保留未完成、可恢复与待清理任务。过期完成事件不再触发目标目录刷新。
- 模拟覆盖旧快照回退、同时间完成、删除与新增。GPUI 217 通过、2 忽略，settings/tests.rs:67 仍失败。未进行真实传输，快照缺失的任务仍依赖后续事件或快照同步。

### 主线 · Windows 文字彩边

- 用户提供的深色设置截图中，“终端字重”和 PowerShell 7 区域的红蓝通道最大差分别为 157、160。GPUI 平台默认会按系统 ClearType 选择子像素绘制。Windows 应用初始化改为 DirectWrite 灰度抗锯齿，覆盖同一应用内的 GPUI 窗口，不修改系统偏好和其他平台。
- 模拟初始化断言通过，GPUI 218 通过、2 忽略、settings/tests.rs:67 仍失败。第二阶段对比原版和新构建的深浅色中文、英文、终端小字号及多个 DPI，检查彩边、对比度和笔画清晰度。

### 主线 · Windows 中文字形栅格化

- 用户对照图的“锁定界面缩放”已无明显红蓝边，笔画过渡仍偏硬。用离线 DirectWrite 探针按 GPUI 的字体集合与单字绘制路径测试随包 HarmonyOS Sans SC，400 和 500 字重准确命中，600 与 700 分别匹配 603 与 706。测试文本为“外观与布局锁定界面缩放”，13 px、500 字重。默认推荐 NATURAL 和启用网格适配。
- 按 100%、125%、150% 测得字形掩码中相邻水平或垂直像素覆盖差大于 215 的次数分别从 630、807、1031 降到 184、274、333。125% 的中间灰度占比从 33% 升到 60%。关闭网格适配没有明显收益。以上是字形掩码测量，不能等同于整页视觉改善比例。
- 在 vendor/gpui_platform_windows 固定上游 0.3.0 及 Apache 许可证。仅随包 HarmonyOS Sans 和 SC 选择灰度且推荐 NATURAL 时改用 NATURAL_SYMMETRIC，保留网格适配、彩色字形和其他字体的策略。原生 DirectWrite 隔离回归覆盖灰度过渡和笔画密度。Cargo 普通依赖树确认补丁生效。实际窗口、终端和深浅色效果待第二阶段验证。

### 主线 · macOS 应用菜单

- 对照 src-tauri/src/lib/menu.rs 注册应用、文件、编辑、视图、窗口菜单，跟随语言和锁定状态，复用 GPUI 编辑动作及主窗口命令。模拟菜单测试覆盖新标签、锁屏、切换英文、缩放选中态和聚焦子窗口关闭。关于面板暂用 GPUI 信息提示，菜单快捷键显示、系统服务和原生焦点待 Mac 实机验证。
- 本批 GPUI cargo check --locked、fmt 和 Clippy 通过。测试 221 通过、2 忽略，settings/tests.rs:67 一项失败。

### 协作者待集成 · 外观与布局对照差异

- 用户原图与当前版对照。settings/appearance.rs、settings/controls.rs 的 pref_select 目前把下拉框固定在右侧 168 px，pref_check 使用普通裸行与方形 Checkbox。参照 renderer/features/settings/settings-modal/panels/interface-display-settings.tsx 和 styles/features/modal-components.css，界面缩放与字号应为上方标签、通栏下拉、下方综合字号和封顶提示。
- overview-preference-list 行间距 10 px，静态卡片使用 14 × 16 px 内边距、1 px 边框、16 px 内容间隔和右侧圆形勾选标记。恢复锁定说明、记住面板比例说明、隐藏连接地址、窗口与应用分区，保留静态卡片的控件点击范围。以上归协作者，未改动 settings 模块。对照图的导航项目差异还需按基线和版本单独核实。

### 主线 · Windows 导航文字和公共下拉框

- 用户最新图保存于 00:03，早于 00:05 的 DirectWrite 源码调整及 00:11 的重新构建。只读采样用户提供的深色截图，同一处「外观与布局」选中标签，90 × 22 像素区域，绿色通道减背景后取 30 至 173，原版 502，旧版 GPUI 304。该区域两张图均未观察到明显红蓝边。无法据此确认新构建的实际观感。
- 用随包 HarmonyOS Sans SC、500 字重、13.5 px、125% 在 DirectWrite 离线测试此标签。双向采样使字形掩码中间灰度占比从 33% 到 60%，相邻覆盖差大于 215 的次数从 361 到 129，总覆盖量从 478.7 到 474.4。扩展回归覆盖 13 和 13.5 px，分别验证 100%、125%、150%。第二阶段仍需检查实际合成、深浅色和缩放。
- 对照 dropdown-select.tsx、dropdown-select.css 和 foundations.css，公共 Dropdown 使用原版箭头资产、次级文字色、标准 16 px 和紧凑 12 px、150 ms 旋转。展开或键盘聚焦显示焦点样式。标准文字默认 13 px，仅非 macOS 中文 1 倍时用 13.5 px。直接使用底层 Select 的表单仍有独立控件差异，设置页布局待协作者集成。
- 模拟点击箭头打开，验证尺寸、垂直居中、右侧 10 px 内边距和键盘选择。GPUI 测试 221 通过、2 忽略，settings/tests.rs:67 仍期望 300，原版首项聚焦后按下方向键实际选择 30。未修改协作者文件。

### 主线 · 窗口按钮和关闭快捷键

- 对照 window-menubar.css、close-button.css 和 shell.css。Windows 控制按钮改为 40 × 28，Linux 使用 20 px 圆形按钮及平台悬停色。构建阶段解析原图标的 1.5 描边变量，单独生成 2.4 描边的窗口关闭图标。Windows 最小化和最大化鼠标动作交给原生标题栏处理，关闭保留客户端确认。
- 对照 workspace-tabs-context-actions.ts 与 app-modal-portals.tsx。普通模式最后一个首页及管理模式首页的关闭快捷键请求关闭窗口，传输与监控标签优先关闭自身，分屏会话才走关闭分屏。连接中、活跃会话和快捷键关闭最后一条连接分别使用原版提示。关闭弹窗初始焦点放在标题，避免 Enter 或空格直接执行操作，保留 Escape 取消。
- 隔离测试覆盖两种首页模式、按钮尺寸和位置、窗口确认与取消、连接状态提示、初始 Enter 和 Escape。GPUI fmt、Clippy、build --locked 通过，测试 223 通过、2 忽略，协作者 settings/tests.rs:67 仍有一项期望 300 实际 30。未修改协作者模块。原生窗口、托盘、Linux 和多 DPI 观感待第二阶段实机验证。

### 主线 · 关闭本地标签后的相邻选择

- 对照 workspace-tabs-context-actions.ts 的 closeHomeTabById、workspace-tabs-utils.ts 和 closeHomeTabs。关闭选中的监控、传输或普通页面时先向右再向左查找，服务器管理模式限制在来源主机组，组为空回概览。删除非选中页保留当前会话。关闭设置页时清空敏感表单状态。
- 模拟连续关闭系统信息和网络、传输标签右侧为另一主机以及保护管理首页通过。fmt 与 Clippy 通过，GPUI 测试 223 通过、2 忽略、2 失败。新增冲突在协作者 session/sidebar/tests.rs:229，系统信息右侧还有进程和网络页时旧断言直接返回终端，原版选中右侧进程页。建议该场景验证进程页和会话仍在，关闭最后一个监控页后再验证终端。另有 settings/tests.rs:67。未修改协作者文件，待集成复查及实机验收。

### 主线 · 标签栏关闭按钮

- 对照 tab-bar.tsx、close-button.tsx 与 close-button.css。标签页使用独立的 12 px 关闭图标、1.8 描边和 18 px 点击范围，保持窗口关闭图标 2.4 描边。复用 120 ms 悬停过渡，危险色前景和背景跟随主题，键盘焦点显示描边，按下时阻止触发标签拖动。
- 模拟验证点击范围、垂直居中及点击关闭。fmt 和 Clippy 通过，GPUI 223 通过、2 忽略。settings/tests.rs:67、session/sidebar/tests.rs:229 两项差异仍待协作者集成，实际悬停与拖动待第二阶段验证。

### 主线 · 标签栏工具按钮

- 对照 tab-bar.tsx、tab-bar.css、app-main-workspace.tsx，设置图标使用原版 settings.svg，工作区放大缩小和 Copilot 开关提示随状态切换，增加按下与展开语义。Copilot 激活背景使用主题 accent-muted，中文锁屏提示对齐原版。
- 主机工具入口按非桌面会话显示，与监控侧栏宽度解耦。隔离测试覆盖放大缩小、Copilot 开关及本地终端无监控侧栏时展开和关闭工具。未改协作者面板内容，实际工具可用性和视觉待第二阶段验证。
- GPUI fmt 和 Clippy 通过。224 通过、2 忽略，settings/tests.rs:67 与 session/sidebar/tests.rs:229 仍失败。

### 主线 · 标签栏品牌区与新建按钮

- use-app-workspace.ts 固定 hasDesktopSystemSidebar 为 false，保留现有隐藏状态。对照 tab-bar.tsx 将品牌区加入原生拖动范围，标签、加号及右侧工具保持独立。新标签页按钮使用原版 16 px 加号、28 px 点击区域、6 px 左间距及悬停颜色过渡。
- 模拟验证中文标签、尺寸、间距、创建与关闭。fmt、Clippy 完成，224 通过、2 忽略，settings/tests.rs:67 和 session/sidebar/tests.rs:229 仍失败。跨平台原生拖动和双击最大化待第二阶段验证。

### 主线 · 标签右键和中键

- 对照 tab-bar.tsx，右键点击非活动标签先选中目标，再让原有菜单接收事件。中键改为完整辅助点击后才关闭，移出标签后释放取消关闭。
- 隔离模拟覆盖右键选择、Escape、按下不关闭、异处释放及原处释放。fmt、Clippy 完成，225 通过、2 忽略，settings/tests.rs:67 和 session/sidebar/tests.rs:229 仍失败。实际鼠标捕获待第二阶段核查。

### 主线 · 批量关闭计数与执行范围

- 对照 workspace-tabs-context-actions.ts 与 app-modal-portals.tsx。批量关闭沿用全部前台标签范围，包括其他主机。保留现有断开保护，管理首页和保留监控页所依赖的会话不计入关闭数量。纯本地标签不再提示断开连接。确认期间工作模式或标签列表变化时拒绝执行。唯一传输页的右键关闭条件跟随原版。
- 扩展隔离测试覆盖两种模式的会话与本地标签清单，fmt 和 Clippy 通过，225 通过、2 忽略，settings/tests.rs:67 与 session/sidebar/tests.rs:229 仍失败。未执行真实会话关闭。

### 主线 · 批量关闭的标签身份和切换

- 对照 closeHomeTabs，将删除本地标签与选中相邻项分开。批量操作先确定保留目标，删除中途不再逐项切换、激活会话或加载页面。复用 HomeIds 的顺序识别同名首页重排，确认时身份变化则不执行。
- 模拟三个同名首页在弹窗期间交换位置，验证旧确认失效。再次确认验证保留目标的布局 ID 和选中位置。fmt 与 Clippy 通过，226 通过、2 忽略，settings/tests.rs:67、session/sidebar/tests.rs:229 仍失败。未操作真实远程会话。

### 主线 · 同名标签的延迟事件

- 标签栏每帧共享一份 TabSnapshot，普通点击、关闭、中键、右键菜单、拖放和批量确认都检查标签序列及 HomeIds。三个首页交换后显示内容仍相同，隔离拖放验证旧快照失效，选中项随移动保留。
- #496 仍为开放草稿，未发现目标分支的子 PR 或协作者计划。fmt 和 Clippy 通过，226 通过、2 忽略，协作者 settings/tests.rs:67 与 session/sidebar/tests.rs:229 仍失败。Windows 中文字形覆盖和灰度启动用例均通过，实机视觉待集成后核验。

### 主线 · 侧栏更新提示初始化

- 对照 SidebarUpdateHint，启动时独立读取本地更新状态，自动联网检查仍受偏好控制。状态读取使用 GPUI 后台执行器，复用事件丢失后的补读逻辑。工具提示保留线路，无障碍名称只读操作标题，支持 Enter 与空格激活。
- 隔离测试预置发布页状态并关闭自动检查，验证提示显示和延迟返回不覆盖新事件。fmt、Clippy 通过，227 通过、2 忽略，协作者设置与监控两项仍失败。未联网检查更新，未进行实机键盘验收。GPUI 构建仍走发布页，签名下载、安装与重启待集成。

### 主线 · 侧栏应用内更新事件

- 对照 SidebarUpdateHint 和对应 CSS，按 updateMode 分发发布页与应用内命令。补齐下载中百分比、禁用交互、重启提示及成功色，复用共享下载和安装命令。保留发布页便携版说明。
- 模拟 in-app 的 available、downloading 62%、downloaded 事件，核对提示及进度期间点击。fmt 和 Clippy 通过，228 通过、2 忽略，settings/tests.rs:67 与 session/sidebar/tests.rs:229 仍失败。
- 待集成。services/updates.rs 的非 desktop 构建只产生 release-page，download.rs 的签名计划依赖 tauri_plugin_updater::Update，安装依赖平台应用句柄及退出协调。此轮仅覆盖 UI 事件与命令接线，未触发真实下载、安装或重启。

### 主线 · 启动存储和便携目录

- 核对版本来源，更新检查与侧栏均通过共享包 package_info 获取 2.3.6-beta.3。对照 lib/runtime.rs，GPUI Store::open 先初始化日志，再调用共享迁移，成功后持久化便携标记。迁移错误阻止继续读取，标记写入失败沿用原版警告。补上 panic hook 及启动和刷新时的诊断偏好。
- 显式 FILETERM_DATA_DIR 保持隔离，不扫描同级历史目录。临时目录模拟历史中文文件夹，验证隔离目录不导入、默认目录只导入一次、删除后重开不恢复。未使用用户数据，便携版改名和真实设备未验。
- GPUI fmt 和 Clippy 通过，229 通过、2 忽略，协作者 settings/tests.rs:67 与 session/sidebar/tests.rs:229 仍失败。签名更新运行时仍待集成。

### 主线 · 独立隧道启动

- 对照 lib/runtime.rs，在主窗口成功创建并订阅事件后进入 Store 的 Tokio 运行时，调用原有 start_configured。共享服务继续筛选显式启用自动启动的独立 SSH 隧道。沿用 tunnels:changed 刷新和 shutdown_session_workers 清理。未增加新的连接策略。
- 空目录模拟 GPUI 启动，收到 tunnels:changed 后关闭工作线程。GPUI fmt、Clippy 通过，首次 settings/fonts.rs:335 临时目录清理报 145，重跑通过。最终 230 通过、2 忽略，协作者设置及监控两项仍失败。后端 1181 通过、2 忽略，严格 Clippy 通过。未使用真实配置或连接外部服务器。
- 启动对照待办。主线需处理 action:approval-request 的主窗口队列及风险确认，ai-copilot 由协作者内联处理。MCP 运行时尚未接入。原版连接弹窗监听 serial:ports-changed，协作者 editor/picker.rs 当前按需加载，待协调主线事件与编辑器刷新接口。

### 主线 · 外部操作审批

- 对照 use-app-shell-state.ts 和 ExternalOperationConfirmation，接收 action:approval-request 的 CLI、MCP 请求，按 ID 去重、顺序展示来源、目标和详情，使用共享 resolve 命令。初始焦点不确认，支持取消、关闭、Esc、风险确认、提交中禁用、失败保留、锁屏清除勾选和按后端超时移除。ai-copilot 继续由协作者内联处理。
- 隔离模拟直接使用共享审批通道，验证无勾选不提交、确认返回 Approved、同 ID 去重、旧回调及勾选不会影响下一条、锁屏不显示且可超时。未运行外部操作。fmt 和 Clippy 通过，232 通过、2 忽略，协作者设置和监控两项仍失败。
- 待集成与实机检查。MCP 监听服务尚未启动，托盘恢复、弹窗视觉、长文本滚动及多窗口焦点未做实机验收。

### 主线 · MCP 与 CLI 启动分流

- 对照 src-tauri/src/main.rs，命令行参数在 Store::open 前交给共享 CLI、MCP stdio 或 Windows 调度诊断入口。主窗口就绪并订阅审批后启动共享本机桥，失败反馈给用户，正常关闭仅在启动成功后清理运行文件。GPUI 的 FILETERM_DATA_DIR 同时用于命令行查找，原有显式运行文件和便携目录优先级保留。
- 隔离测试覆盖帮助分流、临时目录回环监听与清理、同名目录阻止启动。未连接真实客户端。GPUI fmt 和 Clippy 通过，234 通过、2 忽略，协作者设置、监控两项仍失败。后端 1181 通过、2 忽略，严格 Clippy 通过。protocol.rs 单文件 rustfmt 的五处差异已与 HEAD 比对一致，未改动这些既有格式。
- 待集成。真实多进程、同目录多实例覆盖、外部审批和退出行为待实机验证。未发现协作者子 PR 或业务计划。

### 主线 · 同目录多实例的本地运行文件

- 共享 MCP 运行信息改为受限临时文件写完后原子替换。发布与退出使用同一文件锁，WorkspaceState 保存本次发布的内容摘要，退出只删除仍属自己的文件。便携迁移忽略锁及中断遗留的临时文件。
- 隔离双工作区验证老实例退出保留较新文件、当前实例正常清理、内容被替换后不删除。后端 1181 通过、2 忽略，严格 Clippy 通过。五个后端文件单独 rustfmt 输出与 HEAD 比对无新增格式差异。未验证跨进程退出，当前发布者退出不会自动把入口切回旧实例。

### 主线 · 圆形复选框

- 对照 common-controls.css，新增 ui::selection::SelectionControl，使用 GPUI 基础 Checkbox 保留键盘及无障碍语义。普通规格按 14px 外圈、7px 内点、120ms 过渡实现，聚焦环只围绕指示器。接入外部审批、SSH 口令记忆、逐行粘贴、代理与隧道表单。
- 隔离审批测试测量外圈与勾选后的内点，并验证点击提交。GPUI fmt、Clippy 通过，235 通过、2 忽略，settings/tests.rs:67 和 session/sidebar/tests.rs:229 仍失败。设置模块仍使用原有 Checkbox，留给协作者接入公共控件，未改动其文件。视觉、键盘实机未验。

### 主线 · 代理关联连接

- 对照 ssh-proxy-assignment-dialog.tsx、ssh-proxy-assignments.ts，代理列表常规和紧凑布局的关联数量可打开管理窗口。支持搜索、刷新、冲突禁选、保留选择、预览差异、返回、替换自定义代理警告和提交。复用公共圆形复选框及地址遮罩。共享 Rust 命令和类型对 GPUI 可用，使用 ProxySource::from_profile 和原有事务校验，不传代理密码。
- 临时目录验证保存、原出口过期拒绝覆盖、解绑。模拟窗口验证点击关联数、勾选、预览、返回与关闭。数据测试覆盖接口冲突、后续跳点、SSH Config 排除及地址遮罩。GPUI fmt、Clippy 通过，238 通过、2 忽略，设置与监控两项仍失败。后端 1181 通过、2 忽略，严格 Clippy 通过。
- 待补原版代理和隧道行右键菜单及代理测试状态。当前覆盖列表数量入口，未实机验收弹窗尺寸和操作。协作者文件未改动。

### 2026-12-30 主线代理和隧道行操作

- 静态对照 proxy-manager-page.tsx 和原版行按钮样式。宽版、紧凑版接入右键菜单和已保存代理测试，复用后端命令。请求去重，地址变更或删除时丢弃迟到结果，关联计数刷新保留延迟。活动中的隧道限制编辑和删除。
- 模拟验证菜单、隧道状态、延迟失效和两种布局的 28px 按钮与 6px 间距。GPUI fmt、Clippy 通过，240 通过、2 忽略。协作者设置下拉与监控关页两项断言仍失败，待集成。未改协作者模块，未连接真实代理或启动客户端。
- Windows 默认字体映射和灰度渲染已静态复核。HarmonyOS Sans SC 的 NATURAL 分支启用双轴采样，其他回退字体不保证命中。中文实际观感及悬停、焦点效果待第二阶段验证。

### 2026-12-30 主线串口文件传输

- 静态对照 terminal-view.tsx、serial-transfer-panel.tsx、serial.css。在串口终端上方加入折叠面板，终端网格扣除面板高度。接入现有选择器、发送、接收、取消及进度事件。默认 YMODEM，Raw 与 XMODEM 单文件，XMODEM 默认保留末尾填充，YMODEM、ZMODEM、Kermit 支持批量。
- 正在传输时阻止键盘、IME、鼠标回传和粘贴写入，按会话修订清除旧面板，选择文件后复查连接及协议。模拟窗口验证切换协议、无目录拦截、进度取消按钮、写入阻止与恢复、重连清理。GPUI fmt 和 Clippy 通过，241 通过、2 忽略。协作者设置和监控原两项断言失败，待集成。
- 未启动客户端或连接串口。待补串口线路控制、快捷发送、后端错误本地化，实机待验面板高度、设备交互、取消与传输完整性。进度事件只带 tabId，同一标签重连时仍需验证旧事件时序。

### 2026-12-30 主线串口线路控制

- 对照 serial-toolbar.tsx、serial.css、serial_commands.rs，接入 DTR、RTS、100ms 脉冲、250ms Break、手动刷新、清空缓冲区与复位确认。显示线路读回状态和记忆值。可见且连接时每秒刷新，传输时暂停，重连后丢弃旧操作回调。RTS 手动控制在确认设备支持后启用，原版初始值为允许。
- 纯逻辑验证硬件流控和命令参数，模拟窗口验证清空和复位弹窗可取消。首次全量和单线程测试异常退出 0xc0000409，隔离串口与其余测试后均能正常结束。模拟重连后也注入空轮询任务并排空窗口事件，随后三次全量均正常结束，242 通过、2 忽略、协作者设置与监控 2 项既有失败。异常原因未定。GPUI fmt、Clippy 通过。
- 待补快捷发送、错误本地化与工具栏自适应布局。未启动客户端，真实设备反馈、轮询以及视觉对照待第二阶段。未修改协作者范围。

### 2026-12-30 主线串口快捷发送

- 对照 serial-quick-send-panel.tsx。快捷输入支持 Enter、发送回车、最近 6 条历史、同名宏替换与循环发送。复用逐行粘贴的有序写入队列和修订校验，每次循环等待回执，间隔限制为 50 至 3600000 毫秒。切走标签、锁定、折叠面板、传输、断连会停止任务。重新显示面板不会自动恢复。
- 通过现有 storage JSON 原子替换写入本地 serial-quick-send.json，按连接保留最近 20 个宏和 30 条历史。与 WebView localStorage 分开，未导入原记录。仅手动发送成功后新增历史。待评估写盘延迟与跨进程同步。
- 临时工作区验证分组隔离、替换和上限，模拟按键队列与时钟验证回车、回执、最小间隔、隐藏与传输停止。GPUI fmt 和 Clippy 通过，244 通过、2 忽略，协作者监控、设置两项既有失败。未改协作者模块，未进行实机传输。下一步核对串口工具栏自适应与错误本地化。

### 2026-12-30 主线串口工具栏布局及提示

- 去除线路、快捷发送和传输行的固定高度累加。按 GPUI 排版后的卡片高度与顶部外边距更新终端网格，保留半屏上限和滚动。模拟 1700 → 760 → 1700 宽度验证换行增高与恢复，展开传输面板后高度增加。
- 对照 renderer/i18n.ts 的 localizeSerialTerminalText，接入串口控制、传输错误与进度提示，识别 Rust command 和 storage 错误前缀。保留诊断参数，未识别内容原样显示。未对设备输出做替换。
- fmt、Clippy 通过。GPUI 245 通过、2 忽略，设置下拉和监控标签两项既有失败。主线 Draft PR #496 仍为 12f7ea44，未见协作者子 PR 或业务计划。待集成与实机核验布局首次渲染、缩放和设备反馈，未启动真实客户端。

### 2026-12-30 主线更新通道切换

- 对照 settings-modal/controller/preferences.ts，主线 updates.rs 在偏好保存后观察通道变化，独立于启动检查开关。共享服务合并并发检查后若返回旧通道，确认持久化偏好仍匹配请求才补查一次。侧栏忽略旧通道提示及点击，保留下载中及待安装状态。
- 模拟窗口验证旧链接不可操作、下载与安装提示保留、重复通知不重复检查。fmt 与 Clippy 通过，GPUI 247 通过、2 忽略，协作者设置和监控 2 项既有失败。未进行真实联网检查。
- 待集成。settings/services.rs 的 update_settings 仍只打开发布页，设置页由协作者负责。GPUI 构建未启用 desktop，实际更新仍为 release-page。应用内签名包安装、重启协调及实机验收未完成。

### 2026-12-30 主线标题栏关闭控件

- 复核 window-menubar.tsx、close-button.tsx 与 close-button.css。原版实际类名 app-close-button--window 使用 danger-surface 和 danger-text，Windows 保持该配色。补回关闭按钮标题提示和 2px 危险色焦点外圈，不改变 40 × 28 布局。
- Windows 模拟窗口增加悬停 650ms 与重绘，再检查右边界、点击确认、取消和再次点击退出。fmt、Clippy 通过，247 通过、2 忽略、协作者设置和监控两项既有断言失败。未改协作者文件。
- 模拟未复现用户所报无响应。原生 WM_NCHITTEST 非最大化顶边调整大小区域优先于应用控件，已有对话框时 request_close 不重复打开。两者均待第二阶段原生实测，尚不能归因为其中之一。

### 2026-12-30 主线退出确认期间新增连接

- 退出框打开后按最新快照显示分屏与后台连接中断警告。若打开时没有连接，点击退出时出现 connecting 或 connected，保留弹窗等待再次确认。防止鼠标按下时重绘警告又在同次点击时退出。
- 模拟在绘制后、点击前插入后台连接，首次实现复现直接关闭，修正后弹窗与警告均保留且可取消。隐藏会话、锁定和未保存文档保护测试通过。GPUI fmt、Clippy、git diff --check 通过，248 通过、2 忽略、协作者监控和设置 2 项既有失败。
- 本项修复退出确认期间的状态变化。用户反馈的原生标题栏点击无响应仍待第二阶段实机验证，未改动协作者文件。

### 2026-12-30 主线独立窗口放弃确认

- form_window.rs 对独立文档的放弃确认复用公共 open_close，初始焦点位于标题。查看阻塞退出操作的子窗口时先恢复被托盘隐藏的窗口，再激活。未修改协作者的编辑器内容。
- 模拟窗口修改换行格式后关闭，Enter 与空格保持弹窗，Escape 保留文档，再次关闭并明确放弃后只销毁子窗口。GPUI fmt、Clippy、git diff --check 通过，249 通过、2 忽略，协作者设置和监控两项既有失败。
- 连接编辑器已有实例会优先激活。编辑器内部草稿和测试中标志未向主线提供与 blocking_form 对应的接口，需与协作者集成复查。原生托盘恢复与焦点待实机验证。

### 2026-12-30 主线复用表单窗口

- 对照 lib/windows.rs，相同目标复用现有表单，目标变化重新构建。form_window.rs 的保存、取消、关闭和 Escape 事件按窗口句柄及表单实体校验，防止切换目标后旧回调操作新表单。滚动状态按实例隔离。切换到其他目标时与原版一致，不另存旧草稿。
- 模拟窗口依次打开 A、A、B、A，断言窗口句柄一致、首次 A 的实例只在前两次有效。GPUI fmt、Clippy、git diff --check 通过，250 通过、2 忽略、协作者监控和设置 2 项既有失败。未修改协作者文件，真实窗口滚动及焦点待第二阶段核对。

### 2026-12-30 主线 Windows 鸿蒙字体混排

- 复核 foundations.css、font-stacks.ts 和 web/Dockerfile。Windows、Linux 与 Web 默认界面字体为 HarmonyOS Sans，中文回退 HarmonyOS Sans SC。现有 dist 两个 TTF 与源文件 SHA-256 一致。GPUI build.rs 从同一 text-fonts.css 离线嵌入。Windows DirectWrite 现在为 SC 指定私有字体集合，纯字体家族组件也补上 SC 回退，移除整行强制 SC。未改变用户选择、终端或 macOS 的默认字体。
- 隔离 DirectWrite 使用真实混排布局结果，覆盖 400/500/600/700、100% 至 200% 五档缩放。验证英文主字体、中文 SC 字形、笔画密度与纵向高反差边缘比例，保留原中灰覆盖检查。GPUI fmt、vendor rustfmt、Clippy 通过。首次全量有设置字体目录清理错误 145，重跑通过该项，250 通过、2 忽略，协作者设置与监控两项既有失败。未启动真实客户端或 Docker，Linux 实际选字、最终合成与截图观感待验。
- Linux 隔离探针在 WSL Rust 1.99.1 编译 gpui-macros 时遇到 trim_prefix E0658，需对齐项目工具链后验证混排。
- 已在 WSL Ubuntu 对齐 Rust 1.101.0。新增 Linux 字形测试，在独立 crate 引入仓库测试模块和当前 ui_font 函数，使用 gpui_renderer_wgpu 0.3.0 禁用系统字体。四档字重中英文与数字的字体 ID、字形 ID 以及五档缩放中文灰度覆盖通过。Windows GPUI fmt、check、DirectWrite 定向回归通过。尚未运行完整 Linux 产品或验证 GPU 合成。
- Windows 对照 DirectWrite 网格对齐。13px medium 125% 首组样本纵向硬边占比从 9.69% 变为 9.67%，禁用网格对齐无明显收益，已撤回。测试支持复用 DirectWrite 参数与 CPU 函数模拟 gpui_renderer_d3d11 0.3.0 的 monochrome_sprite_fragment 灰度校正，三档文字亮度下中灰像素均超过原有墨迹像素的 20%。定向测试、fmt、vendor rustfmt 通过。未覆盖纹理采样、最终混合或实际屏幕。
- 核对 ui-font-scale.ts、home.css、home-workspace.css、server-management-sidebar.css。主导航按原版最小高度和内边距随字号增长，服务器管理选中项改为 600。模拟切换 150%、100%、80% 后首页行高约为 48、40、40。visual 定向 8 通过，GPUI fmt 与 Clippy 通过，后端既有 26 条警告。全量 251 通过、2 忽略，仍有 settings/tests.rs:67 和 session/sidebar/tests.rs:229 两项已记录失败。未修改协作者模块。
- Windows 自绘标题栏 WM_NCHITTEST 原来在整个顶部使用包含额外留白的缩放边框，覆盖菜单和控制按钮上部。改用 SM_CYSIZEFRAME 判断按钮上的实际缩放带，拖动区域和两角保留完整顶部缩放范围，按客户区宽度确定右侧边界。关闭仍走客户端退出确认，配色继续遵循 danger-surface 和 danger-text。模拟 1x/2x 命中与窗口菜单共 5 项通过。GPUI fmt、Clippy 通过，全量 252 通过、2 忽略，设置和监控已有两项失败。第二阶段需实测各 DPI 的窗口边缘、最大化、关闭与取消。
- 终端 IME 绘制和候选框查询共用 Preedit，只有实际选区末端决定横向滚动。窄窗中查询被裁剪的首字符不再移动整行。character_index_for_point 只在聚焦且命中可见组合文字时按字形返回 UTF-16 索引。模拟 A😀文 命中末字为 3，覆盖窄窗、范围外、锁屏和会话切换。GPUI fmt 与 Clippy 通过，全量 252 通过、2 忽略，仍有设置和监控两项已有失败。原生输入法定位待第二阶段验证。
- Windows IME 使用对齐的 UTF-16 缓冲区，按实际返回字节数截断，拒绝负值、奇数长度和超长返回。光标和属性检查实际范围，避开代理对中间位置。同一消息提交后读取下一段失败仍返回已处理。模拟短读、取消、错误和中英文表情混排，终端 37 通过、1 忽略。GPUI fmt、Clippy 通过，全量 253 通过、2 忽略，仍有设置和监控两项既有失败。原生 IME 组合消息时序待第二阶段验证。
- 对照 keyboard-shortcuts.ts 和 terminal-input-compat.ts，窗口捕获阶段在聚焦终端存在组合文字时跳过标签快捷键。模拟绑定 F7 新建标签，改前输入 zhong 时误切标签，改后保留组合串，取消后 F7 正常生效。终端按键也尊重 prefer_character_input，防止组合键被编码成 ESC 前缀。fmt、Clippy 通过，GPUI 254 通过、2 忽略、设置和监控两项既有失败。待第二阶段实测不同键盘布局。
- 参照 use-network-device-paste.ts 的实时光标行读取。vt100 增加 cursor_line，回看历史时不会把旧提示符当作当前输出。共享确认框 open_without_default 初始焦点放在标题，避免 Enter 改变等待提示符选项。模拟历史 old#、实时 busy、按回车再点击逐行发送，修复前对话框关闭，修复后仍打开且无写入、回看位置不变。粘贴测试 2 通过，fmt、Clippy 通过，全量 254 通过、2 忽略，仍有设置和监控两项既有失败。未连接设备。
- 对照 use-network-device-paste.ts 的 keydown 和 input 中断逻辑。主窗口重复按键、终端收到有效 IME 组字更新时均取消剩余逐行粘贴。模拟首行确认后开始组字再取消，或长按产生重复键，推进时钟 1 秒确认无后续写入。组字回归修复前失败，修复后通过。GPUI fmt、Clippy、diff 检查通过，全量 254 通过、2 忽略，仍有协作者设置和监控两项既有失败。实机待集成。
- 主线远程桌面输入对照 use-desktop-input.ts、RDP map_input 和 VNC map_vnc_input，修正右键与中键互换，协议位为左 1、中 2、右 4。拖动中尺寸无效时在上次坐标释放，部分松键入队失败时用预留槽释放全部鼠标键。按现有美式扫描码表统一 Shift 标点按下和松开标识，保留 VNC 字符。Windows 补取窗口 Shift 状态。定向 10 通过，GPUI fmt、Clippy 通过，全量 255 通过、2 忽略，协作者设置和监控各一项既有失败。未实测不同键盘布局、拖动时窗口缩放或队列满载。
- 主线远程桌面全屏对照 remote-desktop-workspace.tsx 和 use-desktop-input.ts。展开时保留桌面工具栏，隐藏应用菜单、标签和两侧面板。进入前已有原生全屏时退出展开不切换窗口，Shift+Esc 释放捕获并恢复布局。切换标签、断线和锁定销毁桌面时清除捕获，退出本桌面开启的全屏。模拟 VNC 测试覆盖两种初始窗口状态、切换标签与断线。GPUI fmt、Clippy 通过，全量 256 通过、2 忽略，协作者设置和监控两项既有失败。真实平台异步全屏切换期间快速退出、原生桌面及 DPI 变化未验。
- 远程桌面原生全屏请求改由主窗口会话状态跟踪。桌面销毁后仍能处理迟到的全屏状态，等待上一次窗口切换完成后按最新意图恢复。3 秒后不再把手动全屏当作旧请求。模拟覆盖快速进退、退出中再次进入、超时、切换标签、断线及继承已有全屏。GPUI fmt、Clippy 通过，全量 258 通过、2 忽略，设置和监控两项既有失败。原生窗口时序仍待第二阶段验收。
- 主线远程桌面补回 remote-desktop-workspace.tsx 的独立输入文本浮层。使用共享 Input 和按钮，底部居中最大宽度 480，限制 UTF-8 256 字节，组字时不提交，Esc 关闭回焦，发送失败保留草稿，成功清空并回焦。草稿随桌面实例销毁，发送复核输入实体、当前标签、只读、连接和锁定状态。模拟窗口覆盖 258 字节超限、Esc 重开、256 字节断开失败保留。GPUI fmt、Clippy 通过，全量 259 通过、2 忽略，协作者设置和监控两项既有失败。原生输入法、远端接收和画面对照未验。
- 主线已配置双屏的 RDP 会话补回全部、1、2 分段视图。绘制裁切、原大小滚动宽度、鼠标与滚轮共用所选屏幕区域。切换前释放输入，离开双屏配置时恢复全部。模拟覆盖 VNC 隐藏控件、双屏切换、单屏恢复与奇数宽度拖动边界。桌面定向 16 通过，GPUI fmt、Clippy 通过，全量 261 通过、2 忽略，协作者设置和监控两项既有失败。显示布局配置与远程动态应用仍待接线，实机未验。
- 主线 RDP 工具栏接入单屏、双屏并排和匹配本机。保存后核对活动标签、连接代次及只读状态，再动态应用或按旧版策略重连。Windows 逐屏读取 DPI，其他平台暂用窗口缩放。只读判断和重连策略单测通过，未验证实机动态切屏、混合 DPI 和异步重连。GPUI fmt、Clippy 通过，全量 262 通过、2 忽略，协作者设置和监控仍有 2 项既有失败。
- RDP 按连接代次保留当前双屏状态，布局发送失败或等待期间维持视图和下次计算使用的单屏宽度。新代次采用保存配置。GPUI 桌面定向 18 通过，fmt、Clippy 通过，全量 263 通过、2 忽略，设置与监控两项既有失败。后端只确认写出，服务器实际切屏仍待实测。
- 主线对照 desktop-display.ts 和 remote-desktop-workspace.tsx。旧版 RDP 按窗口重连使用实际视口，保存偶数宽高，按 2 倍及 3840×2160 封顶。显示操作期间延后自动调整尺寸。视口边界测试通过，GPUI fmt、Clippy、diff 检查通过，全量 264 通过、2 忽略，协作者设置与监控两项既有失败。多屏拖动与重连需待集成实测。
- 主线对照 remote-desktop-toolbar-menus.tsx 和 CSS，用显示弹层提供动态自适应、三种视图、当前尺寸、两列七档预设和自定义宽高，禁用只读调分辨率。手动选择视图时同步退出动态自适应。模拟点开弹层及数值边界单测通过。GPUI fmt、Clippy、diff 通过，全量 266 通过、2 忽略，协作者设置和监控两项既有失败。回车、实机尺寸应用和视觉对照待集成。
- 主线 RDP/VNC 调整分辨率后等待 10 秒，超时显示未变化 4 秒，收到不同尺寸帧清除反馈。等待期间延后自动调整、禁用重复请求，超时手动重选同一尺寸可重新提交。模拟时钟覆盖提示、超时、清除与取消。GPUI fmt、Clippy、diff 通过，全量 267 通过、2 忽略，协作者设置与监控两项既有失败。实机连续拖动与重试待集成。
- 主线对照 desktop-display.ts 和 remote-desktop-toolbar.tsx，远程桌面工具栏补回等宽尺寸、缩放和中英提示。适应与原大小和绘制共用比例计算，拉伸按选屏区域独立显示横纵比例。桌面专项 23 通过，GPUI fmt、Clippy、diff 通过，全量 268 通过、2 忽略，协作者设置与监控两项既有失败。未验证硬件采样过滤、混合 DPI 下实机指针对齐及窄窗口换行。
- 主线对照原版远程桌面状态与工具栏，区分连接中、等待首帧、连接失败及断开。使用会话摘要，隐藏地址时不显示原始错误和标签标题。按协议显示图标及 TLS 标识。模拟覆盖 VNC、RDP 标准与非标准安全模式标识和常见断线提示。GPUI fmt、Clippy、diff 通过，全量 270 通过、2 忽略，协作者设置与监控两项既有失败。断开图标使用圆形感叹号，错误文案与原版未逐字对齐，真实连接及视觉待集成。
- 主线远程桌面快捷键转发补回锁图标和 4500ms 提示。模拟手动关闭和自动关闭后仍保持焦点和转发。Windows 使用当前修饰键事件读取右 Alt，单测覆盖长按、400ms 边界和超时。其他平台提示 Ctrl+Alt+Shift 和 Shift+Esc，右 Option/Alt 双击尚未接入。GPUI fmt、Clippy、diff 通过，全量 272 通过、2 忽略，协作者设置与监控两项既有失败。实际键盘事件与提示位置待集成验证。
- 主线 macOS 在远程桌面聚焦并启用快捷键转发时，通过 Core Graphics 区分右 Option，复用 Windows 的 400ms 双击释放。macOS ARM64 锁定依赖树和独立函数交叉检查通过。Windows GPUI fmt、Clippy、diff 通过，全量 272 通过、2 忽略，协作者设置与监控两项既有失败。未构建完整 macOS 应用或实测按键。Linux GPUI 0.3.0 的 Wayland/X11 后端过滤独立修饰键，左右 Alt 识别待接入。
- 主线对照 use-desktop-input.ts 和 use-desktop-clipboard.ts，按键输入移回发送按键菜单，标准 RDP 仍隐藏剪贴板通道。手动发送跳过空文本，超过 16 KiB 和远端无文本时提供本地化提示。下拉菜单执行前核对连接及代次。模拟 UTF-8 边界、256 字节分块和队列错误停止。GPUI fmt、Clippy、diff 通过，全量 274 通过、2 忽略，协作者设置与监控两项既有失败。未读写真实剪贴板，文件及自动同步仍待对照。
- 主线 GPUI 远程桌面文本同步按 desktopClipboard 初始化，提供会话菜单开关。活动窗口前台就绪后按版本接收远端文本，初次或恢复时推送变化的本地文本，1500ms 检查远端。只读和非活动窗口暂停双向同步，比原版更严格。模拟去重、空值和 16 KiB 限制通过，锁屏切换和连接代次仅静态检查。GPUI fmt、Clippy、diff 通过，全量 275 通过、2 忽略，协作者设置与监控两项既有失败。文件同步、开关视觉、实机仍待集成。
- 主线剪贴板弹层改用公共 Toggle 和双列按钮。只读允许手动接收，禁止推送。RDP 新增多文件选择，返回后核对标签、只读、锁屏、代次，复用 OfferClipboardFiles，显示准备数量。模拟验证 VNC、普通 RDP 与标准安全模式入口。GPUI fmt、Clippy、diff 通过，全量 276 通过、2 忽略，协作者设置与监控两项既有失败。远端下载和拖放待接入，文件选择框与实际传输未实测。
- 主线 GPUI RDP 剪贴板补回远端文件列表、另存和画面内拖放发送。共享后端与 Tauri 桥携带版本，拒绝过期索引及目录。改为同目录临时文件完整接收后替换，错误、长度异常或取消不删除旧目标。模拟覆盖下载成功、版本不符和旧文件保护。npm run test:tauri 合计 1182 通过、2 忽略，后端严格全特性 Clippy、GPUI fmt、Clippy、diff 通过，GPUI 276 通过、2 忽略，协作者设置与监控两项既有失败。保存对话框、拖放、列表刷新及真实传输待集成，拖放后即时提示待补。
- 主线远程桌面拖放按成功准备文件数提示，截图复制和保存成功复用 2800ms 提示，截图完成时核对连接代次。RDP 剪贴板弹层打开期间每 1500ms 刷新文件列表，不依赖画面变化。模拟覆盖替换提示超时及 RDP 弹层开关刷新任务、VNC 不启动。GPUI fmt、Clippy、diff 通过，全量 277 通过、2 忽略，协作者设置与监控两项既有失败。真实拖放、远端列表和截图待集成实测。
- 主线远程桌面会话统计弹层每秒按实际间隔采样，显示画面更新帧率、本地图块字节速率、取帧和格式转换耗时、绘制命令提交耗时、远端分辨率、选屏缩放与协议。模拟开窗和静止归零测试通过。GPUI fmt、Clippy、diff 通过，全量 279 通过、2 忽略，协作者设置与监控两项既有失败。延迟未接入，实机性能和视觉待集成，绘制耗时不含 GPU 完成时间。
- 主线 RDP/VNC 直连复用当前 TCP 连接，在读事件中最多每五秒采样一次系统 RTT，工具栏显示毫秒并区分连接中状态。与原版新增连接测握手时间有口径差异，代理、SSH 转发及不支持的平台保留空值。后端定向模拟与严格 Clippy、GPUI fmt、Clippy、diff 通过，GPUI 全量 279 通过、2 忽略，协作者设置与监控两项既有失败。Linux x64 与 macOS ARM64 延迟模块独立交叉检查通过，未实机测量。
- 概览英文欢迎标题改为继承界面字体，与原版 hero-title 一致。主窗口、独立表单和编辑器共用 Workspace 字体链。默认鸿蒙及 SC 回退断言扩展至非 macOS。Windows GPUI fmt、diff、中文覆盖度和灰度测试通过，全量 279 通过、2 忽略，设置和监控两项既有失败。未实测锯齿或运行 Linux 新断言。
- Windows 关闭按钮补测 125% 和 150% 缩放，距右边缘 3 个逻辑像素模拟鼠标按下及松开，验证确认框取消和确认。菜单 7 项及 fmt 通过。核对原版 close-button.css 的 Windows 危险色和 Linux 独立覆盖。尚未实机验证 OS 消息分发。
- 独立命令、代理及隧道表单统一复用 28px 关闭按钮，6px 圆角、16px 原版 SVG、1.8 描边及危险色悬停，保留忙状态禁用。模拟复用窗口时验证尺寸。GPUI fmt、diff、Clippy 通过（后端既有 26 条警告），全量 279 通过、2 忽略，设置和监控两项既有失败。未实机检查。
- 发布页更新检查沿用启动时通道，消除异步失败后误标为新通道、导致合并请求跳过复查的问题。模拟旧通道报错隐藏提示。GPUI 更新 8 项、后端更新 10 项、严格后端 Clippy、格式和 diff 检查通过。未联网或安装更新，GPUI 签名安装仍待接入。
- 侧栏重启更新触发安装前复用主窗口退出检查，未保存文件和忙碌表单阻止调用并聚焦对应窗口。模拟忙碌表单点击后保留 downloaded 提示。GPUI 更新 9 项通过，全量 280 通过、2 忽略，设置和监控两项既有失败。fmt、Clippy、diff 通过，后端既有 26 条警告。未安装或重启，签名安装服务仍待接入。
- Windows 便携版启动流程提取为共享 portable-updater 功能，Tauri 与 GPUI 共用更新助手入口、旧路径转发、完成清理、GUI 首启版本名激活及上次错误恢复。便携版后端 11 项、GPUI 更新 9 项、严格后端 Clippy、GPUI Clippy（后端已有 26 条警告）、fmt 和 diff 通过。未启动产品、下载或替换实际程序。GPUI 仍使用发布页，签名下载、安装调度和重启闭环待接入。
- Windows 更新清单支持可选 FileTerm-<版本>-windows-<x64或arm64>-gpui-portable.exe，对应 windows-x86_64-gpui-portable 和 windows-aarch64-gpui-portable。逐包核对文件名版本与架构，保留原版安装包配对要求。便携版重命名和旧路径转发保持运行时和架构。清单模拟 5 项、便携版 12 项、严格后端 Clippy、ESLint、格式与 diff 通过。未改发布流水线，未签发或安装产物，客户端签名下载待接入。
- Windows GPUI 便携版侧栏接通签名清单、架构与版本匹配、下载进度、Minisign 包签名和受签名版本检查。安装助手就绪后复查锁屏、对话框和未保存窗口，确认后走主窗口正常关闭路径。无对应包回退发布页。共享传输防休眠独立为 transfer-power，用原生桌面标志区分 GPUI 和 Web。GPUI 功能组合下更新与防休眠定向测试 32 通过，GPUI 全量 280 通过、2 忽略、设置和监控两项既有失败。后端严格 Clippy、GPUI Clippy、diff 通过，workspace/profiles.rs 仍有既有格式差异。未实测电源或真实下载、安装、重启。正式流水线未产出 GPUI 包。
- Windows GPUI 手动更新提示与签名下载共用版本和架构对应的完整资产名。无匹配文件或版本与架构无法识别时中英文均提示保留当前版本。GPUI 更新 10 项、后端选包与签名 2 项、GPUI fmt、Clippy 和 diff 检查通过，后端已有警告。未联网或实机更新。
- 终端查找及状态横幅共用紧凑关闭按钮，24px 按钮配 14px 图标。查找栏按原版使用 12px 等宽输入、22px 操作按钮、13px 箭头和深浅主题状态色。横幅按后加载样式调整字号和内边距。模拟窗口尺寸及交互测试通过，GPUI 全量 281 通过、2 忽略、设置及监控两项既有失败。fmt、Clippy、diff 通过，未实机比对。
- 终端查找仅在输入框有焦点时拦截 Enter，按钮保留键盘激活。显式查找未命中立即提示，连续输入仍延迟 350ms。模拟中文查找、焦点切换、回车激活大小写按钮及关闭后恢复终端焦点。查找 6 项通过，全量 282 通过、2 忽略、设置和监控两项既有失败。fmt、Clippy、diff 通过。未实机验证输入法。
- 终端查找按 xterm 限制 2000 个普通高亮，允许另选上限之外的一个匹配，正反向及首尾循环，找到后提前停止扫描并还原视口。2002 个中文匹配模拟通过。search.rs 拆分前 860 行，拆为实际查找 517 行、search/tests.rs 332 行（测试豁免）。查找 7 项通过，全量 283 通过、2 忽略，设置和监控两项既有失败。fmt、Clippy、diff 通过。超过上限后导航仍需重新扫描到目标，未实测长日志性能。
- 历史行裁剪后使受影响的终端查找缓存失效，待刷新时按当前位置定位上一项和下一项。模拟 2002 行中文、删除首个匹配及新输出后立即查找。查找 7 项通过，全量 283 通过、2 忽略，设置和监控两项既有失败。fmt、Clippy、diff 通过，未实测超长回滚性能。
- Windows DirectWrite 选择回退字体时独立查找内置字体集。Segoe UI 指定 HarmonyOS Sans SC 时“终”由错误的 2500 恢复为 19960。对齐原版 font-stacks.ts，仅系统 UI 优先微软雅黑。完整字体包验证终端、中文灰度与四档水平子像素。GPUI 284 通过、2 忽略，设置和监控两项仍失败，fmt、Clippy 和 diff 检查通过。待实机确认锯齿。
- 主线首页连接卡、命令栏与历史、终端查找、指纹、后台会话、调用记录及详情共用主题代码字体与中文回退。新增模拟测试验证带逗号的自定义字体及 JetBrains Mono 的回退顺序。GPUI 285 通过、2 忽略、设置与监控两项既有失败。fmt、Clippy、diff 通过，未做实机视觉验收。
- 版本号、页脚、审批内容、传输条、远程桌面分辨率与共享路径跟随代码字体和中文回退，版本号按 Linux 样式设置行高并允许截断。模拟从偏好保存到明暗切换和重绘，鸿蒙与 JetBrains Mono 分别保留。GPUI 286 通过、2 忽略，设置和监控既有两项失败。未实测 Linux 和 Web/Docker。
- 首页动效按目标标签原页面判断方向，从传输页返回相同页面不重播，进入会话清除未完成的首页动画。对照 home.css 和 use-app-workspace.ts，保留侧栏实际换页 420ms 动效与新建标签淡入。模拟传输往返、跨页方向、新建和已有标签切换。GPUI 287 通过、2 忽略，设置和监控仍有两项既有失败。fmt、Clippy、diff 通过，未实机录屏。
- 对照 use-app-workspace.ts 和 shell.css，会话首次显示时内容区按 ease-out 淡入 240ms，顶部标签栏不参与，切回、锁屏中断或减少动态效果时立即显示。标签移除时一并清除状态。模拟快切、重开及减少动态效果通过。GPUI 288 通过、2 忽略、设置和监控两项既有失败，fmt、Clippy、diff 通过。尚未录屏验证。
- 退出确认动态读取子窗口未保存、忙碌和锁定状态。出现查看操作后，待处理状态消失时改为返回，避免按钮在鼠标下变为退出。模拟先开确认再改文档、撤销和点击，修复前失败后通过。退出专项 6 通过，GPUI 289 通过、2 忽略，设置和监控两项既有失败，fmt、Clippy、diff 通过。未实机验证。
- 主线主窗口、连接窗口与独立表单监听显示器变更，按新工作区计算尺寸。Windows 动态限制最小拖动尺寸，调整后收回越界窗口，避免调整大小时抢焦点。大小屏往返尺寸模拟通过，GPUI 290 通过、2 忽略，设置和监控仍有两项失败。fmt、Clippy、diff 通过。协作者子 PR 尚未出现。待集成实测混合 DPI、多屏及非 Windows 平台的原生尺寸约束。
- 主线 Windows 收到 WM_DPICHANGED 时刷新显示器缓存并通知 GPUI 重新读取逻辑尺寸。窗口隐藏期间的显示变化合并到恢复后处理一次。隔离测试以刷新率变更触发显示通知，修复前恢复后仍为 2120×1280，修复后按 1920×1080 工作区调整到 1896×1032，普通隐藏恢复不改变尺寸。GPUI 291 通过、2 忽略，协作者设置和监控仍有两项失败。fmt、Clippy、diff 通过。待集成验证真实 DPI 通知和托盘恢复。
- 主线窗口按实际工作区和缩放去重，重新激活检查任务栏占用，Windows SPI_SETWORKAREA 刷新原生显示信息。纠正此前用刷新率模拟工作区变化的测试，刷新率单独变化不应改动窗口，修复前误缩小、修复后通过。隐藏时改为 150% 恢复后适配，普通隐藏恢复不调整，显示时改为 125% 立即适配。GPUI 291 通过、2 忽略，协作者设置和监控两项既有失败。fmt、Clippy、diff 通过。待集成实测任务栏、混合 DPI 和托盘。
- 主线标准下拉菜单保留外边框，按原版 dropdown-select.css 在内侧增加 1px 焦点框，分别读取主题内框和外阴影。模拟验证聚焦时尺寸、箭头位置、方向键循环、空格确认和主题覆盖。GPUI 292 通过、2 忽略，fmt、Clippy、diff 通过。协作者设置和监控两项仍失败。待集成核对 settings/tests.rs 的 down enter，原版 dropdown-select.tsx 初始聚焦第一可用项，选择末项 300 应用 end enter。未实机验收。
- 主线公共圆形复选框按缩放绘制边框，悬停使用 text-muted，复选框和开关采用预乘颜色混合。代理关联列表整行复用同一复选框，恢复原选择时清除编辑记录，按原版调整选中背景、列宽、行距和滚动高度。模拟点击出口列、撤销、确认及返回通过。GPUI 292 通过、2 忽略，设置和监控两项既有失败。fmt、Clippy、diff 通过。设置页面仍由协作者接入，待集成实机验收。
- 主线代理关联刷新通过现有命令重读连接和代理名称，更新标题及出口，目标删除后清空列表并提示。按新基线保留仍可应用的未提交修改，移除已生效、冲突或删除的条目。隔离本地库验证改名、删除、过期保存拒绝，模拟刷新选择通过。GPUI 293 通过、2 忽略，协作者设置与监控两项既有失败。fmt、Clippy、diff 通过。两次读取不构成单一事务，保存仍由后端核验。待集成实机验收。
- 主线代理关联刷新改用一次共享 Rust 命令，在同一实例的 library_mutation 锁内读取公开连接和代理名称，复用原公开字段处理，省去代理凭据及使用统计读取。隔离验证写锁等待、公开接口结果一致、改名和删除。GPUI 294 通过、2 忽略，协作者设置和监控两项既有失败。fmt、Clippy、后端全特性严格 Clippy、diff 通过。该锁不覆盖跨进程写入。待集成实机验收。
- 主线代理关联弹窗对齐原版盾牌标题及关闭入口。选择页聚焦标题，确认页聚焦返回，保存失败时仅在当前弹窗恢复标题焦点。隔离模拟 Enter 返回、Esc 逐层退出通过。GPUI 294 通过、2 忽略，协作者设置下拉与监控标签两项仍失败。fmt、Clippy、diff 通过，后端已有 26 项警告。待集成实机验收。
- 主线 Windows DirectWrite 隔离字形测试扩展至中英数字混排，覆盖 80% 界面缩放下的 11px、13px 文本及 120% 设备缩放。9 组样本 × 6 档 DPI × 4 个横向位置通过，检查鸿蒙主字体、中文 SC 字形及灰度覆盖。未验证最终窗口合成。GPUI 294 通过、2 忽略，设置与监控既有两项失败。fmt、Clippy、diff 通过。
- 主线侧栏下载中向辅助技术标记禁用，更新图标跟随界面字号。确认便携版下载前复核渠道、版本、链接、模式和可用状态，过期弹窗关闭且不打开旧页面。更新模块 11 项通过。GPUI 295 通过、2 忽略，协作者设置与监控两项仍失败。fmt、Clippy、diff 通过，未进行联网更新或实机验收。
- 主线视图菜单重新加载时同步刷新导入字体库。隔离工作区从后端导入、删除 JetBrains Mono 后重载，设置列表两次同步通过，已有会话和快捷键重载测试通过。设置搜索占位符为协作者私有字段，外部语言更改后重载的占位符同步待集成。GPUI 296 通过、2 忽略，设置与监控既有两项失败。fmt、Clippy、diff 通过，未验实机字体切换。
- 主线终端接入 GPUI 原生 PinchEvent，按原版 1.08 倍对数累积，独立于滚轮，复用连接字号存储与锁定。隔离模拟区域内外命中、手势重置、取消、异常值、多档、8–28 上下限、重置 12 通过。GPUI 298 通过、2 忽略，协作者设置和监控两项仍失败。fmt、Clippy、diff 通过。各平台设备手势投递待集成实机验证。
- 主线分屏原生捏合仅作用于活动窗格，Ctrl 加滚轮按指针所在窗格调整，菜单仍按当前活动窗格调整。隔离模拟两个不同连接及待提交窗格切换通过。GPUI 299 通过、2 忽略，设置和监控两项既有失败，fmt、Clippy 通过。待集成实机验证。
- 主线终端双击选词对齐 xterm 普通空格边界，导出选区时将不换行空格转换为普通空格并保留全角空格和原缓冲区。隔离验证中文宽字符两侧、自动复制、焦点和鼠标释放通过。GPUI 300 通过、2 忽略，设置、监控两项既有失败，fmt、Clippy 通过。系统剪贴板待集成实机验收。
- 主线终端 Windows/Linux Alt 拖动矩形选区，macOS Option 按下强制文本选择。按行共享高亮和复制列范围，回滚裁剪保留列，自动换行逐行导出。隔离模拟 Alt 拖动及反选、宽字符、空列、裁剪通过。GPUI 302 通过、2 忽略，设置、监控两项既有失败，fmt、Clippy 通过。平台鼠标手势待集成实机验收。
- 主线终端鼠标移动仅上报已接收按下的匹配拖动或无按键悬停，排除右键和本地选择。按键、修饰键和单元格共同去重，按下、松开和上报滚轮时清除缓存。X10 按下忽略修饰键。隔离 SGR、X10 测试通过。GPUI 303 通过、2 忽略，设置、监控两项既有失败，fmt、Clippy、diff 通过。待集成实机验证。
- 主线终端鼠标远端报告采用实际单元格，保留本地选字的宽字符吸附。默认编码超过 223 行列时不再误发边界坐标，SGR 继续支持大坐标。隔离测试覆盖中文右半格、越界、点击、移动、滚轮。GPUI 304 通过、2 忽略，设置和监控两项既有失败，fmt、Clippy、diff 通过。远端实机待集成验证。
- 主线终端滚轮对齐 xterm，无回滚缓冲区时发送方向键，鼠标报告与方向键每次事件最多发送一次。小幅像素滚动采用 0.3 倍灵敏度，Alt 加速，独立于本地历史滚动。隔离验证累计、Shift、SGR、应用光标、分屏三行滚轮只发一次且不换焦点。GPUI 305 通过、2 忽略，设置和监控两项既有失败，fmt、Clippy、diff 通过。待集成实机验证。
- 主线终端按原版 Shift 翻页保留一行上下文，备用屏幕不发送 Shift 翻页，Shift Home/End 发送对应按键序列，修正 Alt 翻页和 Insert 组合。隔离模拟按键、回滚偏移及写入队列通过。GPUI 306 通过、2 忽略，设置和监控两项既有失败，fmt、Clippy、diff 通过。实机待集成验证。
- 主线终端与远程桌面共享 Shift 标点映射，修正 Alt 大写及符号、Ctrl Alt 控制字符前缀和 Tab，保留 AltGr 文本输入路径。隔离按键编码与远程桌面回归通过。GPUI 307 通过、2 忽略，设置和监控两项既有失败，fmt、Clippy、diff 通过。多布局键盘待集成实机验证。
- 主线标签菜单连接全部与单次打开共享忙碌状态和活动标签恢复逻辑，避免重复批次，跳过无效目标，过期结果不移走当前焦点。隔离模拟空批次、重复请求、有效与已关闭标签的焦点恢复通过。GPUI 308 通过、2 忽略，设置和监控两项既有失败，fmt、diff 通过。未连接实际 SSH，待集成验收。
- 主线单个和批量关闭确认复核根标签与分屏会话版本，批量队列每次提交前再次检查。模拟同 ID 重连、确认期间新增分屏通过。GPUI 309 通过、2 忽略，设置和监控两项既有失败，fmt、Clippy、diff 通过。仅覆盖已同步到前端的变化，后端受理后并发变更及实机待验。
- 主线 GPUI 单个和批量关闭通过共享后端核验根标签、分屏成员和会话版本。暂停传输前及清理前复核，第二次核验在 tabs 写锁内移除目标。隔离库旧版本拒绝、当前版本清理通过。GPUI 310 通过、2 忽略，设置、监控两项既有失败，fmt、Clippy、后端全特性严格 Clippy、diff 通过。两次核验间发生变更时已暂停传输不会自动恢复。实机与并发压力待验。
- 主线共享分屏关闭在传输暂停失败时返回错误，确认接替根标签存在且归属正确后才移除原标签，更新焦点使用实际根与最新活动窗格。后端分屏 8 项通过，GPUI 310 通过、2 忽略，设置和监控两项既有失败。后端严格 Clippy、GPUI fmt、diff 通过。实机传输和并发待验。
- 主线分屏焦点拒绝已移除或归属其他根的窗格。比例写入前检查子节点数量、有限正和及归一化后正值，异常输入保留原树。GPUI 模拟 311 通过、设置与监控侧栏 2 失败、2 忽略，焦点用例通过。后端分屏定向 9 通过，严格 Clippy 通过。原版方向聚焦只找到事件处理分支，尚未确认菜单入口。布局替换后的延迟拖动仍待核查。
- GPUI 分屏拖动保存初始布局，渲染时取消已失效拖动，后端持锁比较布局后才写比例，过期请求返回当前快照。保留 Web/Tauri 调用接口。分屏定向测试 2 通过，含同路径比例被替换后拒绝旧请求，GPUI 格式、目标 diff 与后端严格 Clippy 通过。未实机验证。
- 分屏拖动移至主窗口跟踪，跨到导航区松手也能结束，分隔线悬停与拖动补原版 28% 描边。模拟跨区移动与释放等 3 项分屏测试通过，GPUI 全套 312 通过、设置和监控侧栏 2 失败、2 忽略。格式与 Clippy 通过，后端已有 26 条警告。未实机验收。
- 标签激活校验可见根与子窗格归属，后台隐藏、分离和恢复在标签锁内同步活动项。关闭回退跳过后台与子窗格。GPUI 分屏模拟 3 通过，后端后台与分屏定向 12 通过，GPUI 格式、目标 diff、后端严格 Clippy 通过。未实机验证。
- 普通关闭子窗格复用分屏关闭流程，暂停传输失败时保留会话。分屏及确认关闭在移除布局的同一标签锁内同步焦点，清理本地终端启动信息。模拟普通关闭后迟到的焦点请求未恢复已关闭窗格。GPUI 312 通过、设置与监控侧栏 2 失败、2 忽略，格式、目标 diff 与后端严格 Clippy 通过。未实机验收。
- Windows DirectWrite 内置 HarmonyOS Sans SC 的中文名鸿蒙黑体在隔离测试中原先选字失败。主字体和回退查找统一英文名，外观与布局五个字在 100%、125%、150%、200% 的边界与灰度掩码逐像素一致。Windows 字体 4 通过，GPUI 全套 313 通过、设置和监控侧栏 2 失败、2 忽略，格式与 Clippy 通过。截图锯齿仍需实机验证。
- Linux 字形测试改用应用生成的 59 项字体清单。WSL Ubuntu 隔离 CosmicTextSystem 无系统字体时，默认混排与仅继承 HarmonyOS Sans 名称的中文命中 HarmonyOS Sans SC，JetBrains Mono 的中文命中 Noto Sans SC。4 字重、5 档缩放灰度检查通过，格式与目标 diff 通过。未验证系统字体竞争和桌面渲染。
- Linux GPUI 字重修复。WSL 探针复现原版 gpui_renderer_wgpu 0.3.0 将鸿蒙 400/500/600/700 均解析为 400。保留 Apache 许可并在 vendor/gpui_renderer_wgpu/src/cosmic_text_system.rs 按字重分配可变字体实例，传递至回退、排版、度量与光栅化，不改字体文件。仓库两项 Linux 字形测试在 WSL 隔离 crate 运行通过，覆盖系统字体与预载 Noto、无系统字体、5 档缩放下笔画覆盖量递增和常规字重恢复。Windows GPUI 313 通过，设置与监控侧栏 2 失败，2 忽略。格式与 GPUI Clippy 通过。待完整 Linux 构建与实机验收。
- 主线 Linux x86-64 全项目静态验证。WSL Ubuntu 24.04、Rust 1.101.0 在 apps/gpui 执行 cargo check --locked --tests、cargo build --locked、cargo clippy --locked --all-targets --no-deps 通过，后端 22 条警告。ELF 依赖 libasound.so.2、libxkbcommon.so.0、libxkbcommon-x11.so.0。两项 Linux 字体测试在完整项目通过。cargo test --locked 在 Linux 303 通过、Windows 313 通过 2 忽略。两端均有协作者模块的相同两项失败，session/sidebar/tests.rs:229 找不到 terminal-area，settings/tests.rs:67 选到 30 而预期 300。未发现协作者子 PR 或业务验收表，待集成。未启动真实应用，未验收桌面显示、安装包与性能。
- 主线 macOS 菜单栏复用 tray-icon 与原版 `template@2x.png`，按 showMacosMenuBarIcon（缺省 true）同步，支持 Dock 重开、窗口切换、管理器锁定检查和退出。协作者待接 apps/gpui/src/settings 外观页 macOS 专属显示开关，切换后写同名偏好并验证隐藏后 Dock 可重开。Windows 模板解码及托盘定向 4 通过，全套 314 通过、设置和监控侧栏 2 失败、2 忽略，格式与 Clippy 通过。Linux 全目标 check 通过。macOS 仅核对依赖树及源码，未编译或实机验收。Linux GPUI hide 为空实现，托盘隐藏仍待平台适配。
- 主线 Linux 托盘接入 ksni 0.4.0，复用中英文五项菜单与管理器锁定检查，监听服务上下线。X11 通过 x11rb 处理可见窗口隐藏、恢复与托盘离线恢复。Wayland 无可靠隐藏接口，左击只做系统最小化或激活，关闭对话框不提供隐藏。WSL Linux build 通过，测试 305 通过；Windows 314 通过 2 忽略。两端均为协作者设置与监控侧栏 2 失败，格式与 Clippy 通过。待集成后实机验证托盘、X11、Wayland、macOS。
- 主线 Linux 主窗口与子窗口按启动器使用 X11 fileterm 和 Wayland com.fileterm.desktop，通知设置应用身份。X11 异步解码 1024px 原图后按请求上限写入 _NET_WM_ICON，托盘同步选择对应的 32px 资产。九套资产静态检查通过。Linux 306 通过，Windows 314 通过 2 忽略，两端设置与监控侧栏各 2 失败，格式和两端 Clippy 通过。待集成后实机验证分组、图标更新，Wayland 打包启动器刷新待接入，开发版不修改已安装的启动器。
- 主线 Linux 启动器通过 linux-launcher 特性复用原有更新逻辑，串行刷新两个桌面入口和 1024px 图标。仅识别已知安装路径和 APPDIR/usr/bin/fileterm 对应的 AppImage，跳过调试、测试、独立数据目录与未知路径。临时目录测试验证入口、默认恢复与用户自定义保护。Linux 构建、两端 GPUI Clippy、格式及 Windows 后端严格 Clippy 通过。Linux 308 通过，Windows 314 通过 2 忽略；两端均为协作者设置与监控侧栏 2 失败。待集成后验证实际安装布局和桌面刷新。
- 主线 macOS Dock 图标与关于面板复用 AppKit。静态检查通过 Windows 后端严格 Clippy、GPUI 格式和双平台 Clippy，Apple ARM64 隔离模块通过，完整交叉编译受阻于 libz-sys 缺 Apple 工具链。模拟测试 Windows 314 通过 2 失败 2 忽略，Linux 308 通过 2 失败。协作者设置下拉和监控侧栏用例待集成核对，实机未验。
- 主线 Windows GPUI 主窗口接入共享快捷方式刷新，跳过 debug 和自定义数据目录。静态检查 GPUI fmt、Clippy 和后端严格 Clippy 通过，临时 Shell Link 目标和自定义图标保护测试通过。Windows 模拟 314 通过 2 失败 2 忽略，协作者设置及监控侧栏仍待集成。安装版 Shell 缓存刷新实机未验。
- 主线默认 UI 字体静态核查。Windows 和 WSL Linux 的 GPUI 测试二进制均逐字节包含原始 HarmonyOS Sans 与 SC，两者与 Docker 前端同命令构建的 dist 一致。Web bridge 返回 web，非 darwin CSS 与 GPUI 默认回退顺序相同。旧 dist 缺 Monaco Codicons，重新 build:renderer 后 59 份字体、Codicons 和许可校验通过。待集成后实机核验字形与锯齿，未运行 Docker 或客户端。
- 主线 Windows DirectWrite 修复混排首段回退覆盖后续字体。新增双向 UI 与等宽中文测试，修复前两个界均为 17532，修复后分别命中鸿蒙 SC 17532 和 Noto SC 18768。单字体沿用预构建回退链。静态 fmt、Clippy 和灰度测试通过，Windows 模拟 315 通过 2 失败 2 忽略，协作者设置和监控侧栏待集成。实机锯齿未验。
- 主线 Linux 字体。仅继承 HarmonyOS Sans 名称的控件在混排时中文粗体退回常规，两种隔离环境均复现。将默认 SC 纳入按字重解析的回退链，保留显式配置。无系统字体、有系统字体及额外 Noto 下，UI 和等宽段双向混排均通过。GPUI fmt、Linux Clippy 通过，WSL 模拟 308 通过，协作者设置和监控侧栏 2 项失败待集成。实机未验。

### 基线后新增的文件图标主题（main #495）

- 9d94149c 尚无该功能。主线从 151235f6 同步 packages/core 和 Rust 偏好字段及其测试，未合并分支。fileIconTheme 默认 fileterm，另可选 jetbrains，未知字符串回落 fileterm。只在用户切换文件图标时写入该字段。appIcon 独立控制应用图标。
- 对接 GPUI 时读取 Workspace.store.preferences["fileIconTheme"]，按 Workspace.palette.dark 解析 jetbrains-dark 或 jetbrains-light，保留偏好原值。原版规则见 151235f6 的 renderer/app/file-icon-theme.ts、features/files/file-icon.tsx、jetbrains-file-icon.ts 和 file-kind.ts。按叶名忽略大小写，文件全名优先，再从最长复合扩展名开始匹配，缺图回退单色图标。文件夹区分展开与收起。
- 待集成时对齐该提交的资源及两份第三方许可、Web 渲染端，协作者负责设置选择器、文件列表、目录树、书签和权限弹窗。主线核查独立窗口、持久化与主题同步。验收覆盖界面明暗切换、文件图标切换、旧配置、未知扩展名和重启，当前未验证实际图标外观。
- 文件图标偏好静态检查通过 typecheck、lint、Prettier、GPUI fmt、双方 Clippy，前端 484 通过，Rust 1187 通过 2 忽略。GPUI 模拟 315 通过 2 失败 2 忽略，明暗切换保留图标选择与字体。设置下拉、监控侧栏仍待协作者集成，实机未验。
- 主线已同步 151235f6 的 223 个 JetBrains SVG、11 个单色图标源和许可。GPUI 共享入口 p.file_icon(&store.preferences, path, folder, expanded, 14.) 返回 AnyElement，按调色板解析明暗，按需缓存彩色图标。Windows 和 Linux 映射测试、XML 与大小写检查通过。Windows GPUI 模拟 316 通过 2 失败 2 忽略，设置与监控侧栏失败待协作者集成。GPUI fmt、Clippy、前端类型与 lint、改动格式及 484 项前端测试通过。文件页面尚未调用，Web 端组件待集成，实机未验。
- 主线 Web/Tauri 渲染端已同步 main #495 的设置、文件面板与图标应用逻辑。对照 151235f6 的 261 个前端、资源、许可、测试和文档文件，归一行尾后内容一致，未更改原版基准 9d94149c。静态 typecheck、lint、Prettier、build:renderer、488 项 renderer 测试通过，dist 包含全部 223 个原始 SVG 和字体许可。协作者 GPUI 设置和文件页面接线待集成，未启动客户端、浏览器或 Docker。
- 主线关闭确认。原版窗口关闭可选托盘隐藏，明确退出不提供。GPUI 在 Windows 无托盘、Linux 无宿主或 Wayland 时提供普通最小化作为兼容处理，Linux 托盘上下线刷新确认框。静态对照主窗口标题栏为 40×28，关闭悬停用 danger-surface 和 danger-text。GPUI fmt、双端 Clippy 通过，模拟 Windows 317 通过 2 失败 2 忽略，Linux 310 通过 2 失败，失败仍为待协作者集成的设置与监控。仅验证确认选项，系统最小化和实机点击未验。
- 主线 Windows 接收 WM_SETTINGCHANGE 的 SPI_SETCLIENTAREAANIMATION 后重新读取系统动画开关。原版 home.css 对内嵌设置标题和主体有 420ms 入场，分别延时 20ms、80ms，切回已有标签抑制入场。GPUI 模拟帧验证切换减少动态效果会终止当前入场，恢复后不重播。fmt、Clippy 通过，Windows 318 通过 2 失败 2 忽略，待协作者集成设置下拉和监控侧栏。系统通知与视觉效果实机未验。
- 主线 Linux 动效。通过 ashpd 读取并监听 XDG Desktop Portal reduced-motion，缺少标准项时读取 GNOME enable-animations，两者不可用时保留现状。复用锁文件的 ashpd 0.13.13、futures-lite 2.7.0。GPUI fmt、Linux Clippy 与 5 项动效测试通过，WSL 模拟 312 通过 2 失败，协作者设置与监控仍待集成。异步首次读取可能晚于第一帧，桌面通知与实机动画未验。
- 主线 macOS 动效。首窗前同步读取 NSWorkspace 减弱动态效果，监听工作区辅助功能显示通知，退出时解除注册。Apple ARM64 原生监听模块隔离 cargo check 及锁定依赖树通过，GPUI 模拟通知覆盖初值、连续切换与通道关闭。Windows fmt、Clippy 通过，模拟 319 通过 2 失败 2 忽略，设置下拉与监控侧栏待协作者集成。完整 macOS 构建仍缺 Apple 工具链，系统通知和实机效果未验。
- 主线快捷键匹配修复。Windows GPUI 会把 Shift 折叠进数字或标点，窗口捕获、录制入口与终端快捷键按物理键还原，保留原始文本、IME 优先与远程输入。模拟验证 Shift 数字切换、分屏与缩放快捷键匹配。GPUI fmt、双端 Clippy 通过，Windows 321 通过 2 失败 2 忽略，WSL Linux 314 通过 2 失败。设置下拉和监控仍待协作者集成。非美式键位及实机未验。
- 主线标签快捷键遵守已处理事件，循环到当前页保留页面状态，未选中可见标签时按方向进入首尾。Windows 与 WSL Linux 各 21 项 tabs 模拟测试通过，未启动应用。
- 主线远程桌面输入。按原版补齐菜单键 RDP 扩展扫描码 93 和 VNC 0xff67，锁屏阻止修饰键转发，释放捕获只响应按下，已处理的按键阻止本地默认动作。GPUI fmt 与双端 Clippy 通过，Windows 模拟 322 通过 2 失败 2 忽略，WSL Linux 315 通过 2 失败。协作者设置与监控仍待集成，真实远程会话未验。
- 主线 Windows 远程桌面小键盘。GPUI 同步键盘回调保留扫描码和扩展位，按物理位置配对释放，小键盘数字、算符、Enter 与主键盘分离，VNC 沿用逻辑字符。Windows 普通 cargo check、fmt、双端 Clippy 通过。Windows 模拟 323 通过 2 失败 2 忽略，WSL Linux 316 通过 2 失败，设置下拉与监控待协作者集成。Linux 仅测试映射函数，原生键盘和真实远端未验。
- 主线 Linux 远程桌面小键盘。基于 gpui_platform_linux 0.3.0 本地 Apache-2.0 源码，仅修改入口与 X11、Wayland 键盘分发共 3 文件，同步提供 XKB 物理键名，涵盖重复和释放。按 Ubuntu evdev 键名核对映射，覆盖 KP5 切至 Begin。fmt、双端 Clippy 通过，Windows 模拟 323 通过 2 失败 2 忽略，WSL Linux 316 通过 2 失败。协作者设置和监控待集成，原生桌面与远程会话未验。
- 主线 macOS 远程桌面小键盘。仅在当前 AppKit 事件类型与按下或释放匹配时读取物理键码，对照 tao 键表映射数字、运算符、小数点和 Enter，排除 F20。Apple ARM64 按键模块隔离编译与锁定依赖树通过，fmt 和双端 Clippy 通过，Windows 模拟 323 通过 2 失败 2 忽略，WSL Linux 316 通过 2 失败。协作者设置与监控待集成，完整 macOS 构建和实机未验。
- 主线公共字号与双屏切换。核对 foundations.css、ui-zoom.ts、AlignedLabel，公共 panel_button 和标准下拉按 ui::control_dpr(w.scale_factor()) 计算含界面缩放的像素比，独立字号不重复计入。协作者 editor/segments.rs 和 editor/view.rs 仍直接用窗口比例，建议在系统 125% 加界面 80% 下对照 1 倍规则并接同一函数。双屏切换选项恢复 18px 高、11px 字、2px 间距。fmt、双端 Clippy 通过，Windows 模拟 324 通过 2 失败 2 忽略，WSL Linux 317 通过 2 失败，设置和监控待集成。实机锯齿和视觉对照未验。
- 主线公共分段选项。选中层使用按钮实测边界，按两端实际位置和宽度插值。两层复用同一文字排版、1.3 行高、内边距、截断和禁用显示。83/84/83 不等宽动画、编辑器控件、双屏选择模拟通过。fmt、双端 Clippy 通过，Windows 324 通过 2 失败 2 忽略，WSL Linux 317 通过 2 失败。协作者设置和监控仍待集成，实机视觉未验。
- 主线公共分段选项键盘焦点。方向键从实际焦点出发跳过禁用选项、首尾循环，同步移动焦点和选中值，保留单一 Tab 停靠点。双屏控件模拟验证左右跨端点焦点及选中值，单测覆盖禁用项。fmt、双端 Clippy 通过，Windows 模拟 325 通过 2 失败 2 忽略，WSL Linux 318 通过 2 失败。协作者设置和监控待集成，原生键盘及实机未验。
- 主线公共 Dropdown 菜单选项。对照 dropdown-select.tsx 和 CSS，菜单字号跟随触发控件，左侧 14px 勾选位与 8px 间隔，使用主题选中色和禁用透明度。模拟验证勾号位置、方向键后 Esc 保留原值、Home/End 与循环。直接使用 select::field 的原生列表未改。fmt、双端 Clippy 通过，Windows 325 通过 2 失败 2 忽略，WSL Linux 318 通过 2 失败。设置与监控待协作者集成，实机视觉未验。
- 主线密钥分组、代理与隧道、SSH 登录提示共用 ui::select::form_field 和 `MenuItems::from(Vec<Choice>)`，保留原始字符串选项值。模拟验证取消、换语言后保留值、重新打开聚焦首个可用项、隧道草稿与规则不变。协作者 editor/fields.rs 仍调用 field，接入新接口时需同时调整 SelectState 与 SelectEvent 的列表类型并保留原字段 ID。fmt、双端 Clippy 通过，Windows 模拟 326 通过 2 失败 2 忽略，WSL Linux 319 通过 2 失败。设置和监控待协作者集成，实机未验。
- 主线 Esc 分层取消。Windows 模拟先复现认证方式菜单关闭后长按 Esc 误取消登录。独立表单和登录提示忽略已处理事件及重复 Esc，测试覆盖保留用户名和认证方式、重复键不关闭表单、再次单按正常关闭。fmt、双端 Clippy 通过，Windows 模拟 327 通过 2 失败 2 忽略，WSL Linux 320 通过 2 失败，协作者设置与监控待集成。未启动客户端或实际登录。
- 主线 SSH 主机与 RDP 证书确认。对照原版 form-dialog 和 ssh-verification-fieldset，恢复常规和指纹分组、差异警告、当前与历史指纹换行，统一标题栏和底部操作尺寸。模拟 400×640、64 字符指纹、英文 150% 字号和临时连接隐藏持久信任选项。fmt、双端 Clippy 通过，Windows 模拟 328 通过 2 失败 2 忽略，WSL Linux 321 通过 2 失败。设置和监控待协作者集成，真实桌面及会话未验。
- 主线 SSH 登录框对齐 620px、正文 65vh 和常规/认证分组。交互验证分开显示名称、说明与轮次，私钥口令和多因素必填项为空时禁用提交并忽略回车，保留普通登录原有校验。Windows GPUI interaction:: 7 项通过，含 400×480 模拟窗口，fmt 与 Clippy --no-deps 通过，后端既有 26 条警告。实际视觉与连接待第二阶段。
- 主线终端发送面板清空、指定会话、记住目标复用 ui::selection::SelectionControl.target()，14px 环与 7px 圆点，鼠标和空格模拟测试通过。协作者待集成项见 settings/controls.rs 的 row 和 Checkbox::new(path)，打开外观与布局可见方勾；原版为卡片整行与默认 SelectionControl 圆点，另核对 settings/preferences.rs 和 services.rs。主线未改协作者模块。Windows GPUI fmt、Clippy --no-deps 通过，330 通过、2 忽略、设置与监控标签既有 2 项失败。未实机验收。
- 主线终端发送目标按标签顺序、实时连接状态与 SSH 类型筛选，补全选计数、半选语义、编号和空态。隔离工作区验证失效选择、离线与非 SSH 标签不会纳入全选，鼠标及空格切换通过。Windows GPUI fmt 与 Clippy 通过，331 通过、2 忽略、协作者设置与侧栏原有 2 项失败。待对齐下拉浮层和独立当前标记，未实机运行。
- 主线终端发送目标使用公共 Popover，选择会话内嵌列表、独立编号、原版 app-terminal.svg 和当前徽标。隔离工作区点击验证 250px 向上展开、全选切换保留浮层、切回当前及点击外部收起。Windows GPUI fmt、Clippy 通过，331 通过、2 忽略、协作者设置与侧栏已有 2 项失败。实机视觉和跨平台集成待验。
- 主线底栏对照 workspace-tabs-session-actions.ts、use-workspace-tabs.ts 和 terminal-dock.tsx，切离选择会话清空选择，快照更新剔除失效目标，重连不恢复勾选。点击底栏及浮层外部收起面板。Windows 隔离模拟 dock 6 项通过，GPUI fmt 与 Clippy 通过，332 通过、2 忽略，协作者设置及监控侧栏 2 项既有失败。未进行实机或真实连接验收。
- 主线历史面板按 session.css 调整视口宽度限制、字段换行、时间与操作区、底部提示和搜索框。隔离测试验证长命令末尾中文字段可点击插入，非活动行单行省略。Windows 底栏 7 项通过，GPUI fmt、Clippy 通过，333 通过、2 忽略、协作者设置和监控侧栏 2 项既有失败。实机、跨平台视觉待验。
- 主线底栏对照 session.css 与 summarizeSendTarget，24px 输入区禁用软换行，按钮组窄屏换行，浮层跟随底栏高度，摘要按标签顺序显示目标编号。模拟 680×640 布局与编号回退通过，Windows 底栏 8 项通过，GPUI fmt、Clippy 通过，334 通过、2 忽略。改动前 WSL Linux 326 通过、Clippy 通过；两平台均有协作者设置及监控侧栏 2 项既有失败。本批 Linux 新布局、真实输入法与视觉待验。
- 主线核对 Windows/Linux GPUI 与 Web Docker renderer 默认 UI HarmonyOS Sans、中文 HarmonyOS Sans SC。修复 GPUI Input 单行高度与字号，登录及代理隧道输入框复用 ui::form_input 和下拉字号规则。隔离测量登录 36px、历史搜索 26px 通过。Windows GPUI fmt、Clippy 通过，334 通过 2 忽略。输入框修改前 WSL Linux 底栏 8 项通过，全量 327 通过、Clippy 通过。两平台设置与监控侧栏各 2 项既有失败。最新输入框 Linux 回归、实机抗锯齿与 Docker 运行待验。
- 主线串口工具输入框共用 23px 基准高度、11px 字号和 6px 水平内边距，文件名 130px、循环间隔 90px；终端查找输入区 22px 放在 24px 外框内。Windows 和 WSL Linux 模拟测量与上批登录、历史搜索回归通过。GPUI fmt 与双平台 Clippy 通过，Windows 334 通过 2 忽略、Linux 327 通过，两平台各有设置与监控侧栏既有 2 项失败待协作者处理。未接串口或实机验收。
- 合并协作者 #497（7c0bf3e9，GitHub merge 8cc253a3）与主线 2e20bb19 至 Draft #496，补齐公共确认框内容、键盘和取消回调接口。关闭保护测试按编辑器菜单选择 LF 并撤销，设置下拉选末项，监控标签验证依次选择右邻后回到终端。锁屏复用主题焦点描边并验证输入区边距。Windows GPUI fmt、Clippy --no-deps 通过，500 通过，2 忽略。合并后实机和跨平台验收未做。
- GPUI 工作区接入偏好、安全、SSH 路由、串口变化与更新状态事件，AI Copilot 审批按对话分流，解锁后重读偏好。启动串口监听，统一快照入口防止旧监控读数覆盖新值。隔离测试 Windows 502 通过、2 忽略，WSL Ubuntu 495 通过，两端 Clippy --no-deps 完成，共享后端仍有警告。未启动真实应用，串口热插拔和视觉验收待第二阶段。
- 合并后 GPUI 回归通过。WSL Ubuntu 495 项，Windows 502 项、2 项默认忽略，另跑 native_frames 通过。两端 Clippy --no-deps 完成，共享后端仍有警告。Windows 125% 深色中文环境下对照 Tauri v2.3.6-beta.3 与 GPUI，共 26 组，含 8 个主页面、13 个设置子页、界面缩放区域和 4 个连接编辑器状态。主窗口原版 1903×996、GPUI 1902×996，编辑器均为 1075×850。原版传输页隐藏本机列表与路径。未连接真实服务器，未验收 Linux 实机显示。
- 视觉差异优先处理文件传输独立标签占宽，以及设置页的全宽选择器、圆形选项、说明卡片和主题保存按钮。AI、MCP / CLI、默认连接、安全、同步、更新、日志的分组与顺序仍需对齐。管理器空状态布局较接近，连接编辑器需核对字段间距、选中态与说明换行。在 apps/gpui 运行 cargo test --locked native_frames -- --ignored --nocapture 可重新生成 GPUI 样图。
- GPUI 和专用脚本移入 apps/gpui，图标源文件归入 assets，默认网络端口规则抽入 crates/fileterm-core。Tauri 与 Web 继续共享 apps/tauri/src-tauri。更新 Docker 构建上下文、CI 和版本同步。
- 第二轮视觉回归将传输标签扩展到整个工作区，设置页复用圆形选择控件及说明卡片，调整外观、终端、快捷键、AI、MCP 和连接默认值。文件面板、目录树和传输列表跟随图标主题。Windows 调整鸿蒙字体在非整数像素字号的灰度栅格化。Windows 503 项、WSL Ubuntu 496 项通过。AI 模型区域顺序、权限矩阵、设置页间距和跨平台字体观感仍需继续核对。
- 第三轮对照调整 AI 状态卡和模型顺序，MCP 权限卡改用基础单选组，补齐凭据边界提示和六行权限矩阵。终端渲染器排到缩放锁前。Windows 125% 对照中快捷键按钮高度从 40 恢复到 45 物理像素，前四行顶边相对原版提前 1 至 4 像素。Windows 503 项、WSL Ubuntu 496 项通过，含完全访问取消确认及快捷键高度断言。
- 第四轮将连接默认值与 SSH 编辑器的监控项改为三列卡片，保留拖拽、键盘排序和重置。关闭侧栏指标会折叠卡片，进程和网络保持独立。采集间隔使用标准表单尺寸并补全实时与低频标注。Windows 504 项和 WSL Ubuntu 497 项通过，新测试覆盖三列布局、折叠、恢复及独立开关。
- Windows 灰度渲染仅对 HarmonyOS Sans SC 中等字重调整边缘对比度。125% 深色样图的四个设置导航标签合计笔画亮度与 Tauri 差距从约 7% 降至约 2%，不代表全局像素相似度。覆盖 100%、120%、125%、150%、175%、200% 和四档横向亚像素位置，复查浅色连接编辑器与深色设置截图。
- 文件传输页恢复两侧边框和 28px 工具栏选择器，文件名与排序箭头保持单行，独立队列入口移到底部传输任务。SSH 网络设备厂商和帮助文本按原版 6px 间隔分组。Windows 505 项、WSL Ubuntu 498 项通过，覆盖 760 和 1280 宽度的排序与控件位置。Linux 连接管理器菜单用例曾未找到弹出层，完整复测与三次独立运行通过，首次失败原因未定。
- 外观页使用原版主题预览色值、760px 纵向断点和综合字号取整规则，缩放区对照截图定位到同一组控件。Windows 506 项和 WSL 499 项通过。保存主题按钮的默认主色配置均为 #276BCC，125% 原版截图采样为 #3B69CA，需排查色彩管理。
- AI 设置沿用原版 9∶11 双栏和 780px 单栏断点。手动输入移入模型下拉菜单，左栏显示添加和刷新按钮，API Endpoint 恢复到首屏。Windows 506 项、WSL 499 项通过，覆盖下拉选择、手动添加、排序和取消。125% 中文深色样本中刷新按钮与原版同宽，位置仍相差约 4×3 个物理像素。默认主色经本机显示器 ICC 原色矩阵换算后与原版截图一致，尚未验证其他显示器，保留跨平台主题值。
- 连接编辑器协议栏复用分段控件，支持方向键和键盘焦点描边。RDP 和 VNC 剪贴板标签与密码框左沿对齐。Windows 506、WSL 499 项通过。原生截图验证 RDP 图标、选中背景与蓝色焦点描边，圆角和字重仍有细节差异。26 组深色样本中会话安全、配置同步、应用更新、日志、关于仍有明显布局差异。
- 日志页根据内容区宽度 420px、660px 分成一至三列，恢复目录卡片、基础日志说明和全部 15 个诊断分类。关于页恢复版本、字体许可和开源致谢卡片，保留 GPUI 运行环境与原生依赖。Windows 506 项、WSL 499 项及 Windows 原生截图通过，验证分类偏好独立、三种列数和许可标题左对齐。会话安全、配置同步和应用更新仍有较明显布局差异。
- 会话安全页恢复主密码和备份密码卡片，未设置和未输入主密码时禁用锁定选项。同步页恢复带图标的标签、双栏配置和手动同步卡片。应用更新恢复检查方式、通道与线路卡片，保留更新模式门控。Windows 508 项、WSL 501 项通过，Windows 原生截图覆盖两种模拟更新模式。125% 下更新控件右沿仍偏右约 9 个物理像素，未测试真实更新或远端备份。
- 设置页按实际纵向溢出预留 8 个逻辑像素，覆盖窗口变矮及恢复。Windows 125% 中文深色下，14 组设置截图右沿均比原版靠左 1 个物理像素，消除了其中 10 组原先向右 9 像素的偏差。Windows 509 项、WSL 502 项及 Windows 原生截图通过。
- 工作模式使用整卡单选，与 MCP 权限卡片共用圆形标记。按原版还原预览标签、终端线条、信息块及 640px 单列断点。Windows 510 项、WSL 503 项及 Windows 原生截图通过。125% 中文深色下默认卡片下沿仍偏低约 6 个物理像素，文案与边框存在差异。
- 工作模式与概览提示恢复原版负上边距，125% 中文深色默认卡片下沿差约 1 个物理像素。概览排序卡片补齐说明、手柄与 10px 间距，排序按钮悬停或键盘聚焦时显示，点击排序不会改变显示开关。Windows 511 项、原生截图通过。WSL 菜单测试首次未找到弹窗，单测及全量 504 项复测通过。
- 连接编辑器新增服务器高级、文件区域、网络与代理、终端、重连与保活、日志六组原生截图和选中态断言。监控卡片按 900px、420px 断点切换三、二、一列。SSH 退格键按会话逻辑显示，保留旧配置。125% 中文高级提示用字号近似字距，末段恢复四行，边框差约 4 个物理像素。Windows 512 项、WSL 505 项及原生截图通过。网络与代理的接口说明和选择器仍需对齐。
- 网络与代理页恢复线路策略上方标签、全宽下拉框和按线路来源显示的继承提示。同步新建和编辑状态的保存说明、共享隧道默认选项。Windows 513 项、WSL 506 项和原生截图通过。125% 中文深色下线路策略右沿已对齐，代理和隧道控件纵向仍高约 4–5 个物理像素。未连接真实代理或隧道。
- 文件传输页按方向文案预留复制按钮宽度，工具条按钮和下拉框复用中文 125% 小字号规则，双栏标题背景跟随面板圆角。Windows 513 项、WSL 506 项、原生截图通过。宽窗 100% 和 125%、窄窗 125% 下切换方向不移动控件。原版 125% 中文深色复制按钮宽约 113 个物理像素，GPUI 约 114，禁用态底色仍有差异。
- 文件传输复制按钮按原版分别使用 55% 禁用和 80% 加载透明度。Windows 原生截图实测底色为 #1F4479 和 #235AA7，允许混合舍入误差 1。禁用色经本机 ICC 矩阵换算为 #274378，原版截图为 #294378。Windows 513 项、WSL 506 项通过，加载期间保持按钮禁用、位置和尺寸不变。
- Linux 实际窗口改用灰度抗锯齿。新增独立 Xvfb 原生截图测试，读取模拟库的 X11 窗口，覆盖 8 个工作区和 13 个设置页。1280×820 中文深色下，设置标题、外观与主题、选中导航区域亮像素的红蓝差超过 10 的数量分别由 248、346、351 降至 0，保留中间灰度。Windows 513 项、WSL 506 项以及两端单独执行的截图测试通过。Linux 使用 Mesa 软件渲染，未覆盖实体显卡及 Wayland。
- 外观页改用连续描边，修正主题预览圆角和应用图标间距。九种图标按物理尺寸缩小并缓存，125% 下为 50px。Windows 514 项、WSL 507 项及两端原生截图通过。原版部分图标更柔和，右侧位置仍有数像素差异。
- 主题自定义补齐中英文说明、名称占位和英文保存文案，按原版标题下方 4px、工具栏上方 18px 排版。125% 中文深色保存按钮由偏低 7 个物理像素变为偏高 1 个，右侧对齐。1440、760、680 宽度测试及 Windows 514 项、WSL 507 项、两端原生截图通过。
- AI 和 MCP 说明按当前字体限制为 64ch，服务商卡片调整内距并允许换行，权限矩阵按原版使用 30px 表头和 31px 最小行高。125% 中文深色下 AI 卡片上沿差 1 个物理像素，MCP 换行一致，表格整体偏上约 6 个物理像素，选中卡片偏亮。Windows 514 项、WSL 507 项、两端原生截图通过。
- 连接默认值监控区右内边距恢复 12px，复用原版拖动图标，编辑器和默认值共用 26px 重置按钮。125% 中文深色下三列右侧对齐，重置按钮宽差约 1 个物理像素，仍偏低约 4 像素，拖动圆点偏粗。编辑器 901/900/420 宽度布局、Windows 514 项、WSL 507 项及两端原生截图通过。
- 终端显示说明独立排版，保留 GPUI 原生渲染说明。快捷键恢复 64ch 提示、分组边框与底部间距。125% 中文深色下字重、行高、渲染器下拉框上下沿对齐，回看行数偏高 2 个物理像素。快捷键第一组四行、第二组前三行分别偏高 1、2 个物理像素。Windows 514 项、WSL 507 项及两端原生截图通过。
- 网络与代理分组间距按物理像素取整，重连选项设置最小高度，超时与保活标签合并计算行高和下间距。Windows 125% 中文深色下线路、代理和隧道下拉框内部上沿偏高 2 个物理像素，连接超时与保活间隔分别偏高 2、3 个。Windows 514 项、WSL 507 项和两端截图测试通过，Linux 截图未覆盖独立编辑器。

### 2026-12-30 独立窗口、弹窗与会话内工具

- 设置面板按钮在内容层设置字号，跟随界面缩放和语言规则。退出确认和独立表单共用操作按钮。Windows 中文深色下校验取消、最小化和退出悬停色。托盘不可用时保留最小化行为。
- 新建命令调整字段比例、参数工具栏和底栏回车选项。私钥导入复用确认框并保留来源切换、输入遮罩、文件选择和提交校验。
- 在 apps/gpui 下单独运行 `cargo test --locked workspace_surfaces -- --ignored --nocapture`。Linux 使用隔离的 24 位 Xvfb，设置 `FILETERM_TEST_XVFB=1`。覆盖独立窗口、私钥和文件夹、SSH 选路、SSH 文件与命令及隧道、SFTP 菜单、VNC 和 RDP 画面及显示、文本和剪贴板弹层。远程桌面使用 1280 × 720 测试图，协议握手、远端输入和真实剪贴板传输未验证。
- 本机 84 个状态中 74 个具备原版和 Windows 图，50 个同时具备 Linux 图。仅统计截图可用性。原版 SFTP 原生菜单未捕获。SSH 选路仍缺默认、标签、服务器策略编辑和切换记录。代理和隧道表单、桌面工具栏、状态栏和命令行号仍需对齐。

## 共享 Rust 运行时

- 三端业务命令、会话、传输、存储和运行时已移入 [fileterm-runtime](../../../crates/fileterm-runtime/src/lib.rs)。GPUI 的本地依赖名仍为 `fileterm_lib`，直接解析到共享库。Tauri 使用原库名作为应用入口，向旧调用方重新导出共享类型。两端不重复编译同一份源码到不同模块。
- Tauri 的命令注册、IPC 通道、窗口与退出确认留在应用中。Web 的路由、登录和文件响应仍位于 `apps/tauri/src-tauri/src/web`。共享库保留按功能开关编译的原生平台集成。图标、启动器模板及更新公钥仍引用现有应用资源。
- 三份 Cargo.lock 随版本同步。共享库独立执行测试覆盖原服务层，应用端执行 CLI、IPC 合约与 Web 测试。代码回退需同时恢复路径、Cargo 清单及锁、测试入口、CI 与 Docker 构建上下文。持久化格式未变。
- 2026-12-30 回归覆盖 Windows GPUI、WSL Ubuntu 下的 GPUI（含 Xvfb 帧测试）、Linux Tauri 全目标编译检查和 Web 服务及合约测试。Web 下载测试曾超时一次，保持原断言和超时值连续复测通过。Docker 镜像、macOS、真实远程会话及用户数据库仍待实测。

第 39 批核对 [macOS 子窗口快捷键与退出置前](../../quality/gpui-parity/lock-screen.md#子窗口快捷键)，三端实机仍待补齐。

第 40 批对照[终端右键、日志、串口和缩放](../../quality/gpui-parity/terminal-controls.md)，录制四组双端状态。原生保存框筛选与重名策略按 3.16 单列。

第 41 批补充[原生保存与桌面截图](../../quality/gpui-parity/native-save.md)。三端系统面板和跨操作队列仍待验证。

第 42 批记录[远程桌面工具栏并发与剪贴板](../../quality/gpui-parity/desktop-session.md)，首帧重建时序另列 6.17。

第 43 批核对[首帧重试、离线重连和显示配置](../../quality/gpui-parity/desktop-session.md#617-重连后的首帧与后台帧)，新增六组状态对照。混合 DPI、真实断线与三端验收见[路径清单](../../quality/gpui-parity/paths.md)。

第 44 批补充[双屏视图、显示请求与会话统计](../../quality/gpui-parity/desktop-session.md#621-匹配本机显示器)。Linux 枚举、失败重试与实机验证保留在[路径清单](../../quality/gpui-parity/paths.md)。

第 45 批补充[显示器枚举、弹层回焦与音量](../../quality/gpui-parity/desktop-session.md#623-linux-显示器枚举)，嵌套下拉与三端实机继续见[路径清单](../../quality/gpui-parity/paths.md)。

第 46 批核对[桌面设置与重连队列](../../quality/gpui-parity/desktop-session.md#626-设置中的下拉菜单)，补充编辑器二级菜单到[路径清单](../../quality/gpui-parity/paths.md)。

第 47 批核对[文件编辑器菜单与快捷键](../../quality/gpui-parity/file-editor.md)，偏移跳转和查找选项单列到[路径清单](../../quality/gpui-parity/paths.md)。

第 48 批沿编辑器搜索菜单核对行列和字符偏移跳转，见[入口及验证范围](../../quality/gpui-parity/file-editor.md)。高级搜索和跨平台回归仍待查。

第 49 批修复查找预填和选项快捷键。[查找替换审计](../../quality/gpui-parity/file-editor.md)确认选区范围、保留大小写和历史面板仍有缺口。

第 50 批接入[选区替换和历史面板](../../quality/gpui-parity/file-editor.md)，补充删除选区、撤销和忙碌保护测试。正则方言与多选区复核见 4.20。

第 60 批补齐云冲突重试、数据库写满、系统菜单及 Unicode 路径的源码核对。后续按[未验证分支](../../quality/gpui-parity/paths.md)补证据，真实设备单列。

第 59 批核对[正则、探测、同步覆盖和退出恢复](../../quality/gpui-parity/paths.md)，新增两组查找状态。

第 58 批核对[画板移除、工具结果和云备份切换](../../quality/gpui-parity/paths.md)，新增四组 S3 和一组代理失败预览。

第 57 批核对[历史草稿与审批取消](../../quality/gpui-parity/providers.md)和[云备份密码缺失](../../quality/gpui-parity/lock-screen.md)，补两组对照。

第 56 批核对[密码移除和重置](../../quality/gpui-parity/lock-screen.md)与[本地对话删除](../../quality/gpui-parity/providers.md)，新增八组并排预览。生成中删除与云端恢复另验。

第 55 批核对[画板删除](../../quality/gpui-parity/topology.md)、[选区替换](../../quality/gpui-parity/file-editor.md)和[更新退出](../../quality/gpui-parity/lock-screen.md)，新列安全、AI 和画板深层路径。

第 54 批核对[正则与重做](../../quality/gpui-parity/file-editor.md)、[退出与断点恢复](../../quality/gpui-parity/lock-screen.md)，余 4.24、8.08、9.03。

第 53 批核对[全部替换与原选区](../../quality/gpui-parity/file-editor.md)、[退出重入和传输持久化](../../quality/gpui-parity/lock-screen.md)。继续跟踪 4.23、8.07 和 9.03。

第 52 批核对[正则断言与替换](../../quality/gpui-parity/file-editor.md)和[托盘退出时的多编辑器确认](../../quality/gpui-parity/lock-screen.md)。后续分支见 4.22、8.06。

第 51 批核对[多选区、零宽匹配与折叠导航](../../quality/gpui-parity/file-editor.md)，新增首行选区和行首断言对照图，剩余正则方言与大文件边界见 4.21。
