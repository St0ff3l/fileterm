# AI 服务商与工具审批

基准为 origin/main 的 321d4f8f，按[路径跟踪](paths.md)分开记录源码、模拟回归和未验证项。

## 7.05 设置 → AI → 服务商 → 模型与凭据

[Tauri 设置面板](../../../apps/tauri/src/renderer/features/settings/settings-modal/panels/ai-settings-panel.tsx)与[控制器](../../../apps/tauri/src/renderer/features/settings/settings-modal/controller/ai.ts)对应 [GPUI 面板](../../../apps/gpui/src/settings/providers/view.rs)、[模型列表](../../../apps/gpui/src/settings/providers/models.rs)、[输入组装](../../../apps/gpui/src/settings/providers/model.rs)和[异步回调](../../../apps/gpui/src/settings/providers.rs)。

- 切换服务商清空凭据输入，套用预设保留身份、启用与默认状态。候选模型刷新与原列表去重。手动输入支持取消，新增后选中，删除当前项回落到首项，移除该项声明。排序支持左右键和拖动，旧列表的拖放结果不覆盖新列表。
- 密钥留空保留，替换时传新值，点清除后禁用输入，撤销保持空白。修复标题右侧按钮、占位、状态说明、两列开关、HTTP 风险提示与隐私卡片。测试只使用模拟响应，未访问外部服务。
- 测试与保存期间保留旧提示并阻止重复请求。测试成功展示共享服务返回的消息。保存完成清空密钥框。原版没有停止测试按钮。删除弹窗显示服务商名称，取消不提交，提交期间禁止关闭，失败可原地重试，成功仅关闭对应弹窗。切换页后旧请求不回填表单。
- [测试](../../../apps/gpui/src/settings/providers/tests.rs)包含本地持久化、模型键盘排序、手动输入取消、加载重试、保存失败时输入清理、过期响应和模拟删除。原先 HTML 的两张 AI 预览没有有效桌面数据，现改为两端同名样例，补入[六组双端对照](../region-previews/index.html?client=compare&q=settings-ai)。真实服务商异常、跨窗口同时编辑、拖放与焦点回退待验证。GPUI 错误采用脱敏提示，反馈展示位置仍有差异。

## 7.06 会话 → 工具调用 → 审批时切换

[Tauri 请求与清理](../../../apps/tauri/src/renderer/features/ai/use-ai-copilot.ts)、[工具操作](../../../apps/tauri/src/renderer/features/ai/ai-copilot-tool-activity.tsx)及[流处理](../../../apps/tauri/src/renderer/features/ai/ai-copilot-stream.ts)对应 [GPUI 历史](../../../apps/gpui/src/session/copilot/history.rs)、[审批匹配](../../../apps/gpui/src/session/copilot/review.rs)、[活动卡片](../../../apps/gpui/src/session/copilot/activity.rs)与[取消](../../../apps/gpui/src/session/copilot/request.rs)。

流处理中禁止载入另一段对话。半自动审批关联请求和提议，危险操作需确认，处理中防重入。切换目标、锁屏或关闭会使旧决定失效。未配对事件不能授权，取消流时由[共享后端](../../../crates/fileterm-runtime/src/services/ai/chat_runtime.rs)结束待审批请求。保留 GPUI 对目标、命令和会话修订的严格匹配。[审批测试](../../../apps/gpui/src/session/copilot/tests/review.rs)覆盖乱序、风险确认、失败重试、转交终端、切换与重放等条件。没有执行真实远程命令。

### 第 68 批 · 工具审批提交中

[等待确认、勾选风险和提交中](../region-previews/index.html?client=compare&q=copilot-review-)使用[相同提议和审批事件](../../../apps/gpui/src/visual/copilot_review.json)。Tauri 的 [AiCopilotToolActivity](../../../apps/tauri/src/renderer/features/ai/ai-copilot-tool-activity.tsx) 通过组件回调进入等待状态，GPUI 的 [审批卡](../../../apps/gpui/src/session/copilot/activity.rs) 经过模拟流、事件配对和实际点击进入等待。两个夹具均不连接模型或终端。

