# GPUI 深层功能覆盖清单

本轮基准为 `origin/main` 的 `321d4f8f`。以原版可进入的操作路径为单位。每项分别记录入口、分支、两端源码、修改和证据。仅找到同名组件、文件或截图时不计为已核对。下表链接到逐项记录，未列出的分支仍待核对。

| 入口                                                                                    | 已追踪到的状态                                                                  | 验证和待办                                                                                                                                                   |
| --------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| [概览](home.md)                                                                         | 操作按钮、嵌套连接按钮、双击、键盘按下和释放、Tab 移出视区、区块开关与顺序      | 13 项回归通过。[首页对照](../region-previews/index.html?client=compare&q=home-)。并发打开见下项。真实登录和平台窗口仍待验。                                  |
| [外观与布局 → 文件图标](file-icons.md)                                                  | 两个下拉、勾选、取消、保存失败、外部偏好变更、文件表和关联图标                  | 3 项设置回归通过。仍需验证 macOS 系统菜单和 Windows 文件面板截图。                                                                                           |
| [设置 → MCP / CLI](agent.md)                                                            | 载入、扩大权限、选择与搜索连接、检测、客户端配置、常驻 CLI 命令、复制后切换页签 | [八种场景](../region-previews/index.html?client=compare&q=settings-agent)及模拟 API 回归。实际客户端启动、操作系统拒绝复制待验。                             |
| [调用记录](call-records.md)                                                             | 刷新、翻页、重试、键盘进入、失败详情、命令和参数滚动、复制与遮罩                | 4 项定向回归通过。保留遮罩。时间格式、键盘滚动和系统剪贴板待核对。                                                                                           |
| [打开与切换会话](session-open.md)                                                       | 同连接重复点击、其他连接并行、前后台接回、终端归属、失败回退                    | 五项受控回包测试。真实登录和客户端启动待验。                                                                                                                 |
| [关闭、隐藏与恢复](tab-close.md)                                                        | 分组邻居、监控页、最后一项、MCP / CLI 转后台、重启顺序                          | 标签测试。右键关闭仍保留在线和批量确认。                                                                                                                     |
| [后台会话](background.md)                                                               | 搜索与排序、多首页隔离、接回、重连、关闭确认                                    | [五组预览](../region-previews/index.html?client=compare&q=home-background)。真实连接待验。                                                                   |
| [外部操作审批](approval.md)                                                             | 风险勾选、提交中、危险操作、拒绝、失效与锁定                                    | [四组预览](../region-previews/index.html?client=compare&q=home-approval)。不执行外部操作。                                                                   |
| [独立管理器](manager-windows.md)                                                        | 标题栏、窄窗操作区、跨窗同步排序与独立查询、页脚                                | [两套各 14 个操作状态](../region-previews/index.html?client=compare&q=manage-)。原生拖窗待验。                                                               |
| [管理器目录与排序](manager-tree.md)                                                     | 目录范围、组合搜索、脱敏、等值排序与手动重排                                    | 含两端模型测试。区域排序规则仍有差异。                                                                                                                       |
| [管理器行操作](manager-rows.md)                                                         | 展开、悬停、双击、键盘操作、拖入与拖出                                          | 隔离数据回归。原生拖动阈值和跨窗取消待验。                                                                                                                   |
| [管理器菜单与确认](manager-actions.md)                                                  | 右键、复制、文件夹编辑、删除确认、提交与过期目标                                | 删除保留子项，提示按服务行为。导入与导出待验。                                                                                                               |
| [连接导入与导出](manager-exchange-paths.md)                                             | 文件多选、文件夹递归、明文确认、取消、文件冲突、锁屏与闭窗                      | 6 项路径测试。原生文件筛选和标题仍有差异。                                                                                                                   |
| [导入列表](manager-import-list.md)和[提交](manager-windows.md#导入预览的提交取消与反馈) | 冲突策略、禁用、长列表、窄窗、过期、窗口反馈                                    | [八组双端预览](../region-previews/index.html?client=compare&q=connection-import)。已验证隔离库写入和过期计划。部分写入后恢复待验。                           |
| [首页与会话 → 工具标签](tool-tabs.md)                                                   | 原位替换、邻位插入、返回、关闭、锁屏、重启与管理模式                            | [十组并排预览](../region-previews/index.html?client=compare&q=tool-)。中英文工具栏与禁用状态在四种缩放下执行点击回归。                                       |
| [文件传输](transfer-home.md)                                                            | 来源和目标、首次目录、返回按钮、选择与清除、任务入口                            | [四组入口和状态](../region-previews/index.html?client=compare&q=tool-transfer-)。未在真实远端执行复制与删除。                                                |
| [传输操作](transfer-actions.md)                                                         | 任务弹层、筛选、清理、暂停、终止、继续、强制丢弃与过期确认                      | [十二组双端对照](../region-previews/index.html?client=compare&q=tasks-)。在发出命令前拦截测试请求。                                                          |
| [传输行](transfer-rows.md)                                                              | 任务状态、大小、时间、目标、临时文件、提示与忙碌反馈                            | 跨四档缩放检查按钮位置，未测所有字体与实时进度。                                                                                                             |
| [传输事件](transfer-events.md)                                                          | 首次载入、乱序事件、分屏与后台归属、下载后刷新                                  | 快照和临时目录回归，远端目录待实测。                                                                                                                         |
| [会话底栏](transfer-strip.md)                                                           | 会话来源、跳板、转后台、SVN、远程桌面                                           | [MCP](../region-previews/index.html?client=compare&q=tasks-mcp) 和 [CLI](../region-previews/index.html?client=compare&q=tasks-cli)。原生输入与辅助功能待测。 |
| [SVN 连接与安装](version-tabs.md#svn-连接配置与命令行工具)                              | 地址、凭据失效、缺少工具、安装与重试、手动提示                                  | [五组安装对照](../region-previews/index.html?client=compare&q=version-svn-cli)。模拟安装结果，未改动系统软件。                                               |
| [版本控制](version-tabs.md)                                                             | 独立本机和 SSH 标签、目录、最近仓库、重连、锁定与失效                           | [六种状态](../region-previews/index.html?client=compare&q=tool-version-)。真实 SSH 断线重连仍需实机验证。                                                    |

## 未完成范围

按 `git ls-tree -r --name-only 321d4f8f apps/tauri/src` 可复查当前基准。含 10 个 bridge 文件和 842 个 renderer 文件，后者包括 225 个资源文件。这只是本目录的清点范围，不代表完整业务依赖，也不沿用历史审计的文件分母。

- 继续从首页跟到连接建立、管理器原生文件选择器与部分导入失败、后台会话实机操作和标签恢复。覆盖连接类型、密钥、代理、跳板、认证、测试、取消与失败重试。SVN 安装器仍需三端系统安装验证。
- 会话内继续到终端、快捷命令、文件面板、传输、隧道、版本控制、远程桌面、系统监控和服务器管理。核对隐藏入口、嵌套弹窗、焦点返回及异步中断。
- 补齐其他设置、AI、独立窗口、锁屏、托盘、全局快捷键、平台原生菜单和桥接调用。跟踪共用组件、样式覆盖、主题、图标、动画、语言和缩放在各调用点的实际结果。

对每条路径分别记录源码、自动化交互、离屏截图和实机结果。已验证的局部状态不能代替整页或整个平台验收。原始记录见[前端迁移](../../plans/active/gpui-frontend.md)与[业务模块对照](../../plans/active/gpui-business-parity.md)。
