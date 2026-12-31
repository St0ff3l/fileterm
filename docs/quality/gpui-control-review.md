# GPUI 公共控件复核

2026-12-30 至 31 日核对 `apps/gpui/src` 下的 Rust 调用，包含通过快捷键、右键菜单、详情页和二次确认才会出现的窗口。对照 [Tauri 公共组件](../../apps/tauri/src/renderer/components/common/)、[控件规则](control-inventory.md)及业务组件。范围是静态调用和本次变更的定向验证。一个构造点可渲染多个实例。

## 已接回公共组件

- [关闭按钮](../../apps/gpui/src/ui.rs)对照 [Tauri close-button.css](../../apps/tauri/src/renderer/styles/features/close-button.css)。表单窗口、弹窗、文件编辑器、终端查找、分屏、远程桌面文本输入和传输中心共用 `style_close`。默认图标取 `text-muted`，悬停及按下使用 `status-danger` 和 `status-danger-bg`，键盘聚焦显示 2px 描边，禁用时不透明度 40%。独立弹窗保留 DialogClose 的取消事件。标签栏保留关闭动画，Linux 窗口按钮使用专用配色，AI 标题栏的关闭键跟随相邻工具的普通悬停色。

- [容器 sudo](../../apps/gpui/src/session/host_tools/actions.rs)原先直接创建工具包弹窗和密码框。[Tauri](../../apps/tauri/src/renderer/features/files/root-access-modal.tsx)与文件提权复用同一表单。两条 GPUI 路径现在复用 `confirm::form`、分组、SSH 登录行、说明、`form_input` 和底部操作。容器模式没有提权方式或目标用户。仅已有可复用密码时显示主动选择项，保留免密、取消、失败后重试及切回普通用户逻辑。可在[区域对比](region-previews/index.html?client=compare#container-sudo)搜索 `container-sudo`。
- 普通输入框还涉及连接编辑器的密钥备注、密钥或代理关联搜索、批量命令参数、文件编辑器跳行、传输窗口新建与重命名、安全设置的移除密码与锁屏预览、AI 对话改名、拓扑节点名、连线名和服务字段、远程桌面自定义分辨率。分辨率保留工具栏高度。
- [AI 风险确认](../../apps/gpui/src/session/copilot/activity.rs)和[拓扑指标](../../apps/gpui/src/topology/metrics.rs)改用 `SelectionControl`。导入结果使用公共确认框，保留单个确定按钮。MCP 关闭、主机刷新及更多、管理列表操作和线路删除使用对应的公共按钮。
- 文件区模式和设置下拉走 [Select](../../apps/gpui/src/ui/select.rs)。触发器按字段文字的实际字形垂直居中，选项按按钮基线对齐。下拉项与右键菜单共享主题圆角，选项之间保留 2 个逻辑像素。路径和文件筛选共用 [FileField](../../apps/gpui/src/ui/file_field.rs)，会话和双栏传输共用单层聚焦边框。见[文件区公共控件预览](region-previews/custom-controls.html?shared=files)。
- 连接组和密钥文件夹改名、命令参数和历史筛选、串口输入走 `compact_input`。密钥备注、私钥和拓扑备注走 `form_textarea`，保留私钥遮挡。串口工具使用专用按钮，AI 工具和线路操作使用公共按钮。
- 服务器批量选择使用 [SelectionControl 的方形变体](../../apps/gpui/src/ui/selection.rs)。权限递归目标、连接默认重连、Linux 渲染选择使用同一单选标记，底层保留键盘和读屏语义。
- 32 处直接生成的提示和 50 处按钮自带提示改用 [compact_tip 和 button_tip](../../apps/gpui/src/ui.rs)。按钮原有的具体对象名称优先保留。内存的多色明细保留自绘。
- 管理关联连接和复核、批量执行、路径收藏、运行时隧道使用 [panel_dialog 和 heading](../../apps/gpui/src/ui/confirm.rs)。[会话安全预览](../../apps/gpui/src/settings/security.rs)复用[真实锁屏的布局](../../apps/gpui/src/lock_screen.rs)，用独立的临时输入和关闭回调，不访问真实解锁逻辑。

- 10 处原先直接构造后用 ghost 的按钮改用 `flat_button`。包括标题栏、密钥来源、线路分页、历史操作、磁盘和网卡选择、端口筛选与关于页。悬停与按下色来自 FileTerm 主题。
- 另外 12 处未列入构造器扫描的菜单项使用 `menu_action`，与右键菜单的 `menu_item` 共用 `menu_caption`。涉及文件编辑器、连接管理、密钥文件夹、服务器、线路、远程桌面和监控，保留选中、禁用、快捷键和删除警示色。文件编辑器的重新加载编码子菜单仍由菜单框架负责嵌套。

## 余下调用

[自定义控件预览](region-previews/custom-controls.html)按区域和控件类型展示下列 38 处实现，支持按源码路径筛选。

[静态清单](gpui-control-inventory.md)中，业务层直接构造从首轮前 136 处降到 114 处，本轮后为 50 处。去掉 6 个同名数据对象和 6 处系统菜单后，还有 38 处应用内的专用实现。直接构造、使用组件库默认外观、与 Tauri 存在视觉差异是三件不同的事。按以下用途复核，不能把这些数字当成视觉验收率。

| 构造器         | 数量 | 用途与保留原因                                                                                                           |
| -------------- | ---: | ------------------------------------------------------------------------------------------------------------------------ |
| Input          |    7 | 标签、锁屏、管理搜索、AI 历史、远程桌面发送文本、颜色 HEX 和终端搜索。都关闭了默认外观，由外层处理高度、聚焦或内嵌图标。 |
| Textarea       |    4 | 命令编辑器、交互提示、AI 输入和终端命令栏。都关闭了默认外观。                                                            |
| Button         |   14 | 窗口菜单 1、命令占位符 1、连接编辑器 5、文件编辑器 1、命令栏 5、传输条 1。均使用自定义变体。                             |
| Popover        |    9 | 命令发送目标、命令栏、SFTP 能力和 6 个远程桌面浮层。使用无样式定位容器，内部有多选、说明或操作，不能直接换成单选下拉。   |
| Radio          |    2 | MCP 策略卡和工作模式卡使用无样式单选语义与公共圆点。                                                                     |
| Editor、Slider |    2 | 文件代码编辑器和远程桌面音量滑轨保留专有渲染与交互。                                                                     |
| Menu           |    6 | 操作系统菜单与托盘。                                                                                                     |
| Tree、Dialog   |    6 | 5 个目录树模型和 1 个批量执行状态对象，名称与界面控件相同。                                                              |

另核对 41 处 `open_alert_dialog`（包括公共实现和测试）、5 处 `open_dialog` 以及按钮隐式提示。静态扫描不覆盖所有手绘交互、平台条件及运行状态。尚无双端截图的入口见[待录场景](region-previews/README.md#原索引之外的窗口)。
