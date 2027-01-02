# Git 与 SVN 版本控制工具页

## 第 87 批 · 定位期间 SSH 断开与恢复

[Tauri 工作区](../../../apps/tauri/src/renderer/features/version-control/version-control-workspace.tsx)的工作副本定位按连接来源保存代次。旧连接结果和错误不再写入当前界面，新定位在现有任务结束后执行。[任务封装](../../../apps/tauri/src/renderer/features/version-control/use-version-control-task.ts)仍阻止同一时刻重复操作。[GPUI 回调](../../../apps/gpui/src/session/version/mod.rs)在应用结果前检查来源可用性和请求令牌。

[浏览器回归](../../../apps/tauri/tests/browser/svn-workspace.mjs)延迟第一次 SSH 定位，断开并恢复连接后返回错误路径。修复前新请求被跳过，修复后会重新定位正确路径。测试使用模拟 IPC，未连接真实 SSH。[离线状态对照](../region-previews/index.html?client=compare&q=tool-version-offline)保留实际截图并补充交互步骤。

## 第 78 批工作副本切回与历史重开

[Tauri 工作副本](../../../apps/tauri/src/renderer/features/version-control/working-copy.tsx)退出历史时卸载提交图。[GPUI 日志回调](../../../apps/gpui/src/session/version/response.rs)重新进入时恢复全部分支、显示远程和空查询，同页加载保留筛选。独立 SVN 仓库浏览沿用原流程。

[自动刷新](../../../apps/tauri/src/renderer/features/version-control/use-working-copy-auto-refresh.ts)在标签激活和窗口重新获得焦点时检查 600 ms 冷却。[GPUI 请求入口](../../../apps/gpui/src/session/version/mod.rs)复用只读刷新，重新激活时即使远程状态标记相同也重读已选差异，普通远程轮询仍跳过重复读取。

[窗口测试](../../../apps/gpui/src/session/version/tests.rs)使用临时 Git、SVN 工作副本验证筛选后返回差异、重开历史、冷却内外切回及内容更新。远程同状态分支使用模拟会话。Chrome 验证 Git 历史重开，Metal 预览展示最终状态。真实 SSH 和三平台系统切窗仍待实测。

## 第 64 批手动刷新差异

[Tauri 刷新按钮](../../../apps/tauri/src/renderer/features/version-control/working-copy.tsx)调用 refresh(true)，清除勾选和历史后，比较第一项受控、无冲突且路径不是当前目录的变更。[GPUI 入口](../../../apps/gpui/src/session/version/actions.rs)原先按普通状态更新处理，清空差异后没有再发比较请求。[请求处理](../../../apps/gpui/src/session/version/mod.rs)现在只在用户刷新成功后重新走首次预览逻辑。标记留在 UI，轮询、写入后重载和后端参数保持原状。

[本机交互测试](../../../apps/gpui/src/session/version/tests.rs)在真实 SVN 工作副本复现刷新后路径为空。修复后点击刷新，SVN 修改和 Git 暂存变更的新增行均从一行更新为两行。SVN 用例需另跑 `cargo test --locked local_svn_refresh_reopens_first_diff -- --ignored`。

[浏览器场景](../../../apps/tauri/tests/browser/capture-dialog-previews.py)勾选并打开 docs/guide.md，刷新后回到 README.md，取消勾选并重新显示统计。预览接口只返回 FileComparison 的两份文本，避免夹具的固定路径覆盖当前文件名。[双端对照](../region-previews/index.html?client=compare&q=version-svn-diff)展示刷新后的首项。GPUI 截图用同状态数据，点击链由本机测试验证。

## 第 63 批 SVN 工作副本与安装重试

