# 标准首页概览交互对照

基准为 `origin/main` 的 `321d4f8f`。范围是标准工作区首页。服务器管理模式有自己的连接菜单、后台连接和监控逻辑，分别由 [HomeWorkspace](../../../apps/tauri/src/renderer/features/workspace/home-workspace.tsx#L470) 和 [Workspace::render](../../../apps/gpui/src/main.rs#L725) 选择独立页面。

## 操作路径

原版入口为 [OverviewPage](../../../apps/tauri/src/renderer/features/workspace/overview-page.tsx)，回调由 [HomeWorkspace](../../../apps/tauri/src/renderer/features/workspace/home-workspace.tsx#L500) 传入。GPUI 入口在 [overview.rs](../../../apps/gpui/src/overview.rs)，所有按钮通过 `Action::bind` 分派到 `Action::run`。

| 入口与状态         | Tauri 依据与结果                                                                                                                                    | GPUI 实现和差异                                                                                                                                                    |
| ------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 新建连接           | `overview-page.tsx` 的主按钮调用 `handleOpenNewConnection`，有桌面桥时打开创建窗口                                                                  | `overview-new` 调用 `edit_profile(None, false)`。桌面使用独立窗口，测试工作区使用嵌入表单                                                                          |
| 连接管理器         | 顶部按钮和快捷卡都调用 `selectTab('connection-manager')`                                                                                            | `overview-connections` 与 `quick-connections` 都导航至 `Page::Connections`，复用 `load_manager`                                                                    |
| 本地终端           | 两处入口调用 `openLocalTerminal()`，提供快照后在原位置替换首页标签                                                                                  | `overview-terminal`、`quick-terminal` 都调用 `local_terminal`，传默认启动参数。快照成功后经 `replace_open_home` 和 `finish_open` 切换焦点                          |
| 命令管理器         | `selectTab('command-manager')`                                                                                                                      | `quick-commands` 导航至 `Page::Commands`                                                                                                                           |
| 查看文档           | `handleOpenDocs` 与底部 GitHub 入口打开同一项目地址，失败在侧栏反馈                                                                                 | `quick-docs` 复用 [open_docs](../../../apps/gpui/src/chrome/links.rs)，锁定或请求未完成时不重复打开。失败提示已有 `web_fixture_reports_unavailable_browser` 用例   |
| 最近使用、所有连接 | 同一个 `renderConnectionCard` 传递原始 profile ID。整卡和内部连接按钮都忽略连续点击的第二击及之后的点击                                             | `connection_card` 在两个区块分别生成卡片和按钮，连接按钮先阻止冒泡再判断次数。单击都经 `open_profile`，不走服务器管理的后台连接                                    |
| 右键、拖离         | 原版标准首页无 `onContextMenu`、辅助键打开或拖放处理。左键按下后移出再松开不会触发原按钮                                                            | GPUI 只注册普通点击。没有额外的右键操作。测试覆盖卡片、内层按钮和快捷操作右键，以及从快捷卡拖出松开                                                                |
| 按键和焦点         | 外层卡片为 `role="button"`，只在本身有焦点时于 Enter 或空格按下触发并阻止默认行为。内部连接、顶部和快捷操作是原生按钮，Enter 按下触发，空格释放触发 | 原先所有操作都等到松键。现在外层卡精确比较焦点，提前处理按下事件并取消 GPUI 默认激活。内层、顶部和快捷按钮保留空格释放激活。不同区块的相同连接有独立焦点和悬停状态 |

Tab 和 Shift+Tab 应让焦点进入可见区域。此前在 1280 × 480 测试窗口中，从顶部本地终端按 Tab 后，连接卡底边仍在 y=568。现为每个可交互元素维护独立焦点，进入键盘焦点时按实际控件边界滚动到可视区。滚轮和触控板滚动不会被持续拉回。

## 条件与视觉状态

- 原版将当前区块顺序与 [默认顺序](../../../packages/core/src/index.ts#L2077) 拼接去重。GPUI 原来仅遍历收到的数组，现按首次出现的位置排序，缺少的区块依次补回。四个显示开关分别控制统计、最近使用、所有连接和快速操作。连接列表没有数据时连同标题一起隐藏。顶部三个入口始终保留。
- 最近使用过滤缺失和空时间，保留零，按时间倒序稳定取前六。原先读取整数会让小数时间排错，现按数值比较。所有连接按 [连接树](../../../apps/tauri/src/renderer/features/connections/connection-tree.ts) 和 [ordered_profiles](../../../apps/gpui/src/manager/tree.rs#L366) 的手动顺序逐层展开。统计总数包含全部协议，SSH / SFTP 标签只统计 SSH，另两项只计 Telnet 和 FTP。
- 卡片头部普通设备按 [deviceRoleIcon](../../../apps/tauri/src/renderer/app/device-role.ts) 映射，串口和 SVN 分别使用 USB 和 SVN 图标。连接按钮对 RDP、VNC、SVN 使用对应图标，其他协议显示终端。摘要依据 [connectionProfileSummary](../../../apps/tauri/src/renderer/app/connection-profile-summary.ts) 展示用户名和主机、串口参数或解码后的 SVN 地址。原版地址按整卡宽度省略，悬停层绝对定位。GPUI 已去掉额外的 30px 常驻右边距，工具提示使用同一摘要。
- [overview.css](../../../apps/tauri/src/renderer/styles/features/overview.css) 与 [overview-page.css](../../../apps/tauri/src/renderer/features/workspace/overview-page.css) 规定连接卡、快捷卡最小列宽分别为 280、240，列距 34，统计在窗口宽度 1100 和 560 处从四列变两列再变一列。顶部按钮悬停上移 2px，主按钮透明度 0.88，按下回到原位。快捷卡只改变下边框。连接卡悬停时边框变为次要文字色，右下角 28px 按钮淡入，按钮自身悬停再变为高亮色。
- [首页动画](../../../apps/tauri/src/renderer/styles/features/home.css#L475) 与 [motion.rs](../../../apps/gpui/src/motion.rs#L158) 按可见区块依次间隔 60ms，首项延迟 20ms，位移 26px，持续 420ms。悬停走 [HoverButton](../../../apps/gpui/src/chrome.rs#L51) 的 120ms 过渡。减少动态效果时跳过入场动画。已存在的首页标签切换由外层工作区控制。

在[命令管理器聚焦预览](../region-previews/index.html?client=compare&q=home-quick-focus)中，透明卡片原先会把扩散阴影画进内部。现在单独绘制外框，并检查焦点框覆盖目标按钮的中心。

## 本地验证

在 macOS 的 `apps/gpui` 中运行 `cargo test --locked overview::tests`，13 项通过，0 项失败。新增五项分别检查排序与小数时间戳、区块显隐与文件夹嵌套、内外两层连接操作、快捷操作的键盘事件阶段，以及键盘焦点跨屏滚动。原有测试仍覆盖 120ms 悬停、颜色变化、窄窗口、中英文标题和缩放。

## 保留差异与验证边界

- 原版标准首页没有接收 `maskConnectionAddresses`。GPUI 保留既有遮罩，启用时非串口地址、提示与无障碍标签都使用遮罩，避免在录屏或读屏中泄漏地址。原版连接按钮位于仅在鼠标悬停时淡入的容器内，GPUI 另保留键盘聚焦时可见的焦点圈。
- [原版打开保护](../../../apps/tauri/src/renderer/hooks/profile-open-guard.ts) 按 profile ID 去重，[工作区动作](../../../apps/tauri/src/renderer/hooks/workspace-tabs-session-actions.ts#L143) 在主窗口尚未恢复标签时暂存请求。[GPUI 会话层](../../../apps/gpui/src/session.rs#L532) 共用 `sessions.opening`，等待快照时打开另一连接或本地终端可能被忽略。首页未绕过该保护。并发打开、启动期点击、跨标签返回及失败后的真实连接重试仍需在会话层验证。
- [回归用例](../../../apps/gpui/src/overview/tests.rs) 用 GPUI 测试窗口分开派发按下与释放事件，检查命令提交状态。第二击单独派发，避免受打开请求未完成时的保护影响。测试使用独立目录和暂停的执行器，不实际建立远端连接或启动用户 Shell。
- 静态预览只能核对呈现结果。仍需各平台实机验证系统菜单、辅助功能、连续切换焦点、真实连接和动画中间帧。没有依据静态截图判定全平台像素相同。
