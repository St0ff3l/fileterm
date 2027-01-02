# MCP 与 CLI 的外部操作审批

对照基线为 `origin/main` 的 `321d4f8f`。这里只核对主窗口的单次审批。连接范围和执行权限见[设置](agent.md)，Copilot 的内联审批走独立入口。后续批次也修正 Tauri 的队列生命周期，保留共享服务的授权、拒绝和超时规则。

## 请求的生命周期

两端共用 [action_review 的请求类型与超时时间](../../../crates/fileterm-runtime/src/services/action_review/mod.rs)、[请求发布与决策](../../../crates/fileterm-runtime/src/services/action_review/approval.rs)和[交互命令](../../../crates/fileterm-runtime/src/commands/interaction_commands.rs)。服务为请求登记一次性通道，唤起主窗口并发布 `action:approval-request`。用户决策只传请求 ID 和布尔值。服务取走对应通道后，重复或已超时的 ID 不再产生决策。

Tauri 的[桥接](../../../apps/tauri/src/bridge/shared-api.ts)、[主窗口状态](../../../apps/tauri/src/renderer/hooks/use-app-shell-state.ts)和[弹窗挂载](../../../apps/tauri/src/renderer/features/layout/app-modal-portals.tsx)对应 GPUI 的[事件分派](../../../apps/gpui/src/session.rs)、[主窗口与锁屏](../../../apps/gpui/src/main.rs)和[审批队列与视图](../../../apps/gpui/src/approval.rs)。

| 路径               | Tauri                                                                     | GPUI 与核对结果                                                                                                                                            |
| ------------------ | ------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 连续请求、重复事件 | 主窗口的 `onActionApprovalRequest` 排除 Copilot，按 ID 去重，仅挂载队首   | `queue_approval` 只收 MCP、CLI，拒绝空、带控制字符、两端有空白或超过 200 字节的 ID。顺序入队，同一 ID 在队时忽略重复事件                                   |
| 勾选和切换请求     | `riskAcknowledgedRequestId` 只对当前请求生效，换项清空                    | 每项独立存储勾选、提交、错误和滚动位置。事件回调、计时器和提交结果绑定到本次弹窗的焦点句柄。即使复用旧 ID，旧回调也无法操作新弹窗                          |
| 确定               | `confirmDisabled` 与 `resolveActionApproval` 都检查风险确认               | `Pending::allowed` 和 `resolve_approval` 同时把关，仅对未锁定的队首提交。未提供明确的免勾选标志时，GPUI 仍要求勾选。破坏性操作的按钮配色独立于勾选要求     |
| 取消、关闭、Escape | 三条路径都向 `onResolve` 传 `false`。点击遮罩没有关闭动作                 | 三者都向 `app_resolve_action_approval` 传 `false`，后端返回 `Rejected`。拒绝无需勾选。遮罩阻止穿透，长按 Escape 的重复按键不会连拒后续请求                 |
| 提交中、失败和重试 | `resolvingActionApprovalIdsRef` 防重复，失败保留请求并调用全局 `setError` | `busy` 禁止关闭、勾选及再次提交，确定按钮显示加载状态。失败恢复操作，在当前弹窗显示错误，重试清除旧错误。成功后 `finish_approval` 只移除本次请求           |
| 锁屏、超时         | 主窗口叠加锁屏，服务端等待 120 秒                                         | 锁屏隐藏请求并清除勾选，锁定时禁止提交。已有交互框或原生对话框优先显示。每项从入队起单独计时，120 秒后清理本地视图，不发送任何批准。实际超时由服务独立判定 |

## 视觉、键盘和隐私

对照 [ExternalOperationConfirmation](../../../apps/tauri/src/renderer/features/connections/external-operation-confirmation.tsx) 及其[样式](../../../apps/tauri/src/renderer/features/connections/external-operation-confirmation.css)、[ConfirmActionDialog](../../../apps/tauri/src/renderer/components/common/confirm-action-dialog/confirm-action-dialog.tsx) 及其[样式](../../../apps/tauri/src/renderer/components/common/confirm-action-dialog/confirm-action-dialog.css)、[文案](../../../apps/tauri/src/renderer/i18n.ts)。GPUI 的 `approval` 使用[公共分组和按钮](../../../apps/gpui/src/ui/confirm.rs)、[滚动条](../../../apps/gpui/src/scroll.rs)和选择控件。