- 本机 svn 和 svnadmin 均为 1.15.0。[共享运行时的临时仓库测试](../../../crates/fileterm-runtime/src/sessions/svn/client/tests.rs)单独带 `--nocapture` 运行，确认没有跳过。覆盖两份本机工作副本、选择性提交、历史、更新、还原和删除。未据此推断两端窗口操作已通过。
- Tauri 的 [SvnCliInstaller](../../../apps/tauri/src/renderer/features/svn/svn-cli-installer.tsx) 在安装失败后允许重试。GPUI 的 [Metal 用例](../../../apps/gpui/src/visual/region_previews/versions.rs)在失败提示出现后再次点击安装，检查错误与安装按钮消失，重连入口仍在。四种外观的五个安装状态共 20 张图与[图库](../region-previews/index.html?client=compare&q=version-svn-cli-)中 GPUI 原图逐字节一致。安装结果由夹具提供，没有调用包管理器。

基线为 `origin/main` 的 `321d4f8f`。本轮核对从首页、本机文件菜单和 SSH 文件面板进入工具页，切换、关闭及重建标签的行为。SVN 仓库连接仍以会话 ID 为键，独立于本机和 SSH 工作副本。

## 标签与工作副本

Tauri 从 [openVersionControl 与 returnTabToHome](../../../apps/tauri/src/renderer/hooks/workspace-tabs-context-actions.ts) 进入 [VersionControlTabs](../../../apps/tauri/src/renderer/features/workspace/version-control-tabs.tsx)，每个标签挂载一个 [VersionControlWorkspace](../../../apps/tauri/src/renderer/features/version-control/version-control-workspace.tsx)。GPUI 的对应入口为[侧栏](../../../apps/gpui/src/chrome/tools.rs)、[本机文件菜单](../../../apps/gpui/src/session/files/menu.rs)和 [SSH 工具栏](../../../apps/gpui/src/session/files/toolbar.rs)，再进入[标签管理](../../../apps/gpui/src/tabs/tools.rs)、[来源与路径](../../../apps/gpui/src/session/version/target.rs)及[工作副本状态](../../../apps/gpui/src/session/version/mod.rs)。

| 路径                   | 对照结果                                                                                                                                                                                                                           |
| ---------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 从普通首页打开         | Tauri 的 `activeReplaceableHomeTab` 和 GPUI 的 `open_tool_tab` 原位替换当前普通首页。仅本机来源、保有首页标记且未处于服务器管理模式时显示“回到首页”。点击后原位新建首页，回收该页的版本状态与目标绑定                              |
| 再开一个本机或 SSH 页  | 每次调用 `open_version` 都用 `next_version_index` 分配新 ID。同一目录或同一 SSH 连接允许打开多页，插入到当前标签后面。点击已有标签只切换，保留其目录草稿、选中文件、暂存分组、提交说明、历史、差异与滚动状态                       |
| 路径初值               | 本机使用传入的目录，过滤 Windows 驱动器占位和 SMB 入口。SSH 只取根会话快照里的绝对路径。当 `shellCwd` 以完整 `remotePath` 结尾时用 shell 目录，否则先用文件目录，再回退到 shell 目录。两者都无效时显示空页，忽略过期面板传入的路径 |
| SSH 校验与标识         | 仅活动根标签、前台 SSH、连接状态正常、修订号非空且非网络设备时进入。按 `loginUser` 和 `accessHost` 固定标题，缺失时分别回退到摘要中最后一个 `@` 前的账号和标签标题。启用地址遮罩时，来源栏、底栏和操作确认只显示 SSH               |
| 断线、重连与锁屏       | 每次发起请求及回收异步结果都校验原 `tabId` 和 `expectedSessionRevision`。原会话消失或同 ID 已重连时显示断线提示，禁用打开和路径输入，不读取替代连接的地址。锁屏清除 GPUI 工作区内容，解锁后保留原 SSH 绑定和首页来源，不回退到本机 |
| 选目录、常用路径和编辑 | 所有入口都以当前标签键寻址。选择常用路径只在原页定位目录，隐藏页的过期回调无效。编辑不同路径时暂停当前工作副本操作，取消后还原根目录并清除错误。本机首次自动定位静默忽略非仓库错误，手动打开与 SSH 错误保留提示                    |

## 组件与样式

