# SSH 登录挑战 · 密码显隐

## 入口与数据边界

以 `main@321d4f8f` 的 Tauri 为基准。打开 SSH 会话或测试连接，收到 `ssh:interaction` 的 `credentials` 请求后，Tauri 由 [useSshInteractions](../../../apps/tauri/src/renderer/hooks/use-ssh-interactions.ts) 经 [工作区绑定](../../../apps/tauri/src/renderer/hooks/use-app-workspace.ts) 和 [登录弹窗入口](../../../apps/tauri/src/renderer/features/layout/modal-portal-manager.tsx) 进入 [SshCredentialsModal](../../../apps/tauri/src/renderer/features/connections/ssh-credentials-modal.tsx)。原版和配置页共用 [ConnectionSecretField](../../../apps/tauri/src/renderer/features/connections/connection-secret-field.tsx)，样式见 [modals.css](../../../apps/tauri/src/renderer/styles/features/modals.css) 和 [行内布局](../../../apps/tauri/src/renderer/features/connections/connection-secret-field.css)。

GPUI 从 [会话事件](../../../apps/gpui/src/session.rs) 进入 [request_interaction](../../../apps/gpui/src/interaction.rs) 和[请求队列](../../../apps/gpui/src/interaction/queue.rs)。原来登录时只绘制普通密码框，已将[配置页](../../../apps/gpui/src/editor/fields/secret.rs)的眼睛按钮和输入区域抽到[共用密码控件](../../../apps/gpui/src/ui/secret_input.rs)，由[登录密码行](../../../apps/gpui/src/interaction/password.rs)复用。两处各自持有输入实体，显隐仅切换遮罩，不将登录密码写回连接配置。登录的[响应组装](../../../apps/gpui/src/interaction/response.rs)按认证方式选择密码或私钥编号。私钥口令、键盘交互验证和 sudo 凭据不走这个控件。

## 逐状态核对

| 入口和状态                            | 对照结果与处理                                                                                                                                                                                  | 预览                                                                                                                                                       |
| ------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 普通登录 → 密码                       | 用户名先聚焦。密码为空且默认遮罩。使用原版 new-password 语义，显隐时也不向无障碍值字段提供密码。登录界面不展示保存标识、清除或撤销。点击标签可聚焦密码框。标题高 22 px，距输入框 6 px。         | [遮罩](../region-previews/index.html?client=compare&q=ssh-login-masked)                                                                                    |
| 仅密码请求 / Kubernetes               | 仅密码时不显示认证方法或用户名，直接聚焦密码。Kubernetes 保留用户名并省略方法选择。英文占位与原版一致，使用 Enter Password。                                                                    | [仅密码](../region-previews/index.html?client=compare&q=ssh-login-only)、[Kubernetes](../region-previews/index.html?client=compare&q=ssh-login-kubernetes) |
| 输入 → 点击眼睛 → 移出焦点 → 返回     | 36 px 输入框右内边距 36 px，眼睛距右 6 px，热区 24 px，图标 15 px。输入框或眼睛拥有焦点才展示按钮，悬停用主文字色，按下不夺取焦点。失焦隐藏按钮，保留显隐选择。删至空串自动遮罩。               | [显示密码](../region-previews/index.html?client=compare&q=ssh-login-reveal)                                                                                |
| 键盘移到眼睛 → 空格或回车             | 焦点句柄本身注册为 Tab 停靠点。使用 GPUI 按键点击处理，不同时触发表单提交。键盘焦点外框 2 px、间距 1 px。按钮角色、按下状态、标题和工具提示随显隐切换，中文与英文分别使用显示或隐藏密码的文案。 | 同一控件的焦点和按钮测试                                                                                                                                   |
| 密码 → 使用私钥 → 返回密码 → 下一请求 | 认证方式切换时复用同一密码草稿，返回时恢复遮罩。新请求的密码为空。即使旧按钮回调延迟执行，也要校验活动输入实体、认证方式、锁屏和提交状态。                                                      | [登录流程](../region-previews/index.html?client=compare&q=ssh-login)                                                                                       |
| 提交或锁屏                            | 输入和显隐操作不可用。Tauri 提交时禁用整个 fieldset，未单独重置已选择的明文显示。GPUI 提交和锁屏时额外恢复遮罩，出错后保留输入内容。                                                            | [提交中](../region-previews/index.html?client=compare&q=ssh-login-busy)                                                                                    |

回归入口为 [interaction::password::tests](../../../apps/gpui/src/interaction/password.rs) 与 [editor::fields::secret::tests](../../../apps/gpui/src/editor/fields/secret/tests.rs)。使用合成请求和示例文本，无真实凭据。原生读屏、系统输入法、真实远端认证、Windows / Linux 桌面及各缩放比例仍需实机验证。

本轮 macOS 的登录及交互测试通过 23 项，其中密码行 3 项。实际点击标签、按 Tab 移到眼睛、用空格和回车切换的测试均已通过。另以中文深色预览核对遮罩、显示、仅密码、提交中和[窄窗](../region-previews/index.html?client=compare&q=ssh-login-narrow)。GPUI 的字体渲染仍稍重，禁用时的空密码提示比 Tauri 暗，原因是 gpui-base 1.2.0 还对禁用占位文字应用了 0.5 透明度。保留了原生输入控件的禁用语义。尚未验证 macOS 系统自动填充提示。

## 第 61 批测试依据 · 2.07

[GPUI 回归](../../../apps/gpui/src/interaction/password.rs) 中的 `login_password_keeps_focus_on_mouse_reveal_and_remasks_on_empty` 于第 60 批全套测试通过。鼠标显示密码保留输入焦点，清空后重新遮罩。取消与排队见 2.08。