GPUI 现在按命令、说明、审批区排列。提交时保留风险复选框和三项操作，全部禁用。提交允许或拒绝时两端按钮显示等待，交给终端时仅中间按钮显示等待。窗口测试检查提交前后允许按钮位置和尺寸不变，再点拒绝和交给终端不会产生第二个决定。失败仍需重新确认风险。审批测试 9 项和独立 Metal 录制通过。

保留安全差异。Tauri 的交给终端按钮根据单行条件和忙碌状态启用。GPUI 在要求确认风险时还需先勾选，并保留目标路径和审批摘要。卡片高度和按钮样式留到统一视觉验收。

## 7.07 设置 → AI → 当前模型 → 能力声明

[模型能力编辑器](../../../apps/tauri/src/renderer/features/settings/settings-modal/panels/ai-model-capability-editor.tsx)、[控制器](../../../apps/tauri/src/renderer/features/settings/settings-modal/controller/ai.ts)与[推理参数](../../../apps/tauri/src/renderer/features/ai/ai-reasoning.ts)对应 GPUI [能力编辑](../../../apps/gpui/src/settings/providers/reasoning.rs)、[数据转换](../../../apps/gpui/src/settings/providers/capabilities.rs)和[会话推理](../../../apps/gpui/src/session/copilot/reasoning.rs)。

- 内置服务商恢复自动识别提示。手动声明提供图片输入开关、模式和参数选择器。关闭推理时禁用参数，按强度、思考开关和预算模式分别设置默认参数。七档可多选，预算仅对已选且非 none 的档位开放。主模型为空时回退到保存列表首项。
- [回归](../../../apps/gpui/src/settings/providers/tests.rs)验证本地保存读回、清空、上下界、非数字与主模型回退。Metal 点击切换图片输入、档位和两个模型，验证低档 64.9 取整为 64。见[自动](../region-previews/index.html?client=compare&q=settings-ai-auto)和[预算](../region-previews/index.html?client=compare&q=settings-ai-budget)。
- 仍需验证真实服务商请求和窄窗口键盘操作。Tauri 边输入边更新数值，GPUI 在切换和提交时检查文本，非法值会提示并阻止操作。

## 第 56 批 · 7.11

[标题](../../../apps/tauri/src/renderer/features/ai/ai-copilot-chat-meta.tsx)与[列表和消息确认](../../../apps/tauri/src/renderer/features/ai/ai-copilot-panel.tsx) → [GPUI 历史](../../../apps/gpui/src/session/copilot/history.rs)和[消息](../../../apps/gpui/src/session/copilot/messages.rs)。当前对话在标题旁确认，绑定对话 ID 和标题。历史列表和消息仍弹窗，失败显示错误且保留原内容，删除对话成功清空筛选。[回归](../../../apps/gpui/src/session/copilot/tests.rs)覆盖本地历史、取消与失败。[两种预览](../region-previews/index.html?client=compare&q=copilot-delete-)仅展示标题和消息确认。GPUI 删除仍同步，生成期间其他会话的操作另列 7.12。

7.12 的入口限制已核实。两端生成时均禁用打开历史的按钮。若列表已打开，[原版列表](../../../apps/tauri/src/renderer/features/ai/ai-copilot-conversation-list.tsx)和[删除回调](../../../apps/tauri/src/renderer/features/ai/use-ai-copilot.ts)只保护生成中的当前会话，GPUI 仍拦截所有删除。并发状态的实际可达性和异步返回尚待验证。

## 第 57 批 · 7.10、7.12

以 main 321d4f8f 的[会话面板](../../../apps/tauri/src/renderer/features/ai/ai-copilot-panel.tsx)、[历史](../../../apps/tauri/src/renderer/features/ai/ai-copilot-conversation-list.tsx)、[流](../../../apps/tauri/src/renderer/features/ai/ai-copilot-stream.ts)和[请求](../../../apps/tauri/src/renderer/features/ai/use-ai-copilot.ts)对照 [GPUI 历史](../../../apps/gpui/src/session/copilot/history.rs)、[发送](../../../apps/gpui/src/session/copilot/request.rs)、[快照](../../../apps/gpui/src/session/copilot/context.rs)、[审批](../../../apps/gpui/src/session/copilot/review.rs)及[流结束](../../../apps/gpui/src/session/copilot/stream.rs)。