[外壳](../../../apps/tauri/src/renderer/features/layout/app-main-workspace.tsx)和[工作区状态](../../../apps/tauri/src/renderer/hooks/use-app-workspace.ts)在版本页隐藏 Copilot。GPUI 的 `version_page` 在普通模式保留[右侧 12px 边框](../../../apps/tauri/src/renderer/features/layout/app-main-workspace.css)，服务器管理模式由侧栏包围工作区。框线在页签层绘制，不占用嵌入的 SVN 工作副本和独立视图。锁屏重建时保留首页来源，切换管理模式只影响返回按钮的可见性。

[深色会话主题](../../../apps/tauri/src/renderer/styles/features/component-skins/session-skin.css)和[浅色主题](../../../apps/tauri/src/renderer/styles/features/component-skins/light-skin.css)分别用 `--bg-card` 和 `--surface-toolbar` 覆盖路径栏的默认填充。浅色主题中最后一条 `.pane-path-bar` 规则覆盖前文的 `--bg-main`。GPUI 跟随 `card` 和 `toolbar` 令牌，输入框未悬停、未聚焦时透明。“新建 SVN 仓库连接”沿用[文件工具栏样式](../../../apps/tauri/src/renderer/styles/features/workstation-skin.css)的 22px 按钮高度、7px 水平内边距和 5px 圆角，避免本机页比 SSH 页高出 2px。

| Tauri 源码                                                                                                                                                                                                                                                                                                                                                                                                                               | GPUI 落点和核对项                                                                                                                                                                                                                                                                                      |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| [工具栏和工作区 CSS](../../../apps/tauri/src/renderer/features/version-control/version-control-workspace.css)                                                                                                                                                                                                                                                                                                                            | [来源栏](../../../apps/gpui/src/session/version/view/source.rs)在主机图标前显示 24px 高的返回按钮和 1×14px 分隔线。宽度不超过 760px 时换行，不超过 470px 时隐藏竖线。编辑中且可打开时突出打开按钮，空路径及不可用状态取消强调并降低不透明度                                                            |
| [常用路径](../../../apps/tauri/src/renderer/features/version-control/recent-repos.ts)、[列表与弹层](../../../apps/tauri/src/renderer/features/version-control/recent-repos-panel.tsx)、[CSS](../../../apps/tauri/src/renderer/features/version-control/recent-repos.css)                                                                                                                                                                 | [本机历史](../../../apps/gpui/src/session/version/recent.rs)按路径合并，保留根目录，按置顶、时间、使用次数降序保留 12 条。置顶和删除按路径定位，同步当前工作区内所有本机页。SSH 与 SVN 连接不接收本机列表                                                                                              |
| [任务状态](../../../apps/tauri/src/renderer/features/version-control/use-version-control-task.ts)、[页脚](../../../apps/tauri/src/renderer/features/version-control/workspace-footer.tsx)、[通用 SVN 样式](../../../apps/tauri/src/renderer/features/svn/svn-workspace.css)                                                                                                                                                              | [整体布局](../../../apps/gpui/src/session/version/view.rs)按页区分控件状态。150ms 后显示繁忙进度，降低动态效果时使用静态进度条。断线和错误使用警报角色。底部错误区使用 14px 图标、22px 关闭按钮和最多 76px 的可滚动正文                                                                                |
| [工作副本](../../../apps/tauri/src/renderer/features/version-control/working-copy.tsx)、[变更树](../../../apps/tauri/src/renderer/features/version-control/change-tree.tsx)                                                                                                                                                                                                                                                              | [工作副本面板](../../../apps/gpui/src/session/version/view/copy.rs)、[变更组](../../../apps/gpui/src/session/version/view/changes.rs)、[操作与确认](../../../apps/gpui/src/session/version/actions.rs)按标签读取分组、选中状态、提交草稿和主机。确认窗口带原请求票据，失效后不执行旧操作               |
| [工作副本同步](../../../apps/tauri/src/renderer/features/version-control/working-copy-sync.ts)、[自动刷新](../../../apps/tauri/src/renderer/features/version-control/use-working-copy-auto-refresh.ts)                                                                                                                                                                                                                                   | [响应合并](../../../apps/gpui/src/session/version/response.rs)按仓库根和种类重置副本。仅当前可见工作区自动刷新，隐藏页保留后续读取。分支或上游变化、暂存区清空时刷新历史。轮询按本机 Git、SVN 和 SSH Git、SVN 分别以 3、4、5、8 秒为下限，退避上限 30 秒                                               |
| [差异](../../../apps/tauri/src/renderer/features/version-control/change-diff.tsx)及[样式](../../../apps/tauri/src/renderer/features/version-control/change-diff.css)、[历史图](../../../apps/tauri/src/renderer/features/version-control/commit-graph.tsx)、[布局](../../../apps/tauri/src/renderer/features/version-control/commit-graph-layout.ts)和[样式](../../../apps/tauri/src/renderer/features/version-control/commit-graph.css) | GPUI 的[对比视图](../../../apps/gpui/src/session/version/review.rs)、[历史视图](../../../apps/gpui/src/session/version/view/history.rs)和[图布局](../../../apps/gpui/src/session/version/graph.rs)分别读取本页比较对象、单栏或双栏、换行、分支、远端开关与展开状态。相同提交在不同标签中有独立控件状态 |

