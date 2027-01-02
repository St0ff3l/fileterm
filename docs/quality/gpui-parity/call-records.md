# 首页调用记录与详情

以 `321d4f8f` 的 [HomeWorkspace](../../../apps/tauri/src/renderer/features/workspace/home-workspace.tsx) 和 [McpCallLogPage](../../../apps/tauri/src/renderer/features/workspace/mcp-call-log-page.tsx) 为准。两端使用同一份[合成调用](../../../apps/gpui/src/visual/record_regions.json)，[并排查看五个状态](../region-previews/index.html?client=compare&q=home-call-)。未读取用户的记录或凭据。

## 第 81 批隐藏连接地址

[工作区](../../../apps/tauri/src/renderer/features/workspace/workspace-stage.tsx)已传入地址遮罩，[首页](../../../apps/tauri/src/renderer/features/workspace/home-workspace.tsx)此前未继续传给调用记录。现在跟随 [GPUI 详情](../../../apps/gpui/src/library/records/detail.rs)，隐藏列表地址、错误提示原文、详情中的会话编号、命令和参数。遮罩下打开的详情保持脱敏，复制 JSON 只含时间、来源、动作、审批、状态、耗时及存在时的退出码。普通模式保留原记录。仅影响展示与复制，不改存储或日志查询。

[浏览器回归](../../../apps/tauri/tests/browser/capture-dialog-previews.py)先复现地址明文，再验证 MCP 成功和 CLI 失败记录，拦截复制并逐字段比对，含退出码 0 和 1。[双端预览](../region-previews/index.html?client=compare&q=home-call-masked)使用同一合成记录。GPUI Metal 断言命令和参数区未挂载，复制沿用窗口测试。未通过真实系统剪贴板或 Docker 服务复测。

## 调用链和状态

| 实际操作                          | Tauri                                                                                                                                                                                                                     | GPUI 与结论                                                                                                                                                                                            |
| --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 侧栏 → 调用记录 → 首屏            | `selectTab`、`load`、`onTotalChange` 分别切页、加载和更新页脚                                                                                                                                                             | [library.rs](../../../apps/gpui/src/library.rs) 的 `fetch_library` 对接同一读取命令。[标题、空态和总数](../../../apps/gpui/src/library/managed.rs) 区分首次加载、无记录、已有列表和请求失败。          |
| 刷新 → 加载更多 → 请求失败 → 重试 | `pendingLoad` 防止重复请求。按游标追加，刷新成功才回到列表顶部，出错时保留原列表                                                                                                                                          | [accept_records](../../../apps/gpui/src/library/records.rs) 配合页面版本检查，忽略旧请求，空游标停止追加。已有测试覆盖保留行、滚动位置和刷新清空。                                                     |
| 鼠标移入行、查看列提示            | 时间显示本地月日及时间，按来源、审批和结果显示状态。未知记录用兼容文案                                                                                                                                                    | 逐个核对 `approval`、`result`、`summary`、`result_hint` 的枚举与路径优先级。遮罩时隐藏路径、地址和错误原文。                                                                                           |
| 聚焦行 → Enter 或空格 → 详情      | `onKeyDown` 立即选中行并阻止默认滚动。单击走相同入口                                                                                                                                                                      | [record_row](../../../apps/gpui/src/library/records.rs) 在按下阶段处理两键，阻止默认的释放点击。[library_action](../../../apps/gpui/src/library/actions.rs) 按 ID 重新查找，拒绝锁定状态或已失效记录。 |
| 详情 → 常规 → 失败提示            | [详情网格](../../../apps/tauri/src/renderer/features/workspace/mcp-call-log.css) 和[公用弹窗样式](../../../apps/tauri/src/renderer/features/connections/external-operation-confirmation.css) 控制来源、目标、退出码与错误 | [详情](../../../apps/gpui/src/library/records/detail.rs) 采用实测 540 逻辑像素宽度、文档图标、来源胶囊、按字宽对齐的两列和独立目标框。退出码为 0 也展示，空错误不占位。                                |
| 详情 → 执行命令 → 向下滚动 → 参数 | 命令为空时跳过命令区，元数据单独成组。代码区高度随窗口变化                                                                                                                                                                | 复用[分组边框和标题](../../../apps/gpui/src/ui/confirm.rs)，正文与代码各自滚动。保留敏感命令落盘提示。代码高度限制在 120 至 192 逻辑像素。                                                             |
| 关闭、Esc 或复制 JSON             | 复制期间禁止重复操作。写入成功关闭，失败保留弹窗并展示错误                                                                                                                                                                | GPUI 遮罩时仅复制安全字段，锁定时禁止写入。测试覆盖未遮罩与遮罩两类快照。下一帧核对剪贴板文本，无法确认时保留详情并允许重试。                                                                          |

## 第 66 批 · 复制失败与代码区操作

对照 `8b59c560`。Tauri 的 [writeClipboardText](../../../apps/tauri/src/renderer/app/app-utils.ts) 会依平台顺序尝试原生写入、浏览器写入和旧版复制。预览用合成异常模拟全部失败，提示内容由测试注入。GPUI 同步写入没有返回值，下一帧仅比较文本，允许 Windows 换行差异。等待期间阻止重复提交，回调校验原弹窗身份。若其他应用抢先替换内容，也会进入[无法确认复制](../region-previews/index.html?client=compare&q=home-call-copy-failed)状态，界面不会回显剪贴板内容。测试仅使用隔离剪贴板，替换内容后开启地址遮罩，再次点击并检查 JSON 不含命令。

命令和参数区各自保存滚动位置。点击 60 行合成命令后，Chromium 中的 ArrowDown、PageDown、End、Home 将滚动位置从 0 依次移动至 40、208、1088、0。GPUI 窗口测试核对前两次位移、End 继续下移、Home 复位和外层详情位置不变。Chromium 的 pre 计算样式为 `user-select: none`。未添加文本选择。方向键与翻页使用[公共滚动逻辑](../../../apps/gpui/src/scroll.rs)，代码区和滚动条分别使用各自的步长。

## 验证边界

`cargo test --locked library::records` 六项通过，覆盖按下阶段打开、Esc 关闭、复制、错误提示与摘要。完整 GPUI 测试另覆盖加载更多、重试和滚动复位。预览用 Enter 打开成功记录，用鼠标点击失败记录，滚动后检查正文确实发生位移。旧的单独弹窗 `call-detail` 仍是原 Windows 基准。

浏览器依系统区域格式化完整时间，GPUI 仍用固定年月日和 24 小时制。系统字体栅格、弹窗默认焦点圈、原生 WebView 键盘滚动仍需实机对照。没有用离屏结果推断原生剪贴板或三平台窗口行为。
