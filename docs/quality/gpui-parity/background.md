# 后台会话交互对照

基准为 `origin/main` 的 `321d4f8f`。原版从[普通首页或服务器管理模式](../../../apps/tauri/src/renderer/features/workspace/home-workspace.tsx#L587)进入 [BackgroundSessionsPage](../../../apps/tauri/src/renderer/features/workspace/background-sessions-page.tsx)。GPUI 从 `Page::Background` 进入[管理页](../../../apps/gpui/src/library.rs)，通过[后台会话视图](../../../apps/gpui/src/library/background.rs)渲染，按钮由[管理页操作](../../../apps/gpui/src/library/actions.rs)分派。

## 列表数据、过滤与状态

| 入口和条件 | Tauri 源码依据                                                                                                                                                                           | GPUI 核对及修正                                                                                                                                                                                                                                                   |
| ---------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 后台标签   | [use-workspace-tabs.ts](../../../apps/tauri/src/renderer/hooks/use-workspace-tabs.ts#L151) 在分屏树中排除子节点，保留根，过滤关闭中的标签后按 ID 去重                                    | `roots` 只收集有 ID 的后台标签。排除带 `paneRootTabId` 的子标签，也从共享 `PaneNode` 读取无反向引用的叶子。根兼作第一个叶子时保留，同 ID 首次出现生效。GPUI 按运行时快照更新，没有额外的前端关闭队列。                                                            |
| 会话信息   | [地址与来源](../../../apps/tauri/src/renderer/features/workspace/background-sessions-page.tsx#L26)                                                                                       | 地址按顺序取去除首尾空白的 `accessHost`、串口设备路径、主机与非零端口，缺失显示 `—`。协议优先用配置类型，找不到配置则用标签的 `sessionType`，转大写。来源显示 CLI、MCP 或 `—`。                                                                                   |
| 查询       | [过滤器](../../../apps/tauri/src/renderer/features/workspace/background-sessions-page.tsx#L89)、[首页实例](../../../apps/tauri/src/renderer/features/workspace/workspace-stage.tsx#L722) | 去除首尾空白后忽略大小写，匹配标题、ID、标签协议、原始来源、解析出的地址或用户名。状态和被访问地址覆盖的旧主机不参加匹配。原先所有首页共用一个查询，现按[稳定首页 ID](../../../apps/gpui/src/tabs/state.rs)分开，切到其他标签可保留，离开该页面或关闭标签时清理。 |
| 排序       | [useManagerSort](../../../apps/tauri/src/renderer/hooks/use-manager-sort.ts)、[sortManagerRows](../../../apps/tauri/src/renderer/features/common/manager-sort-model.ts)                  | 使用 `fileterm.background-sessions.sort`。默认保持快照顺序，支持名称、主机、类型、来源、状态的升降序。相等项保留原顺序，缺失主机和来源在两个方向均位于最后。名称中的数字按数值比较。                                                                              |
| 空状态     | [空表内容](../../../apps/tauri/src/renderer/features/workspace/background-sessions-page.tsx#L227)                                                                                        | 区分「暂无后台会话」和「没有匹配的后台会话」，都显示历史图标和 CLI/MCP 提示。刷新快照期间保持原有内容，避免闪出不相关的加载占位。                                                                                                                                 |

地址遮罩是刻意保留的隐私差异。原版后台页直接接收 profiles 和 sessions，未读取 `maskConnectionAddresses`。GPUI 开启遮罩时显示 `••••`，过滤也不匹配真实地址和用户名。

## 操作路径

[状态解析](../../../apps/tauri/src/renderer/features/workspace/background-sessions-page.tsx#L15)决定状态排序和第一颗操作按钮。整行始终打开已有会话，只有明确点击「重连」才请求重新连接。

| 等级 | 标签与会话快照                                  | 状态     | 第一颗按钮 |
| ---- | ----------------------------------------------- | -------- | ---------- |
| 0    | 标签 `connected`，会话 `connected === true`     | 已连接   | 打开会话   |
| 1    | 标签 `connecting`                               | 连接中   | 打开会话   |
| 2    | 标签 `error`                                    | 连接错误 | 重连       |
| 3    | 标签 `closed`、`idle`、缺失会话或连接状态不一致 | 未连接   | 重连       |

- **打开**。原版 [attachBackgroundSession](../../../apps/tauri/src/renderer/hooks/workspace-tabs-session-actions.ts#L323) 与 GPUI [attach_background](../../../apps/gpui/src/session/opening.rs#L339) 调用[同一命令](../../../crates/fileterm-runtime/src/commands/tab_layout.rs#L694)，复用既有会话，普通模式替换发起操作的首页并聚焦。失败交给当前工作区错误提示。
- **重连**。原版 [reconnectSessionTab](../../../apps/tauri/src/renderer/hooks/workspace-tabs-session-actions.ts#L441) 对后台标签保留当前首页。GPUI 调用 [app_reconnect_tab](../../../crates/fileterm-runtime/src/commands/tab_lifecycle.rs#L2)，不抢前台。临时 SSH、锁定、已切页或状态已恢复时阻止过期重连。共享命令在配置已删除时仅返回快照，不启动新的连接。
- **关闭**。原版[二次确认](../../../apps/tauri/src/renderer/components/common/confirm-action-dialog/confirm-action-dialog.tsx)默认聚焦取消。GPUI 对齐垃圾桶图标、标题、中英文确认文案、危险按钮和取消入口。Esc 或取消不发命令，明确确认后调用 [app_close_tab](../../../crates/fileterm-runtime/src/commands/tab_lifecycle.rs#L397)。确认回调复核当前页、锁定、会话 ID 和后台属性，避免在等待时误关已转到前台的会话。
- **鼠标和键盘**。悬停显示操作按钮与左侧指示线，焦点进入按钮时保持可见。整行 Enter 和空格在按下时打开。按钮 Enter 按下激活，空格释放激活。GPUI 只对实际获得焦点的目标执行操作，阻止点击和键盘事件再激活外层。第 73 批在 Chrome 复现外层按键处理阻止内部按钮 click，修复 [Tauri 行事件](../../../apps/tauri/src/renderer/features/workspace/background-sessions-page.tsx) 后仅在行自身获得焦点时接回会话。复用 [录制脚本](../../../apps/tauri/tests/browser/capture-dialog-previews.py) 对四行的打开或重连操作分别按 Enter、空格，断言每次只产生一次按钮点击。关闭按钮分别以鼠标、Enter 和空格进入[关闭确认](../region-previews/index.html?client=compare&q=home-background-close)。使用合成会话，未建立实际连接。

## 视觉与预览

[home.css](../../../apps/tauri/src/renderer/styles/features/home.css#L987)规定七列，视口宽度不超过 980 时缩短最小列宽、间距和左右留白。按[样式导入顺序](../../../apps/tauri/src/renderer/styles/workstation.css)，[session.css](../../../apps/tauri/src/renderer/styles/features/session.css#L3114)覆盖表头为 34 加字体增量，行最小高度 44。[通用操作样式](../../../apps/tauri/src/renderer/styles/features/modal-components.css#L846)规定悬停显隐、边框和尺寸。

- 标题为 24，历史图标 20。移除协议胶囊，改用 9 号半粗次级文字。来源用 10 号等宽半粗体、0.04em 字距、最小宽 36、高 20 的圆角标签，CLI / MCP 的边框按各自前景色与浅边框混合。状态用 12 号字和带圆形外圈的 6 像素圆点，ID 用 11 号等宽字体。
- [管理器搜索](../../../apps/gpui/src/manager.rs)使用输入焦点令牌绘制内描边与主题外阴影。保留独立设置窗口、系统监控和仪表盘的 `workspace_search` 原行为。[排序触发器](../../../apps/gpui/src/ui/select.rs)按实际名称文字测宽，名称排序时包含方向后缀，使用[原版的 10 像素箭头](../../../apps/tauri/src/renderer/components/common/manager-sort-header/manager-sort-header.css)。普通下拉框不套用表头样式。
- [并排预览](../region-previews/index.html)使用[同一组四条模拟会话](../../../apps/gpui/src/visual/background_regions.json)，覆盖 `home-background`、`home-background-search`（仅用户名命中 backup）、`home-background-empty`（no-match）、`home-background-sort`（状态降序）和 `home-background-close`（关闭 Demo SSH 的确认框）。

## 验证与边界

[后台会话测试](../../../apps/gpui/src/library/background/tests.rs)覆盖根与子标签、重复 ID、连接状态组合、地址回退、筛选、五列双向排序、行悬停、独立键盘焦点、多首页查询隔离、取消与确认、转前台后的过期确认、锁定拦截、临时 SSH 限制和目标消失后的错误反馈。另有[既有回归测试](../../../apps/gpui/src/library/fixtures.rs)验证遮罩和排序菜单。本机 8 项新增用例及 1 项既有遮罩排序用例均已通过。命令测试在隔离目录里构建后台标签，检查打开后 ID 和标签总数、重连时的前台归属、确认后实际移除的 ID。

已核对深色默认、搜索无结果和关闭确认图。表头排序箭头和输入框焦点已按原版调整，原生输入框的清空按钮位置、字形和空状态行距仍有数像素差异。

未通过真实 SSH、SFTP、Telnet 或串口连接验证远端重连及网络故障。未逐帧比对窗口动效，未在 Windows、Linux 实机复核文字栅格化。GPUI 使用项目的自然排序，与浏览器 `Intl.Collator` 对重音字符和跨语言排序的处理可能不同。极窄视口下 GPUI 仍可水平滚动到操作列，原版表格使用横向裁剪。