## 回归与差异

本机 GPUI 回归中 `session::version` 的 21 项测试通过，包含实际临时 Git 仓库。对照 1280×820 的 Tauri 截图和 1600×1025 的 GPUI 截图，按 1.25 倍缩放换算，深色 `tool-version-home` 的图标、标题、说明和按钮中心纵坐标分别为 381、423、450、482.5px 和 380.8、422.4、449.6、482px。在两种圆角下，对路径栏逻辑坐标 (590, 63) 取样，两端深色均为 `#1e1e1e`，浅色均为 `#f0f0f2`，右框宽度均为 12px。两种主题的 `tool-version-offline` 中，Tauri 的断线图标和文案中心分别位于 415 和 444.5px，GPUI 为 413.6 和 443.6px。原生字体的行高、字重和抗锯齿仍有差异。

- [来源和多页回归](../../../apps/gpui/src/session/version/target.rs)覆盖多开、首页返回、目录与草稿隔离、旧页事件、不可用 SSH、同一连接多开、改换修订号、管理模式下重建和恢复右侧边框。测试使用合成会话。[常用路径回归](../../../apps/gpui/src/session/version/recent.rs)覆盖混合数据、根目录、去重、排序和条目上限。[原有回归](../../../apps/gpui/src/session/version/tests.rs)保留零号固定测试页和临时 Git 工作副本。生产代码不再通过 `vc:0` 路由。
- [界面对照](../region-previews/index.html)使用 [Tauri 合成数据](../../../apps/tauri/tests/browser/fixtures/tool-preview.tsx)和 [GPUI 录制流程](../../../apps/gpui/src/visual/region_previews/tools.rs)，包含 `tool-version-home`、`tool-version-hover`、`tool-version-multiple`、`tool-version-offline`、`tool-version-tasks`、`tool-version-filter`、`version-ssh-diff` 及既有 Git、SVN 子视图。
- GPUI 沿用[共享 SSH 服务](../../../crates/fileterm-runtime/src/sessions/version_control/transport/remote.rs)的 shell 集成能力检查。Tauri 工具入口只检查连接和设备类型，服务端仍检查 shell 能力。GPUI 锁屏会清空临时草稿，Tauri 的组件保持挂载。GPUI 的系统选目录窗口没有预填当前路径，常用路径更新限同一工作区。两端自动刷新在重新获焦时的调度、原生控件动效和长行差异渲染仍需分别核验。
- 真实 SSH 断线与切换用户、多窗口同步、系统选目录和不同系统字体缩放待实机复验。合成测试与静态截图不覆盖这些场景。

## SVN 连接配置与命令行工具

基准 `321d4f8f` 上的版本控制记录保留。以下单独核对本地同批提交 `0e02c5af` 新增的 Tauri 和 GPUI 行为。

