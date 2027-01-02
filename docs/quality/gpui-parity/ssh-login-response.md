# SSH 登录提交、排队、取消与超时

以 Tauri `321d4f8f` 为基准。入口为主工作区打开 SSH 或 SFTP、跳板认证、临时 SSH，以及连接配置中的测试。后端通过[生成认证请求](../../../crates/fileterm-runtime/src/sessions/ssh/transport/credentials.rs#L62)登记一次性回复通道。GPUI 的[事件分派](../../../apps/gpui/src/session.rs#L168)把请求交给[交互窗口](../../../apps/gpui/src/interaction.rs)，共用[响应协议](../../../packages/core/src/index.ts#L1968)和[交互命令](../../../crates/fileterm-runtime/src/commands/interaction_commands.rs#L66)。

## 入口和状态核对

| 路径                                               | Tauri 依据                                                                                                                                                                                                                                                                                  | GPUI 处理                                                                                                                                                                                                                                                                                                                                      |
| -------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 缺少登录信息 → 用户名 → 密码或私钥 → 确定          | [登录弹窗](../../../apps/tauri/src/renderer/features/connections/ssh-credentials-modal.tsx#L30)、[提交校验](../../../apps/tauri/src/renderer/hooks/use-ssh-interactions.ts#L221)                                                                                                            | [响应构造](../../../apps/gpui/src/interaction/response.rs)先检查用户名，再检查所选方法。粘贴用户名时补齐首尾 BOM 清理。密码保留空格，选择密钥只传私钥 ID，不回传隐藏密码。                                                                                                                                                                     |
| 临时 SSH 只输入密码、Kubernetes 登录               | [认证方式显示条件](../../../apps/tauri/src/renderer/features/connections/ssh-credentials-modal.tsx#L84)、[运行时应用凭据](../../../crates/fileterm-runtime/src/sessions/ssh/transport/credentials.rs#L223)                                                                                  | 只输密码时用户名保持空串，网关票据留在工作线程。Kubernetes 要求用户名，后台保留原认证类型。两种情况都拒绝提交私钥。                                                                                                                                                                                                                            |
| 接受或拒绝主机、私钥口令重输、多轮问答             | [主机](../../../apps/tauri/src/renderer/features/connections/ssh-host-verification-modal.tsx)、[口令](../../../apps/tauri/src/renderer/features/connections/ssh-key-passphrase-modal.tsx)、[问答](../../../apps/tauri/src/renderer/features/connections/ssh-keyboard-interactive-modal.tsx) | 主机确认需要有效主机和指纹，临时标签不能保存信任。空口令禁用按钮，按 Enter 时显示缺失提示。口令与记住选项仅在提交时发送。问答数量必须匹配，回显项可为空，非回显项必须非空。取消不携带任何答案或凭据。                                                                                                                                          |
| 同时登录多台主机 → 多轮交互 → 某条连接结束         | [按流程排队](../../../apps/tauri/src/renderer/hooks/ssh-interaction-queue.ts)、[注册监听](../../../apps/tauri/src/renderer/hooks/use-ssh-interactions.ts#L80)                                                                                                                               | [队列](../../../apps/gpui/src/interaction/queue.rs)修复全局先到先处理导致的连续占用。按 `flowId` 分组，缺失或空串时按 `tabId`。同组按抵达顺序，当前请求完成或到期才轮换。结束事件删除对应整组。提交过程中到达其他请求不重建当前输入框。                                                                                                        |
| 请求已到期、提交后超时、接收端消失、重复点击、锁屏 | [确认和超时](../../../apps/tauri/src/renderer/hooks/use-ssh-interactions.ts#L145)                                                                                                                                                                                                           | [事件守卫](../../../apps/gpui/src/interaction.rs)检查所属窗口、请求 ID、提交状态、锁屏、导入弹窗与过期时间。仅移除对应过期请求，其他回复失败保留当前输入并恢复操作。锁屏时不移动解锁焦点。队列清空后恢复原焦点。                                                                                                                               |
| 关闭或取消临时 SSH → 回执 → 后继登录               | [成功取消回调](../../../apps/tauri/src/renderer/hooks/use-app-workspace.ts#L608)、[临时标签关闭](../../../apps/tauri/src/renderer/hooks/use-workspace-tabs.ts#L805)                                                                                                                         | 之前只关闭弹窗。[取消前](../../../apps/gpui/src/tabs/order.rs#L50)记下临时标签和会话版本，成功送达后再复核。[关闭时](../../../apps/gpui/src/tabs/order.rs#L192)通过[共享命令](../../../crates/fileterm-runtime/src/commands/tab_lifecycle.rs#L411)检查版本和分屏状态，只应用快照。即使流程结束事件先到，也不激活其他标签抢走下一个弹窗的焦点。 |

## 证据与限制

- [Tauri 回归](../../../apps/tauri/tests/renderer/connection-host-trust.test.mjs)27 项通过。直接运行原版 TypeScript 队列，18 项断言覆盖三组轮转、重复 ID、等待项移除和旧请求的标签回退。
- GPUI [响应测试](../../../apps/gpui/src/interaction/response.rs)、[队列和运行时测试](../../../apps/gpui/src/interaction/queue.rs)共 12 项在 macOS 通过。合成通道和隔离连接库验证了旧请求已失效、取消成功、流程先结束、后继窗口保留焦点及临时标签关闭。[临时标签版本测试](../../../apps/gpui/src/tabs/order.rs#L688)还会检查会话替换、已连接、后台、分屏和非 SSH 标签，已通过全量测试。
- [并排预览](../region-previews/index.html?client=compare&q=ssh-login)展示输入、凭据错误、私钥选择、导入及忙碌状态。截图无法验证后端回执、版本保护与焦点轮转。
- [Tauri 事件过滤](../../../apps/tauri/src/renderer/hooks/use-ssh-interactions.ts)与 [GPUI 队列](../../../apps/gpui/src/interaction/queue.rs)按连接测试窗口与主窗口分别路由。
- Tauri 收到相同请求 ID 时更新队列对象，GPUI 忽略重复投递，保留用户输入和原到期时间。当前共享运行时每个新请求使用独立 UUID。GPUI 还在排队期间处理过期，原版在成为可见项时启动计时器。若关闭回执到达时锁屏、标签已连接、版本已改变、已分屏或缺少快照，GPUI 跳过关闭。
- 未验证原生多窗口同时认证、实机远程认证与跨系统前后台切换。本批未修改 Tauri 或共享后端。

## 第 31 批双窗口认证

主会话等待认证 → 独立编辑器测试跳板 → 私钥选择 → 二级导入 → 目标机认证。原先首个请求占用整个队列。现在每个窗口单独选择活动请求，导入按请求标识回填，密码显隐、锁屏恢复和关闭编辑器按窗口处理。按流程结束事件清理子挑战，保留另一窗口草稿与焦点。

双窗口测试模拟请求、流程结束与重新入队。[跳板、导入与目标机预览](../region-previews/index.html?client=compare&q=ssh-login)使用独立样例。真实取消后重连、编辑器关闭后的迟到事件、重复标识更新与后台请求超时仍待核验。

第 32 批按 Tauri 的 connectionFormOpenRef 过滤规则修正迟到请求。测试窗口关闭且无内嵌表单时，跳过迟到的测试挑战和找不到归属的结束事件。双窗口回归确认原主会话仍能继续。关闭后迅速打开另一份表单时的事件归属仍待验证。

## 第 61 批测试依据 · 2.08

[GPUI 回归](../../../apps/gpui/src/interaction/queue.rs) 中的 `rotate_only_after_active_resolution_and_restore_the_original_focus` 于第 60 批全套测试通过。按请求顺序轮换并恢复原焦点，未连接真实跳板。

## 第 112 批连接测试的表单归属

连接测试发起前由当前表单生成一次性 ID，通过 [renderer bridge](../../../apps/tauri/src/bridge/shared-api.ts)、[Tauri IPC](../../../apps/tauri/src-tauri/src/commands/tauri_ipc/profiles_and_local.rs)、[Web RPC](../../../apps/tauri/src-tauri/src/web/rpc/profiles.rs) 或 [GPUI 编辑器](../../../apps/gpui/src/editor.rs)交给[共享服务](../../../crates/fileterm-runtime/src/commands/profile_commands.rs)，并用于挑战事件中的临时 tab ID。原调用不提供 ID 时仍由服务生成，新增输入在服务入口校验。测试事件只交给持有该 ID 的活动表单；完成、关闭或过期后清理对应请求，不影响其他会话和并发测试。

此前 GPUI 在旧测试完成、编辑器关闭并重开后仍可能把迟到挑战交给新表单；Tauri 的 Web 连接浮层不属于内嵌表单标志，测试挑战可能被过滤，接受后也没有写回浮层自己的草稿。现在 Web 按测试 ID 接收，接受结果回写发起测试的浮层；测试及保存期间 Escape 不再关闭该浮层。确认回执与测试完成交错时，两端等待对应确认处理后再释放表单；回执卡住超过 30 秒则提示失败、释放并忽略迟到结果，丢弃或结束请求只清理相应测试。

[GPUI 窗口测试](../../../apps/gpui/src/interaction/queue.rs)覆盖关闭重开及新测试中的旧事件，[回执测试](../../../apps/gpui/src/editor/tests.rs)覆盖测试先完成、确认后返回和旧挑战清理。[Tauri renderer 测试](../../../apps/tauri/tests/renderer/connection-host-trust.test.mjs)覆盖并发测试、回执先后及关闭后结果；[Web 浏览器回归](../../../apps/tauri/tests/browser/web-connection-test-ownership.mjs)操作真实浮层、确认、保存与重开。共享服务的本地合成 SSH 测试核对事件 ID，未使用真实账户。[确认超时双端图](../region-previews/index.html?client=compare&q=connection-confirmation-timeout)使用合成失败提示；[跳板认证双端图](../region-previews/index.html?client=compare&q=ssh-login-jump)展示对应弹窗外观。这些截图不能代替事件归属和三平台实机验证。
