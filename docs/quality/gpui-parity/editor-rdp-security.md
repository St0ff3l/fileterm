# RDP 高级设置与服务器证书

以 Tauri `321d4f8f` 的[连接编辑器](../../../apps/tauri/src/renderer/features/connections/connection-modal.tsx#L545)和 [ConnectionRdpAdvancedSection](../../../apps/tauri/src/renderer/features/connections/connection-desktop-section.tsx#L68) 为基准。在新建或编辑 RDP 连接时进入「高级设置」。GPUI 由[分区入口](../../../apps/gpui/src/editor/options.rs)进入[安全模式与证书](../../../apps/gpui/src/editor/options/rdp.rs)。

| 操作和状态                   | Tauri 源码                                                                                             | GPUI 差异与修复                                                                                                                                                                                                                                                                                  |
| ---------------------------- | ------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 打开高级设置，展开安全模式   | [模式与选项](../../../apps/tauri/src/renderer/features/connections/connection-desktop-section.tsx#L75) | 移除多余的「高级设置」分组与重复字段名。复用[公共下拉框](../../../apps/gpui/src/ui/select.rs)，按自动、NLA、TLS、TLS 远端登录、传统 RDP 排列。区分未指定 TLS 和显式关闭 TLS，传统模式优先。                                                                                                      |
| 已固定证书，尝试切换传统 RDP | [禁用和提示](../../../apps/tauri/src/renderer/features/connections/connection-desktop-section.tsx#L96) | [读取当前端点的指纹](../../../apps/gpui/src/editor/trust.rs)，显示冲突提示，禁用传统模式，选择回调再次核对。旧数据同时含传统标志和指纹时保留两条提示及清除入口。                                                                                                                                 |
| 查看指纹，点击「重新验证」   | [证书分支](../../../apps/tauri/src/renderer/features/connections/connection-desktop-section.tsx#L110)  | 独立证书分组展示 SHA-256 等宽粗体文本、保存说明和次要按钮。仅将草稿指纹设为空字符串，原记录留待保存时更新。立即恢复传统模式选项，非传统模式显示证书确认说明。锁屏、忙碌、编辑器版本或原指纹变化时拒绝过期操作。                                                                                  |
| 无指纹，选传统 RDP，再回常规 | [登录限制](../../../apps/tauri/src/renderer/features/connections/connection-desktop-section.tsx#L19)   | 高级设置隐藏证书分组，显示传统模式风险提示。[常规页](../../../apps/gpui/src/editor/credentials.rs)隐藏账号、域、密码和剪贴板。切回其他模式后恢复草稿。TLS 远端登录允许密码留空。                                                                                                                 |
| 切换模式后测试或保存         | [表单更新](../../../apps/tauri/src/renderer/features/connections/connection-desktop-section.tsx#L98)   | [GPUI 表单](../../../apps/gpui/src/editor.rs)对未设置的传统模式和登录提示标志使用 false，未指定 TLS 使用 null。Tauri 使用 undefined。[共享协商](../../../crates/fileterm-runtime/src/sessions/desktop/rdp/handshake.rs#L415)按布尔值和空值区分模式，仍会拒绝传统 RDP 与固定指纹或显式 TLS 混用。 |

[分组与提示样式](../../../apps/tauri/src/renderer/styles/features/modals.css#L370)和[指纹框](../../../apps/tauri/src/renderer/styles/features/modal-components.css#L154)沿用原版层级。[Tauri 下拉控件](../../../apps/tauri/src/renderer/components/common/dropdown-select/dropdown-select.tsx)在 macOS 使用系统 select，在 Windows 和 Linux 使用自绘菜单。GPUI 沿用项目下拉控件，原生菜单外观、开合动画和焦点效果仍需实机比对。对应[并排预览](../region-previews/index.html?client=compare&q=auth-rdp)由[合成连接](../../../apps/gpui/src/editor/profile_previews/auth.rs)驱动。

[GPUI 测试](../../../apps/gpui/src/editor/options/tests.rs)在 macOS 测试窗口通过 4 项，覆盖模式优先级、禁用点击、方向键跳过禁用项和回绕、Home / End、Esc 退出菜单、清除草稿后切换五种模式、常规页显隐和旧数据冲突。已对照 macOS 中文深色与浅色证书图、深色清除后和传统模式图，传统模式说明换行与原版相同。在 860 × 680 的深色中文预览中，将 GPUI 的 1.25 倍截图折回逻辑像素后，证书组和指纹框上边缘分别为 208 和 228，与 Tauri 一致。「重新验证」按钮上边缘为 327.2，Tauri 为 328。仍有字重和像素取整差异。尚未连接真实 RDP 服务器验证协商、证书更换、远端登录或剪贴板。Windows、Linux、缩放组合与中英文全量视觉对照仍待验证。

## 第 61 批条件分支

[GPUI 回归测试](../../../apps/gpui/src/editor/options/tests.rs)覆盖以下路径。connection-desktop-section.tsx 禁用已有指纹时的标准模式。GPUI 下拉测试覆盖鼠标选择、键盘在两端跳过禁用项和旧配置冲突。[保存测试](../../../apps/gpui/src/editor/trust/tests.rs)另查取消、确认后保存前不写盘、拒绝覆盖已变化的证书。

## 第 61 批测试依据 · 2.09

[GPUI 回归](../../../apps/gpui/src/editor/trust/tests.rs) 中的 `rdp_clear_cancel_and_accept_do_not_write_until_saved` 于第 60 批全套测试通过。取消清除后重开保留证书，跨协议切回保留草稿，保存后落盘。未覆盖实际 TLS 握手。