- 新建连接 → 其他协议 → SVN 仓库 → 地址提示。[Tauri 配置](../../../apps/tauri/src/renderer/features/connections/connection-ssh-general-section.tsx)与 [GPUI 表单](../../../apps/gpui/src/editor/view.rs)在仓库地址下方检测本机工具。已安装时折叠安装入口。工作副本路径可选。地址或用户名变更后清除已输入密码，已保存密码的提示另见[两组表单](../region-previews/index.html?client=compare&q=connection-svn)和[凭据测试](../../../apps/gpui/src/editor/tests.rs)。
- 连接摘要与仓库标题。[原版展示函数](../../../apps/tauri/src/renderer/app/connection-profile-summary.ts)和 [GPUI 摘要](../../../apps/gpui/src/ui.rs)只解码一次 UTF-8 和空格，保留转义分隔符、百分号、无效序列和双向控制符。显示不改写保存值。两端有地址遮罩回归。
- 打开 SVN → 连接中 → 失败。[原版工作区](../../../apps/tauri/src/renderer/features/svn/svn-workspace.tsx)和 [GPUI 断线页](../../../apps/gpui/src/session/version/view/repository.rs)在连接中隐藏重连按钮。普通错误显示警告与重连。缺少可执行文件时显示安装提示。本次修正 GPUI 对错误前缀中空白和字母大小写的匹配，避免漏掉安装入口。八个正反例覆盖前缀、可执行文件后缀、大小写、标点和其他错误。
- [安装控件](../../../apps/tauri/src/renderer/features/svn/svn-cli-installer.tsx)和 [GPUI 控件](../../../apps/gpui/src/editor/svn_cli.rs)在检测中隐藏按钮。手动安装按平台提示。可安装时显示来源，提交后禁用，失败可重试，成功后提示已安装，用户仍需点重连。补齐缺失、手动和成功状态的读屏语义。外层状态字号 13px，错误提示 12px，行高 18px，最大宽度 420px。安装和重连按钮使用主题的次要按钮边框。仓库错误页的按钮文字按原版 `.svn-empty span` 的覆盖规则调整，配置页保留小号按钮。等待动画用 12px 的四分之三圆环，旋转周期 600ms，禁用时不透明度为 55%，减少动态效果时静止。
- Tauri 经[桌面桥](../../../apps/tauri/src/bridge/tauri-api.ts)和[窗口检查](../../../apps/tauri/src-tauri/src/commands/tauri_ipc/profiles_and_local.rs)调用，浏览器不提供安装。GPUI 直接调用同一[桌面服务](../../../crates/fileterm-runtime/src/sessions/svn/cli.rs)。该服务按平台检测 WinGet、Homebrew 或带授权工具的 Linux 包管理器，互斥安装，安装超时 1200 秒，完成后检查 1.10 或以上版本。
- [五组安装对照](../region-previews/index.html?client=compare&q=version-svn-cli)使用[共同场景](../../../apps/gpui/src/visual/version_regions.json)。Tauri 在[模拟接口](../../../apps/tauri/tests/browser/fixtures/version-preview.tsx)返回结果，GPUI 在测试构建拦截探测和安装，点击实际控件进入等待、失败、成功状态。另用 [Tauri 浏览器测试](../../../apps/tauri/tests/browser/svn-workspace.mjs)核对 WinGet、重试、遮罩、修改地址后清空密码及仓库操作。
- 仍能看到两端仓库标题的字重和抗锯齿差异。标题在两端声明为 14px、600 字重，不能从两种缩放的截图推断所有平台的实际字体度量。未执行系统软件安装或提权，未验证系统安装窗口、读屏发音、真实重连和跨平台字体。共享服务的路径检测成功也不等于目标机器安装了支持的版本。

## 变更与历史