- 标题栏有盾牌、请求标题和关闭按钮。常规分组显示摘要、来源和可选执行目标。MCP 取成功色，CLI 取辅助强调色。来源使用 10px 等宽字，最小宽度 42px，高度 22px。执行目标使用独立输入底色和边框。
- 命令分组仅在 `details` 有内容时出现，保留换行并使用等宽字体和 21px 行高。高度取窗口高度的 30%，限制在 120 至 192px。正文和命令独立滚动。焦点在命令时，方向键上下、Page Up、Page Down、Home、End 只滚动命令。
- 风险提示按中英文原文显示。宽度取应用实际生效值。[主入口](../../../apps/tauri/src/renderer/main.tsx)在组件样式后载入[工作区样式](../../../apps/tauri/src/renderer/styles/workstation.css)，同等优先级的公共弹窗规则覆盖本组件声明的 620px。常规弹窗宽度最多 540px、圆角 18px，按钮高 32px。窗口宽度不超过 640px 时宽度最多 360px、圆角 16px，确定在上、取消在下，按钮整行显示。遮罩四周各预留 24px。
- Tauri 指定 `initialFocus="none"`。GPUI 把焦点放在弹窗容器并限制在弹窗内，初始 Enter 不批准请求。队列清空时尝试恢复原焦点。对话框向辅助功能报告标题、模态和繁忙状态。
- GPUI 队列仅保留 ID、来源、标题、摘要、目标、命令和决策标志，不持有原始事件或额外的 `params`。缺少目标、命令时都不从其他字段拼接。两端按原文显示服务提供的审批字段，这些字段可能包含敏感内容。复核和截图只用合成请求，不写入剪贴板。

## 回归与待验

[GPUI 合成回归](../../../apps/gpui/src/approval/tests.rs)使用隔离工作区，覆盖批准与拒绝的一次性通道、重复和异源事件、相同 ID 复用、未勾选与已勾选、初始 Enter、Escape、取消和关闭、锁屏清空确认、超时、命令滚动及忙态输入拦截。测试不发起真实外部操作。

[并排预览](../region-previews/index.html)使用[两端共用的合成请求](../../../apps/gpui/src/visual/approval_regions.json)。`home-approval-pending` 和 `home-approval-checked` 对照 MCP 勾选前后，`mcp-approval` 单独裁出已勾选的对话框。`home-approval-cli` 对照有目标、无命令及无需勾选的危险样式，`home-approval-busy` 对照提交中状态。提交时风险复选标志变淡，警告文本保持原色。确定按钮保留文字的占位和无障碍名称，只显示居中的 12px 加载环，防止两枚按钮移位。

### 本轮验证

- macOS 的 `approval::tests` 五项均通过。实际渲染的审批框宽 540px、确定按钮高 32px。测试验证了提交前后确定按钮的边界不变。审批相关的共享服务测试也通过，包括 MCP 与 CLI 来源区分、审批内容、拒绝提示和调用方不能绕过审批的检查。
- 同一组深浅色合成数据下，按 GPUI 的 1.25 倍录图比例折算。分组边线、命令框、警告和按钮分别检查。提交时只淡化勾选标志并保留警告文字，加载环居中。主窗口和单独裁图复用同一个已勾选请求。

### 剩余差异和待验

GPUI 使用主题遮罩和原生阴影，未复刻 WebView 的背景模糊。两端沿用本端字体设置，macOS 预览中 GPUI 等宽字的笔画稍重。焦点恢复、滚动条与加载动画分别由各端控件实现。尚需实机验证多窗口唤起、系统辅助功能、连续键盘导航、极窄窗口、长无空格目标、真实分发失败后的重试和真实客户端超时。静态截图无法证明这些行为。

## 第 106 批：过期与锁屏

沿 MCP/CLI 事件、主窗口队列、确认回调和共享服务的一次性通道补查。此前 Tauri 不清除过期弹窗，锁屏也保留风险勾选。现从事件到达时为每条请求计时，超时移除队列项；锁屏清除勾选并阻止提交。异步回执绑定具体队列项，旧回执不会删除之后复用 ID 的请求。后端仍独立决定实际操作是否批准。

[浏览器回归](../../../apps/tauri/tests/browser/action-approval-lifecycle.mjs)使用真实审批组件和合成事件，覆盖队列的独立超时、重复事件、锁屏、提交中超时、迟到回执、失败重试和 ID 复用。GPUI 已有对应合成测试，未改变其实现。[现有双端预览](../region-previews/index.html?client=compare&q=home-approval-)复用原截图并补充操作步骤。Tauri 的本地计时从收到事件开始；后端计时从发送事件后开始，因此事件传输延迟或窗口计时器受限时，弹窗消失时间可能晚于服务端超时，最终授权仍由服务端判断。真实 MCP/CLI 客户端与系统休眠恢复尚未实测。
