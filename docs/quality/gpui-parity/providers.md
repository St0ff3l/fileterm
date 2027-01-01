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

流处理中禁止载入另一段对话。半自动审批关联请求和提议，危险操作需确认，处理中防重入。切换目标、锁屏或关闭会使旧决定失效。未配对事件不能授权，取消流时由[共享后端](../../../crates/fileterm-runtime/src/services/ai/chat_runtime.rs)结束待审批请求。保留 GPUI 对目标、命令和会话修订的严格匹配。[七项测试](../../../apps/gpui/src/session/copilot/tests/review.rs)覆盖乱序、风险确认、失败重试、转交终端、切换与重放等条件。没有执行真实远程命令，未截图验证审批卡片。

## 7.07 待继续

[模型能力编辑器](../../../apps/tauri/src/renderer/features/settings/settings-modal/panels/ai-model-capability-editor.tsx)与[推理配置](../../../apps/gpui/src/settings/providers/reasoning.rs)已发现自动识别提示、手动声明和预算编辑反馈差异。需继续核对各协议的参数映射、档位切换、数值边界、图片输入和多模型保存回读，并单独补图。