第 34 批以 [Tauri 变更树](../../../apps/tauri/src/renderer/features/version-control/change-tree.tsx)、[工作副本](../../../apps/tauri/src/renderer/features/version-control/working-copy.tsx) 和 [提交图](../../../apps/tauri/src/renderer/features/version-control/commit-graph.tsx) 对照 [GPUI 变更树](../../../apps/gpui/src/session/version/view/changes.rs)、[历史](../../../apps/gpui/src/session/version/view/history.rs) 及 [操作与确认](../../../apps/gpui/src/session/version/actions.rs)。

- 5.03 变更行没有专用右键菜单。悬停或内部控件聚焦时显示快捷操作，Git 暂存区提供取消暂存，SVN 未纳管文件提供添加。部分勾选恢复横线与 12px 控件。展开提交可复制哈希，收起后返回工作副本。四种外观的短提交详情在 Chromium 实测均为 100px，GPUI 按原版 SVG 轨道保留最低高度，长正文仍可撑开。
- [SVN 仓库](../../../apps/tauri/src/renderer/features/svn/svn-workspace.tsx) → 文件 → 历史 → 选择修订、刷新或返回 HEAD。[GPUI 请求](../../../apps/gpui/src/session/version/mod.rs) 和 [响应](../../../apps/gpui/src/session/version/response.rs) 先列目录并清空旧预览，再取目录历史，成功才重读文件及其历史。目录历史失败时停在目录。文件失败时保留新选择，不复用旧正文。仅从历史切回预览时只读正文。切换面包屑不重开文件。续读标记不传后端。
- 5.04 Git 有冲突时禁止提交，不显示冲突文件还原操作。SVN 按选中项判断，允许对受控冲突文件发起还原。确认框取消不发请求，确认时核对请求标识。操作失败保留错误，写入成功但状态刷新失败另报刷新错误。原版引导在工作目录处理后刷新，无内置三方合并选择器。
- 5.05 [Tauri 安装器](../../../apps/tauri/src/renderer/features/svn/svn-cli-installer.tsx) 与 [GPUI 安装器](../../../apps/gpui/src/editor/svn_cli.rs) 经[共享安装逻辑](../../../crates/fileterm-runtime/src/sessions/svn/cli.rs) 探测。已安装且无缺失提示时隐藏，无管理器时手动安装，忙时禁用，失败可重试。系统拒绝、退出失败、超时走错误路径，没有应用内中止按钮。安装后重检版本。预览测试使用模拟结果，不调用系统安装程序。

[四组新增对照](../region-previews/index.html?client=compare&q=version-)覆盖 Git 和 SVN 冲突行悬停、Git 半选及展开提交。另有五组安装状态。截图不能证明键盘焦点返回、系统授权、真实远端冲突恢复或断网时序。差异正文的字形、着色和提交详情的元数据间距仍待逐项复核。

从指定版本检出或转到工作副本后再返回，Tauri 保留仓库的文件预览和分页历史，只有 HEAD 重新列目录。GPUI 现在分开保存这两份状态，切回时使工作副本轮询失效。[回归测试](../../../apps/gpui/src/session/version/actions.rs)覆盖指定版本、两页历史、检出、轮询期间返回及旧请求令牌失效。

## 第 61 批测试依据 · 5.01

[GPUI 回归](../../../apps/gpui/src/session/version/tests.rs) 中的 `version_control_tabs_preserve_home_and_reject_reconnected_ssh` 于第 60 批全套测试通过。Git 暂存选择、历史预览、首页保留及 SSH 重连失效。未验证真实 SVN 工作副本。

## 第 61 批测试依据 · 5.02

[GPUI 回归](../../../apps/gpui/src/editor/tests.rs) 中的 `svn_cli_hint_accepts_only_missing_executable_errors` 于第 60 批全套测试通过。判断缺少 svn 和 svn.exe 时的入口条件，排除认证失败和仓库错误。安装器未执行。

## 第 125 批补查

版控目录选择器等待期间切换标签、锁屏或关闭时，Tauri 旧结果不再启动隐藏页面的工作副本定位；GPUI 原有页面与面板校验沿用。验证及实机缺口见[选择器生命周期](version-picker-lifecycle.md)。