- 历史搜索无结果补齐图标、标题、说明、聚焦样式和清除按钮。复用输入状态。打开记录保留筛选和未发送草稿，读取失败先退出列表，回车不再直接打开首项。新建时清空两者。[测试](../../../apps/gpui/src/session/copilot/tests.rs)及[并排图](../region-previews/index.html?client=compare&q=copilot-history-empty)。
- 生成中禁止进入历史。历史页没有发送区，GPUI 提交函数还会拒绝历史页请求。常规点击无法构造上一批的并发删除假设，未放开后台删除。快速异步竞态和同步删除耗时仍待实机。
- [审批回归](../../../apps/gpui/src/session/copilot/tests/review.rs)验证取消事件即使携带可重试标记也不显示失败或重试，拒绝等待中的已配对审批，忽略后到断流及执行。过期、目标变更和未配对审批不能执行。保留 GPUI 发送前单次快照确认，Tauri 启用上下文后自动附加。未以真实终端发送数据。Tauri 工具结果返回时另读模式，GPUI 记录结果后的状态刷新拆到 7.14。

## 7.14 工具执行后的模式

对照 ai/ai-copilot-stream.ts 与 GPUI session/copilot/{stream,mode}.rs。收到工具结果后核对请求、会话、面板和票据，读取当前窗口的运行时模式。上下文失效时停止旧流并退出审批等待，重读已存对话。tool_result_refreshes_only_the_live_windows_mode 通过，未连接真实模型，未单独截图。

## 第 72 批 · 7.10 和 7.11 断流重试、参考终端和供应商移除

- [Tauri 流事件](../../../apps/tauri/src/renderer/features/ai/ai-copilot-stream.ts)结束当前请求并恢复本地对话。[消息列表](../../../apps/tauri/src/renderer/features/ai/ai-copilot-message-list.tsx)在末尾展示错误，重试沿面板的 retryLastRequest 到 [retryAiChat](../../../apps/tauri/src/renderer/features/ai/use-ai-copilot.ts)。[GPUI](../../../apps/gpui/src/session/copilot.rs)原先把重试固定在滚动区外，停止后额外显示一行提示。现在可重试错误跟随消息滚动，通道断开滚到末尾，主动停止清掉部分输出且不追加提示。保留后端明确禁止重试时的限制。
- [双端录制](../region-previews/index.html?client=compare&q=copilot-stream-)从同一段本地历史追加问题，收到部分文本后模拟超时，点击重试、接收增量、点击停止。检查重试不重复提交用户文本，取消不显示失败。Tauri 模拟桥接，GPUI 模拟持久化的用户消息并通过 acknowledge 和 consume 注入流，未访问真实模型。
- [上下文开关](../region-previews/index.html?client=compare&q=copilot-context-on)经 Tauri setAiContextAttach 与 GPUI change_attach 核对。开启不发送，GPUI 保留发送前核对单次快照的保护。预览不包含真实输出。
- [移除供应商](../region-previews/index.html?client=compare&q=copilot-orphan)由 Tauri fileterm:ai-providers-changed 和 GPUI ProvidersChanged 触发。可用列表为空时，Tauri 显示配置引导与禁用输入框，GPUI 保留当前记录的阅读与删除，不提供发送入口。保留此差异以免失去现有本地清理能力。若仍有其他可用供应商，两端打开来源已失效的对话均保留可用的当前选择。

## 第 126 批补查

Tauri / Web 的历史读取和消息删除回执现按选择版本归属，防止旧会话覆盖新对话或正在生成的消息；GPUI 既有同步读取与 generation 检查沿用。范围和合成验证见 [AI 历史异步归属](ai-history-races.md)。
