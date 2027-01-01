# FileTerm 界面区域对比

在[区域索引](index.html)或[控件圆角预览](form-control-radius.html)顶部选择 Tauri、GPUI 或左右对比。对比模式左侧为 Tauri，右侧为 GPUI。两页共用 [preview.js](preview.js)，可离线打开。筛选框支持中文名称和场景 ID。切换客户端保留当前筛选、深浅色和按钮形状。点击图片可查看原图。

## 自定义控件

[GPUI 自定义控件预览](custom-controls.html)覆盖[复核清单](../gpui-control-review.md#余下调用)中的 38 处应用内专用实现，分为 29 组局部截图。其中 14 组可与现有 Tauri 截图左右对照。其余只展示 GPUI。计数按构造位置去重，不含系统菜单和同名数据对象。点击局部打开原图，图下列出源码文件和行号。

[文件区公共控件](custom-controls.html?shared=files)单独列出路径、筛选和传输路径的三个调用点。[锁屏对比](custom-controls.html?client=compare&q=custom-lock)使用 Tauri 实际锁屏和 GPUI 的设置预览，两端都展示可用的箭头按钮。Tauri 仅填入合成文本，不提交解锁请求。运行 `node apps/tauri/tests/browser/capture-dialog-previews.mjs --lock-only` 可检查箭头和密码框的计算圆角并只更新四张 Tauri 锁屏截图。

[预览清单](custom-controls.js)以原图宽高的百分比标记局部范围。新录的 17 个场景使用合成数据和隐藏的 Windows GPUI 窗口，远程桌面不连接真实主机。复用区域索引的截图无需重复录制。在仓库根目录按需重录一套，核对后将该目录中的 PNG 复制到对应的 `custom/gpui/<variant>/`。

```powershell
$env:FILETERM_CUSTOM_PREVIEWS_ONLY = '1'
$env:FILETERM_PREVIEW_VARIANT = 'dark'
try {
    cargo test --manifest-path apps/gpui/Cargo.toml --locked dialog_previews -- --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw "截图失败" }
    Get-ChildItem "apps/gpui/target/custom-previews/$env:FILETERM_PREVIEW_VARIANT"
} finally {
    Remove-Item Env:FILETERM_CUSTOM_PREVIEWS_ONLY, Env:FILETERM_PREVIEW_VARIANT
}
```

## 对照范围

- Tauri 的 479 组场景各有深浅色与胶囊、经典圆角四种组合，共 1916 张。
- [连接身份与凭据](index.html?client=compare&q=auth-)共 43 组。两端用[合成连接](../../../apps/gpui/src/visual/auth_regions.json)展示 SSH 重新验证、窄窗、清除中、清除后、SFTP 草稿、密码与 OTP、RDP 证书与安全模式、VNC 剪贴板、Telnet 和串口密码。SSH 写入等待与完成使用固定状态，显示密码只填入公开示例文本。持久化另见[临时库测试](../gpui-parity/editor-trust.md)。
- [SSH 运行时隧道](index.html?client=compare&q=session-tunnel-delete-)对比删除确认、提交中和失败。
- [代理与隧道](index.html?client=compare&q=home-proxy-)共 18 组。含独立隧道停止请求、停止中、操作失败、启动错误、右键菜单、搜索、空结果、关联复核、返回选择与删除失败。
- [密钥管理器](index.html?client=compare&q=home-keys-)共 17 组。对照列表、可删除与引用中两种菜单、删除确认和失败反馈、文件夹右键、行内重命名、展开、空目录、新建、重名、删除与冲突、修改备注、文件导入、重复文件提示和文本导入。只用[合成元数据](../../../apps/gpui/src/visual/key_regions.json)，不执行真实删除。另外两组独立弹窗 [key-import](index.html?client=compare&q=key-import) 和 [key-note](index.html?client=compare&q=key-note) 使用相同的 Servers 分类和 production-api 备注。
- [SSH 登录](index.html?client=compare&q=ssh-login)共 23 组，覆盖受限登录、密码显隐、认证错误、私钥选择与二级导入弹窗。另见[连接编辑器的旧路径迁移](index.html?client=compare&q=auth-ssh-migrate)。文件和导入结果来自[合成样本](../../../apps/gpui/src/visual/login_regions.json)。
- [串口连接与终端](index.html?client=compare&q=auth-serial)是以上场景中的 16 组，包含设备枚举、失败与身份变化、平台限制、半双工、线路状态、节流、文件上限与三种重连模式。两端使用同一份合成设备列表。未操作系统设备。
- [传输详情与会话底栏](index.html?client=compare&q=tasks-)包含文件夹、未知大小、暂停与终止、继续与丢弃、历史筛选与清理、清理失败后的强制确认、校验与收尾，以及 MCP 跳板和 CLI 连接中的底栏。双端使用[相同任务](../../../apps/gpui/src/visual/transfer_regions.json)，在命令发出前保持忙碌状态。会话底栏按组件边界截取，宽 1060、高 24 个逻辑像素。
- [首页](index.html?client=compare&q=home-)可看最近连接按钮悬停和空列表的快速操作悬停、键盘聚焦。[调用记录](index.html?client=compare&q=home-call-)可看列表、键盘打开详情、滚动到参数、调用失败与复制失败重试。两端共用[合成记录](../../../apps/gpui/src/visual/record_regions.json)。macOS 离屏预览不含 AppKit 绘制的原生窗口按钮。
- [后台会话](index.html?client=compare&q=home-background)共用[会话样本](../../../apps/gpui/src/visual/background_regions.json)，展示来源与状态、按用户名筛选、无匹配、状态降序和关闭确认。[外部审批](index.html?client=compare&q=home-approval)共用[审批样本](../../../apps/gpui/src/visual/approval_regions.json)，展示风险勾选前后、提交中和 CLI 危险操作。没有发起真实连接或提交审批。
- [连接管理器](index.html?client=compare&q=connection-manager)和[命令管理器](index.html?client=compare&q=command-manager)使用[同一份目录和条目](../../../apps/gpui/src/visual/manager_regions.json)。独立窗口的内容区为 1040 × 680 逻辑像素。
- [连接配置](index.html?client=compare&q=profile-)有 16 组。包括标签候选与选中、连接对象与厂商、低占用说明、关闭跟随后改路径、SSH Config 手填与选择、滚动到认证区、切换 SFTP 与 FTP、隐式 FTPS 与主动模式。两端共用[虚构的连接和别名](../../../apps/gpui/src/visual/editor_regions.json)。Tauri 用 macOS 原生下拉，图中展示选中后的结果，未截取系统菜单。
- [连接导入](index.html?client=compare&q=connection-import)从独立管理器打开，展示跳过、覆盖、另存、清空勾选、仅无效项、提交中、滚动到底和 600px 窄窗。两端共用[合成连接](../../../apps/gpui/src/visual/import_regions.json)，提交图仅展示等待状态。
- [管理器的 28 个操作状态](index.html?client=compare&q=manage-)分为[连接](index.html?client=compare&q=manage-connection-)和[命令](index.html?client=compare&q=manage-command-)。从右下角展开操作到新建文件夹，从侧栏右键到重命名，从展开分组到悬停编辑、右键删除、失败和重试提交，再到排序、跨列检索和空结果。两端都用隔离数据，删除提交图冻结在等待阶段。原版删除提示中的递归删除说法与实际服务行为不符，详见[操作记录](../gpui-parity/manager-actions.md)。
- [工具标签](index.html?client=compare&q=tool-)共十组。文件传输对照从首页和 SSH 文件面板打开、悬停返回与选中同名覆盖。版本控制对照本地空页、悬停返回、重复打开、SSH 断开和展开传输任务后筛选来源与状态。两端复用[合成会话](../../../apps/gpui/src/session/fixture.json)，不读取本机文件或真实工作副本。
- [Git 与 SVN 工作区](index.html?client=compare&q=version-)筛选出 25 组，含工具标签中的 6 组。其余 19 组两端读取[相同的工作副本、提交记录和仓库目录](../../../apps/gpui/src/visual/version_regions.json)，覆盖本地与 SSH、并排与单栏差异、半选、冲突操作、历史与展开详情、文件预览、检出和导出。
- [SVN 命令行工具](index.html?client=compare&q=version-svn-cli)演示连接失败时缺少本机工具、安装中、失败可重试、已安装可重连和手动安装。两端均模拟包管理器响应。
- [SVN 连接](index.html?client=compare&q=connection-svn)可看新建表单和编辑仓库地址时的凭据提示。[图标主题](index.html?client=compare&q=settings-file-icons)可核对两项独立设置和互换后的结果。文件区域和[版本控制下拉菜单](index.html?client=compare&q=settings-file-icons-vcs-open)展开时，Tauri 对照图使用 Linux 的自绘菜单分支。macOS 原生菜单由系统绘制，不在网页截取范围内。
- [文件编辑器](index.html?client=compare&q=file-editor-)对照读取失败、编码列表、重试中、未保存、保存中、失败和放弃修改的二次确认。
- [命令模板参数栏](index.html?client=compare&q=session-command-param-)对照空值、输入、清空和多参数溢出。
- [终端查找](index.html?client=compare&q=workspace-find-)与[分屏](index.html?client=compare&q=workspace-pane-)覆盖右键、匹配、无结果、分隔线与窗格内查找。
- [长下拉菜单末项](index.html?client=compare&q=dropdown-last-visible)使用 40 项合成选项。Tauri 强制使用自绘菜单，GPUI 打开后切换到 125% 显示缩放。按 End 后底部仍显示原选项，按 Enter 才提交。
- [快捷键关闭标签](index.html?client=compare&q=workspace-close-)对照连接中、活跃连接和最后一个连接。英文场景中 GPUI 在弹窗打开后切换语言，Tauri 直接渲染对应英文状态。两端保留各自的实际弹窗高度。
- [网络设备多行粘贴](index.html?client=compare&q=workspace-paste-)对照默认等待、取消等待、未识别提示符和写入失败。只使用合成文本，未写入设备。
- [SSH 文件菜单](index.html?client=compare&q=workspace-file-)使用合成会话，悬停展开[压缩下载](index.html?client=compare&q=workspace-file-archive)和[打包上传](index.html?client=compare&q=workspace-file-upload)，不会传输文件。菜单截图保留底部 24 个逻辑像素的传输栏，避免裁掉最后一项。
- [AI 设置八组对比](index.html?client=compare&q=settings-ai)使用本地样例 Local，覆盖自动识别、手动预算与图片输入、模型列表、已保存密钥、清除与撤销、HTTP 警告、测试中、删除确认及提交中。测试和删除请求均由模拟接口接管。
- [MCP / CLI 八组对比](index.html?client=compare&q=settings-agent)覆盖审批策略、完全访问警告、空列表和指定连接授权、MCP 客户端、注册配置、CLI 调用与复制反馈。两端读取[同一份模拟检测结果](../../../apps/gpui/src/visual/agent_regions.json)，不启动客户端。
- [连接反馈对比](index.html?client=compare&q=连接%20·)覆盖底栏保存成功和测试失败气泡。使用合成主机与错误，不连接服务器。
- 在[左右对比](index.html?client=compare)中筛选“SSH 底部区域”，可查看文件、命令预览、临时编辑和隧道。两端共用[合成会话](../../../apps/gpui/src/session/fixture.json)，截取工具栏和面板内容。[列表样本](../../../apps/gpui/src/visual/session_regions.json)覆盖命令分类、选中预览、运行中和已停止的隧道，另有命令库、临时历史及隧道为空时的截图。截图等待切页遮罩消失。两端录制范围为 1048 × 427 逻辑像素，Windows 125% 缩放时原图为 1310 × 534 像素。
- GPUI 有 478 组直接对应截图，共 1912 张截图。另一个入口为控件圆角合集。GPUI 与对比模式用代理表单作入口，点击可查看 6 类共 41 组控件与交互状态，含编辑器未保存、保存失败和放弃确认。Tauri 模式保留可交互的 HTML 示例。
- 本轮补录备份密码、单项和多项敏感输入、sudo 密码、同名文件处理与错误详情。备份密码采用当前的本机保存流程，保存后手动重试同步。敏感输入多行 JSON 为兼容预览，当前 MCP 请求逐字段提交。错误详情由工作区错误通知打开，重新加载只请求工作区快照。文件冲突使用文件面板已加载的同名文件，保留默认跳过策略和整批确认。
- 场景计数仅表示有预览。两端的示例数据、语言、焦点、设置条目和滚动位置可能不同。GPUI 的 AI 对话区截取原生侧栏。Tauri 的模板为独立画布。真实协议交互和系统窗口外框需另测。
- 独立设置窗口和内嵌设置页共用合成的 Windows Shell 检测结果与安全配置标记。MCP 审批预览用模拟请求勾选风险提示，未提交审批。

## 服务器管理与设置

在[左右对比](index.html?client=compare)中筛选 `server-`，可查看总览卡片、列表、选中节点的拓扑画板、节点移除与连线删除确认、回看与鼠标操作、本地 Shell、已配置密码的会话安全页，以及应用更新的“已是最新版本”和“发现新版”两种状态。两端共用[合成主机和设置样本](../../../apps/gpui/src/visual/server_regions.json)。对照范围为标签栏下方的 1280 × 756 逻辑像素，包含主机导航、详情和页脚。样本仅提供密码是否存在的标记，不包含密码，也不连接主机。

另有删除连线保存失败场景。macOS 用 `cargo test --manifest-path apps/gpui/Cargo.toml --locked mac_topology_removal_previews -- --ignored` 录制三个拓扑弹窗，Tauri 用 `--only server-topology-link-failed` 单独录制失败场景。Windows 仅重录其余十组时，GPUI 可设置 `FILETERM_SERVER_PREVIEWS_ONLY=1`，录制后移除。Tauri 可用 `--only server-overview server-list server-topology server-topology-node-remove server-topology-link-remove server-scrollback server-shell server-security server-updates server-update-available`。独立窗口的 `settings-local-terminal`、`settings-security`、`settings-security-actions` 和 `settings-updates` 需另外录制。应用更新截图使用合成状态，独立设置窗口展示尚未检查的状态，录制过程中不访问发布页或下载更新。

## SSH 工作区、主机工具与 AI

在[左右对比](index.html?client=compare)中筛选“SSH 工作区”“SSH 交互”“主机工具”或“AI 助手”。[Tauri 录制入口](../../../apps/tauri/tests/browser/fixtures/workspace-preview.tsx)和 [GPUI 录制入口](../../../apps/gpui/src/visual/dialogs/workspace.rs)共用[分屏树、对话与工具回包](../../../apps/gpui/src/visual/workspace_regions.json)。预览使用合成数据，不发起 SSH、Docker 或模型请求，也不提交删除操作。

| 入口            | 已覆盖                                                                                                            | 对照结论                                                                                                                                                      |
| --------------- | ----------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| SSH 工作区（6） | 连接中、已连接、收起监控、左右分屏、右侧再上下分屏、同时打开 AI 与工具                                            | 录制标签栏下方和传输栏上方的 1280 × 720 区域。连接中用刷新状态固定 Tauri 遮罩。GPUI 检查终端与文件区边缘、44 像素的收起栏、右侧上下等高及 AI 贴边。           |
| SSH 交互（8）   | 本地路径聚焦、远程筛选聚焦、SFTP 能力、文件区域模式下拉框、远程目录右键菜单、命令发送范围、选择会话、进程命令悬停 | 两端将 SFTP 场景的文件区拉高至 320 像素，露出全部能力项。命令发送范围向上展开，进入“选择会话”后才出现清单。目录菜单保留 GPUI 的上级目录、全选和默认目录入口。 |
| 主机工具（10）  | 服务、容器、进程、tmux 的列表和第一行详情，容器 sudo 授权与最近 200 行日志                                        | GPUI 保留进程命令脱敏。详情和日志使用模拟查询结果，未执行服务器操作。                                                                                         |
| AI 助手（3）    | 模拟已配置模型的两条消息及代码块、会话历史、删除确认                                                              | 两端加载相同对话。历史记录的删除入口可见性、模型选择和部分图标仍有差异。                                                                                      |

- [Tauri 布局计算](../../../apps/tauri/src/renderer/app/app-shell-utils.ts)与 [GPUI 侧栏](../../../apps/gpui/src/session/wings.rs)都优先压缩侧栏的额外宽度，监控展开最小 220，AI 最小 340，中央常规宽度下限为 430。Tauri 在紧凑窗口中将中央区下限降到 400。GPUI 的[文件区高度](../../../apps/gpui/src/session/layout.rs)与原版同样支持默认 30%、上限 70% 及吸附。原版按页面元素定位，GPUI 按侧栏预设位置计算，隐藏监控项后仍需实测。
- 在“SSH 工作区 · 连接中”对照中文和英文标点。Windows 上用原版 xterm 的默认字体栈测得英文为 Consolas，中文为新宋体（NSimSun）。[GPUI 终端](../../../apps/gpui/src/ui/terminal/paint.rs)和[输入法预编辑](../../../apps/gpui/src/ui/terminal/input.rs)共用终端字体。手动指定代码字体后沿用该字体及其回退顺序。
- 默认字号 12px、行高 1.05 时，Windows 下 Consolas 的字格宽约 6.598 逻辑像素，100%、125%、150%、200% 缩放的行高依次为 14、18、22、29 物理像素。切换到 JetBrains Mono 后，100% 下应为 7.2 × 16 像素。检查时用原图和相同缩放倍率，左右预览会等比缩小两张截图。
- [GPUI 分屏](../../../apps/gpui/src/session/panes.rs)按整个终端区分配权重，除去 8 像素分隔条后，各 SSH 窗格在内部为命令栏留空间。本地窗格不需要这段留白。
- [GPUI 主机工具](../../../apps/gpui/src/session/wings/tools.rs)与 [Tauri 工具栏](../../../apps/tauri/src/renderer/features/layout/host-tools-wing.css)共用各自的主窗口。GPUI 在屏幕可用时向右扩展，保留 8 像素分隔区和 17 × 42 的收起按钮。最大化或全屏时在现有边界内分配。组合图直接截取同一帧，默认展开宽度为 1608。跨屏拖动和操作系统贴边仍需实测。
- 在 `workspace-ai` 中，中央区域宽 692 像素。Tauri 保留“文件传输”和 SFTP 版本选择。GPUI 的[文件工具栏](../../../apps/gpui/src/session/files/toolbar.rs)在总宽不足 720 时只显示传输图标，远程栏宽度不超过 430 时隐藏协议选择器。两端窄屏下仍有差异。
- 文件工具栏的原生 title 提示需手动悬停检查。长进程命令使用应用内提示，已单独录制。
- 重录上述 27 组及服务器管理与设置的 10 组时，GPUI 可在下方重录命令前设置环境变量 `FILETERM_WORKSPACE_PREVIEWS_ONLY=1`，录制后移除该变量。Tauri 可用 `--only` 指定场景 ID。

- 仅检查主机工具和工作区关联控件时，设置 `FILETERM_HOST_TOOLS_PREVIEWS_ONLY=1`，录制后移除。该模式只录 18 组，包含文件提权、容器授权、菜单、连接把手及主机工具详情。Tauri 可用 `--only container-sudo workspace-file-mode`。
- 参见[公共控件调用复核](../gpui-control-review.md)。在[区域索引](index.html?client=compare#container-sudo)搜索 `container-sudo` 对照密码框、登录用户与授权范围。两端使用相同的合成登录名。

## 弹窗首帧检查

静态截图只反映弹窗最终位置。Tauri 公共弹窗原位淡入并轻微缩放，GPUI 窗口内弹窗按约定直接显示和关闭。普通弹窗和确认框共用 [ENTRANCE](../../../apps/gpui/src/ui/confirm.rs)，避免组件库默认的从顶部滑入。

在 `apps/gpui` 运行 `cargo test --locked ui::confirm::tests`。测试在模拟窗口中启用动效后，检查取消按钮首帧和 500 毫秒后的位置与尺寸一致，再验证回车不会误触主操作。

## SSH 底部区域的动态检查

对照“SSH 工作区”的连接中、已连接和收起监控三张图。[Tauri 监控遮罩](../../../apps/tauri/src/renderer/features/system/monitoring-overlay.css)和 [GPUI 侧栏](../../../apps/gpui/src/session/sidebar.rs)从侧栏顶部往下 78 px 处开始覆盖仪表，露出地址栏。启动、恢复和 SSH 重连时，12 px 加载环每 800 ms 转一圈，减少动态效果时保持静止。收起后只显示异常标记，手动停止时隐藏标记。GPUI 保留 92% 不透明度，缺少 CSS 的 2 px 背景模糊。

[原版文件管理器](../../../apps/tauri/src/renderer/features/files/file-manager.tsx)在工作区挂载时展示 240 ms 遮罩，底部切换文件、命令和隧道时展示 180 ms。重复点击当前项不重播。连接中或整区刷新时，遮罩覆盖内容并保留工具栏。单侧读目录时仅覆盖对应栏。

[GPUI 切换测试](../../../apps/gpui/src/session/files/tests.rs)使用模拟时钟检查边界、快速切换、返回工作区和点击拦截。Windows 下在 `apps/gpui` 运行 `cargo test --locked workspace_surfaces -- --ignored --nocapture`，对照 `target/frames/ssh-commands-loading.png` 与 `ssh-commands.png`。GPUI 使用半透明背景，没有复刻 CSS 背景模糊。

[日志保存与断线](index.html?client=compare&q=workspace-log-)使用合成消息和示例路径。[串口清空与复位](index.html?client=compare&q=workspace-serial-)从工具栏点击进入确认框，不操作设备。GPUI 对应录制用例为 `mac_region_previews_log_status` 和 `mac_region_previews_serial_controls`。

## 原索引之外的窗口

从 GPUI 的弹窗调用处反查，以下场景也需要单独的双端基准。它们没有计入上面的 479 组。

| 入口                                                                                                                     | 待录场景                                                                               |
| ------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------- |
| [AI 助手](../../../apps/gpui/src/session/copilot/messages.rs)                                                            | 模型流式中断、工具执行审批、上下文授权、孤立会话历史                                   |
| [主机工具](../../../apps/gpui/src/session/host_tools/actions.rs)                                                         | 主机操作确认。容器提权已收录为 `container-sudo`                                        |
| [终端粘贴](../../../apps/gpui/src/session/terminal/paste.rs)与[串口控制](../../../apps/gpui/src/session/serial/lines.rs) | 逐行粘贴。串口清空与复位确认已收录                                                     |
| [密钥管理](../../../apps/gpui/src/library/key_folders.rs)与[拓扑](../../../apps/gpui/src/topology/details.rs)            | 密钥文件夹行内编辑。拓扑删除确认与保存失败已收录                                       |
| [会话安全](../../../apps/gpui/src/settings/security.rs)                                                                  | 锁屏后迟到响应。需使用隔离数据                                                         |
| [文件复制](../../../apps/gpui/src/session/files/transfer/copy.rs)                                                        | 逐文件冲突策略。整批确认已收录在 tool-transfer-copy-skip 与 tool-transfer-copy-replace |

## 配色和尺寸核对

[桌面工具栏](index.html?client=compare&q=desktop-)展示共享目录、剪贴板、只读和重连，未接入真实远端。原版移除共享目录不弹确认。[锁屏](index.html?client=compare&q=security-lock-)展示聚焦和错误重试。

左右对比按两张截图的逻辑宽高共同缩放。当前 Tauri 基准按 100% 录制，GPUI 按 125% 录制。下方 macOS 命令覆盖的 328 组 GPUI 截图使用 Metal 离屏渲染，其余使用 Windows。重录时如更换显示缩放，需同步更新 [preview.js](preview.js) 中的换算比例。AI 独立画布和侧栏的范围不同，仍各自完整展示。

核对表单时，在 [GPUI 输入框](../../../apps/gpui/src/ui.rs) 和 [下拉框](../../../apps/gpui/src/ui/select.rs) 检查 36 逻辑像素的高度、10 像素的水平内边距、4 像素圆角和主题焦点色。使用 SSH 登录的认证方式和用户名检查两种控件的左右边缘，使用 SMB 共享选择和 MFA 验证码检查焦点。运行时隧道的类型下拉框占一列，名称占两列。工具栏和紧凑选择器保留独立尺寸。

依据[弹窗一致性记录](../../plans/completed/dialog-visual-consistency.md)、[通用组件规范](../../../.agents/skills/fileterm-common-components/SKILL.md)和 [Tauri 测量记录](metrics.json)核对。普通表单标题区高 44，左右内边距 16，标题字号 13，图标 16。深色下普通弹窗和命令编辑器使用弹窗底色 `#1e1e1e`，代理、隧道、连接编辑器、管理器和设置的标题区使用侧栏色 `#242424`。底栏延续正文底色，上沿使用 1 像素分隔线。浅色标题区跟随弹窗底色。文件编辑器有自己的工具栏。

代理和隧道在深色下初始尺寸为 900 × 680，浅色为 860 × 680。命令编辑器分别为 660 × 502 和 660 × 506。这里使用逻辑像素，Windows GPUI 截图按实际显示缩放保存。历史浅色截图为纯白，当前 FileTerm 浅色主题的弹窗色为 `#fafafa`，自定义主题继续读取主题色。

### 圆角

按 [Tauri 测量记录](metrics.json) 核对弹窗外框。普通表单为 16 逻辑像素，路径收藏和批量命令为 14，确认框和导入私钥为 18，窄屏确认框为 16。独立窗口的系统边框由操作系统绘制，需在对应平台另行核对。

[GPUI 截图测试](../../../apps/gpui/src/visual/dialogs.rs) 检查 SSH 登录、SMB 共享、导入私钥、运行时隧道、路径收藏、批量命令和 MCP 审批的四角，防止标题栏底色盖住外框。设置副标签的外框和选中块分别为 10 和 7，普通分段控件分别为 4 和 2。切换胶囊按钮时，这两组半径保持不变。

### 胶囊开关核对表

先查 [Tauri 圆角变量](../../../apps/tauri/src/renderer/styles/tokens/foundations.css) 和[公共按钮样式](../../../apps/tauri/src/renderer/components/common/button/button.css)，再看对应页面有没有覆盖。GPUI 在 [Palette](../../../apps/gpui/src/ui.rs) 读取 `pillButtons`。下表的单位为逻辑像素。

| 类型                               | 开启     | 关闭     | 核对入口                                                                                                                     |
| ---------------------------------- | -------- | -------- | ---------------------------------------------------------------------------------------------------------------------------- |
| 文字操作及图文操作 `action_button` | 胶囊     | 4        | 保存、取消、测试、连接、确认、退出、添加隧道、命令操作、导入私钥、清除指纹、刷新网卡和设备、代理关联、网络工具栏的用户和刷新 |
| 设置操作 `action_button`           | 胶囊     | 4        | 保存和删除主题、导入字体、AI 配置操作、同步、安全设置和更新检查                                                              |
| 指定的图标操作 `icon_button`       | 12       | 4        | 路径收藏星标与行内操作、跳板机操作、隧道刷新、拓扑添加、锁屏提交、MCP 复制、更新线路移除与取消                               |
| 独立样式                           | 保持原值 | 保持原值 | 输入框、下拉触发器、分段选项、菜单项、命令参数标签、窗口控制键、文件编辑器状态栏、远程桌面工具栏、连接抽屉选项               |

例如[路径收藏](../../../apps/tauri/src/renderer/features/files/path-bookmarks-button.css)的星标走图标圆角，[远程桌面工具栏](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.css)的图文按钮固定 6，[文件编辑器](../../../apps/tauri/src/renderer/styles/features/file-editor.css)的编码、换行和语言选择固定 4。检查切换前后文字基线、按钮宽高和交互区域是否一致。

### 颜色与状态

对照 [Tauri 语义色](../../../apps/tauri/src/renderer/styles/tokens/semantic.css) 核对背景、文字、边框、悬停和按下状态。次按钮深色默认透明，浅色 FileTerm 主题默认底色为 `#f1f2f4`，边框透明，悬停为 `#e5e7eb`。[网络工具栏](../../../apps/tauri/src/renderer/features/system/network-connections-workspace.css)仅将静止底色改为输入框底色。公共按钮禁用时不透明度为 55%，旧式扁平按钮为 50%，确认对话框按钮为 60%。

[文件编辑器](../../../apps/gpui/src/file_editor/view.rs)用同一背景绘制行号栏和正文。以 `app.yaml` 为样本，默认深色背景为 `#181818`，当前行为 `#161b22`，普通与当前行号分别为 `#5f6875` 和 `#9faab8`。浅色按 [Tauri 编辑器](../../../apps/tauri/src/renderer/features/files/file-editor-modal.tsx) 的 Monaco `vs` 主题检查白底和蓝色行号。GPUI 使用 gpui-component 的 Editor 和本地语法高亮，行号栏与当前行交界、缩进线及折叠图标需单独核对。

### 按钮文字

对照 [Tauri 字号变量](../../../apps/tauri/src/renderer/styles/tokens/foundations.css)、[文字对齐](../../../apps/tauri/src/renderer/components/common/icon-label/icon-label.tsx)和 [GPUI 按钮](../../../apps/gpui/src/ui/button.rs)。先按系统缩放和界面缩放换算逻辑高度，再核对独立的界面字号。以 Windows 中文 125% 为例，32px 弹窗按钮在原图高 40 个物理像素，默认界面字号下文字为 12.5 逻辑像素。

在连接、代理和命令编辑器中检查页脚文字的上下留白。在路径收藏中切换收藏状态，检查图标和文字是否挤动相邻按钮。英文并排按钮共用大写字母和小写字母的基线参考，快捷键按组合键整体居中。Linux 字体后端缺少可靠的字形边界时保留原生基线。

## Tauri 总览

- [深色 · 胶囊圆角](overview-dark.png)
- [浅色 · 胶囊圆角](overview-light.png)
- [深色 · 经典小圆角](overview-dark-classic.png)
- [浅色 · 经典小圆角](overview-light-classic.png)

## 重录 Tauri 截图

在仓库根目录执行以下命令。

```bash
node apps/tauri/tests/browser/capture-dialog-previews.mjs
```

[索引测试](../../../apps/tauri/tests/renderer/region-previews.test.mjs)随 renderer 测试运行，检查所有主题和圆角组合的两端文件与索引一致。

脚本用 Vite 打包当前 renderer 组件，在 Chromium 中注入合成数据，逐一截图深浅色和两种按钮形状。它会更新四个截图目录、四份总览图与 [metrics.json](metrics.json)。

只重录某一个界面时，可传入界面 ID，例如：

```bash
node apps/tauri/tests/browser/capture-dialog-previews.mjs --only form-control-radius
node apps/tauri/tests/browser/capture-dialog-previews.mjs --only session-files session-commands session-command-list session-temporary session-tunnels session-tunnel-list
```

截图脚本需要 Python Playwright 与本机 Chromium/Chrome；可用 `PYTHON` 和 `PLAYWRIGHT_CHROMIUM_EXECUTABLE` 指定解释器及浏览器路径。

## 重录 GPUI 截图

macOS 上可重录下面 328 组场景。预览脚本先设置场景对应的平台，再应用主题字体。核对默认字体时使用同一台 Mac，保留应用的默认字体设置。两条命令分别录制 Tauri 和 GPUI。核对后将 `apps/gpui/target/dialog-previews/<variant>/` 下同名的 328 张截图复制到 `gpui/<variant>/`，四种组合均需更新。

```bash
node apps/tauri/tests/browser/capture-dialog-previews.mjs --only home-overview home-card-hover home-quick-hover home-quick-focus \
  home-call-records home-call-detail home-call-params home-call-error home-call-copy-failed \
  home-background home-background-search home-background-empty home-background-sort home-background-close \
  home-approval-pending home-approval-checked home-approval-busy home-approval-cli mcp-approval \
  sockets-listeners sockets-masked sockets-netstat sockets-denied sockets-unsupported sockets-failure sockets-loading sockets-disconnected sockets-narrow \
  tools-containers-output-busy tools-containers-output-failure tools-containers-output-empty tools-containers-output-truncated tools-containers-output-ready tools-containers-output-selected tools-containers-logs tools-containers-list-missing tools-containers-list-denied tools-containers-list-stats tools-tmux-list-missing tools-containers-auth-saved tools-containers-auth-replace tools-containers-auth-busy tools-containers-auth-failure tools-services-filter tools-containers-filter tools-processes-filter tools-tmux-attach tools-tmux-attach-busy tools-tmux-attach-error process-list process-selected process-filter process-empty process-delayed process-starting process-stopped process-disconnected process-unsupported process-narrow \
  tool-transfer-home tool-transfer-hover tool-transfer-policy tool-transfer-session tool-transfer-copy-skip tool-transfer-copy-replace tool-transfer-copy-busy \
  tool-version-home tool-version-hover tool-version-multiple tool-version-offline tool-version-tasks tool-version-filter \
  tasks-active tasks-busy tasks-recovery tasks-resuming tasks-history tasks-clearing \
  tasks-warning tasks-force tasks-discarding tasks-finalizing tasks-mcp tasks-cli \
  manage-connection-expanded manage-connection-hover manage-connection-menu manage-connection-delete \
  manage-connection-folder manage-connection-rename manage-connection-drawer manage-connection-new \
  manage-connection-search manage-connection-empty manage-connection-sort manage-connection-sorted \
  manage-command-expanded manage-command-hover manage-command-menu manage-command-delete \
  manage-command-folder manage-command-rename manage-command-drawer manage-command-new \
  manage-command-search manage-command-empty manage-command-sort manage-command-sorted \
  manage-connection-deleting manage-connection-failure manage-command-deleting manage-command-failure \
  connection-import connection-import-overwrite connection-import-create connection-import-none \
  connection-import-invalid connection-import-busy connection-import-narrow connection-import-scroll \
  connection-manager command-manager version-empty version-git-diff \
  version-ssh-diff version-git-inline version-git-history version-svn-diff \
  version-git-conflict version-svn-conflict version-git-partial version-git-expanded \
  version-svn-repository version-svn-preview version-svn-checkout version-svn-export \
  version-svn-cli-offer version-svn-cli-busy version-svn-cli-failed version-svn-cli-ready version-svn-cli-manual \
  auth-ssh-pin auth-ssh-hover auth-ssh-narrow auth-ssh-busy \
  auth-ssh-reset auth-sftp-pin auth-sftp-reset auth-ssh-clear \
  auth-ssh-undo auth-ssh-reveal auth-ssh-otp auth-rdp-general \
  auth-rdp-clear auth-rdp-pin auth-rdp-reset auth-rdp-standard \
  auth-rdp-login auth-rdp-prompt auth-rdp-nla auth-rdp-tls \
  desktop-rdp-folders-empty desktop-rdp-folders desktop-rdp-folders-busy desktop-rdp-clipboard desktop-rdp-clipboard-files desktop-rdp-clipboard-push desktop-rdp-clipboard-download desktop-rdp-screenshot desktop-rdp-screenshot-busy desktop-vnc-readonly desktop-rdp-reconnecting desktop-rdp-status-connecting desktop-rdp-status-waiting desktop-rdp-status-stats desktop-rdp-stats-standard desktop-rdp-settings desktop-rdp-settings-standard desktop-rdp-settings-readonly desktop-rdp-settings-graphics desktop-vnc-settings desktop-rdp-audio desktop-rdp-audio-muted desktop-rdp-audio-zero desktop-rdp-status-disconnected desktop-rdp-status-display desktop-rdp-status-refused desktop-rdp-status-certificate \
  security-lock-focused security-lock-invalid \
  auth-vnc auth-vnc-proxy auth-vnc-forward auth-vnc-clipboard auth-telnet auth-serial \
  auth-serial-scanning auth-serial-failure auth-serial-identified auth-serial-anonymous \
  auth-serial-manual auth-serial-software auth-serial-parity auth-serial-half \
  auth-serial-conflict auth-serial-terminal auth-serial-lines auth-serial-pacing \
  auth-serial-retry auth-serial-enter auth-serial-auto \
  session-tunnel-delete-confirm session-tunnel-delete-busy session-tunnel-delete-failure home-proxy-pending home-proxy-rejected home-proxy-stopping home-proxy-failed home-proxy-list home-proxy-menu home-proxy-active home-proxy-assign home-proxy-search home-proxy-empty home-proxy-review home-proxy-custom home-proxy-back home-proxy-delete home-proxy-tunnel home-proxy-failure home-proxy-saved home-proxy-stale \
  home-keys-list home-keys-menu home-keys-used home-keys-delete home-keys-folder home-keys-rename home-keys-failure home-keys-note home-keys-import home-keys-duplicate home-keys-text home-keys-expanded home-keys-empty home-keys-create home-keys-collision home-keys-remove home-keys-conflict key-import key-note \
  ssh-login ssh-login-jump ssh-login-jump-import ssh-login-target ssh-login-only ssh-login-kubernetes ssh-login-masked \
  ssh-login-reveal ssh-login-busy ssh-login-missing-user ssh-login-missing-password \
  ssh-login-narrow ssh-login-private ssh-login-selected ssh-login-missing-key \
  ssh-login-import ssh-login-text ssh-login-file ssh-login-duplicate \
  ssh-login-import-error ssh-login-import-busy ssh-login-imported ssh-login-existing \
  auth-ssh-key auth-ssh-legacy auth-ssh-migrate auth-ssh-keynote \
  profile-ssh profile-tags profile-tagged profile-device \
  profile-vendor profile-auto profile-low profile-paths \
  profile-alias profile-alias-manual profile-alias-chosen profile-alias-auth \
  profile-sftp profile-ftp profile-ftp-auth profile-ftps \
  connection-svn connection-svn-edit settings-file-icons settings-file-icons-open \
  settings-file-icons-vcs-open settings-file-icons-swapped workspace-file-archive \
  file-editor-dirty file-editor-find-partial file-editor-find-zero file-editor-find-class file-editor-find-optional file-editor-find-flags file-editor-find-applied file-editor-find-assertion file-editor-find-scope file-editor-find file-editor-find-missing file-editor-find-invalid file-editor-find-replace file-editor-goto file-editor-goto-line file-editor-goto-offset file-editor-menu-file file-editor-menu-edit file-editor-menu-search file-editor-menu-preferences file-editor-menu-encoding file-editor-menu-ending file-editor-menu-language file-editor-saving file-editor-failure file-editor-discard file-editor-read-error file-editor-read-options file-editor-read-busy \
  session-command-param-empty session-command-param-focus session-command-param-clear session-command-param-many \
  dropdown-last-visible workspace-close-connecting workspace-close-active workspace-close-active-en workspace-close-last \
  workspace-serial-clear workspace-serial-reset workspace-log-saved workspace-log-failed workspace-find-menu workspace-find-empty workspace-find-hit workspace-find-regex workspace-find-miss workspace-pane-divider workspace-pane-hover workspace-pane-menu workspace-pane-search \
  workspace-paste-prompt workspace-paste-timed workspace-paste-error workspace-paste-write-failed \
  workspace-file-upload workspace-file-menu connection-saved connection-test-error \
  settings-ai settings-ai-auto settings-ai-budget settings-ai-actions settings-ai-clear settings-ai-testing settings-ai-delete settings-ai-deleting \
  settings-agent settings-agent-full settings-agent-scope settings-agent-profiles \
  settings-agent-mcp settings-agent-config settings-agent-cli settings-agent-copied
cargo test --manifest-path apps/gpui/Cargo.toml --locked mac_region_previews -- --ignored --nocapture
```

Windows 桌面会话中，从仓库根目录执行。测试用临时配置、模拟会话和隐藏的 GPUI 窗口，渲染真实控件。每种组合单独运行并检查场景名唯一性和数量。输出位于 `apps/gpui/target/dialog-previews`。先核对画面再更新文档。

```powershell
Push-Location apps/gpui
try {
    foreach ($variant in 'dark', 'light', 'dark-classic', 'light-classic') {
        $env:FILETERM_PREVIEW_VARIANT = $variant
        cargo test --locked dialog_previews -- --ignored --nocapture
        if ($LASTEXITCODE -ne 0) { throw "截图失败 $variant" }
    }
} finally {
    Remove-Item Env:FILETERM_PREVIEW_VARIANT -ErrorAction SilentlyContinue
    Pop-Location
}
```

核对合成数据和画面后，按目录复制每套截图。

```powershell
foreach ($variant in 'dark', 'light', 'dark-classic', 'light-classic') {
    Copy-Item "apps/gpui/target/dialog-previews/$variant/*.png" -Destination "docs/quality/region-previews/gpui/$variant/"
}
```

运行桌面开发版时遵循[开发版识别与预览说明](../desktop-ui-preview.md)。

截图菜单包含可用与处理中两态。系统保存选择框在应用画面之外，需要单独实机验证。

## 安全和助手删除确认

[移除与重置](index.html?client=compare&q=settings-security-)各含确认、提交中和失败。[助手](index.html?client=compare&q=copilot-delete-)含当前对话行内确认和单条消息删除。使用隔离数据。macOS 下分别运行 `cargo test --manifest-path apps/gpui/Cargo.toml --locked mac_security_reset_previews -- --ignored` 和 `cargo test --manifest-path apps/gpui/Cargo.toml --locked mac_chat_deletion_previews -- --ignored`。Tauri 使用 `node apps/tauri/tests/browser/capture-dialog-previews.mjs --only` 加场景 ID。

## 历史筛选与备份密码跳转

[历史筛选无结果](index.html?client=compare&q=copilot-history-empty)和[备份密码聚焦](index.html?client=compare&q=settings-sync-password)分别由 macOS 的 `mac_chat_deletion_previews`、`mac_backup_required_preview` 录制。Tauri 运行 `node apps/tauri/tests/browser/capture-dialog-previews.mjs --only copilot-history-empty settings-sync-password`。原 `backup-password` 卡片保留为兼容样例，当前 WebDAV 和 S3 缺密码时直接进入会话安全页。

在 apps/gpui 下运行 `cargo test --locked mac_backup_required_preview -- --ignored` 和 `cargo test --locked mac_topology_removal_previews -- --ignored` 可复录 S3 切换与画板错误场景。
