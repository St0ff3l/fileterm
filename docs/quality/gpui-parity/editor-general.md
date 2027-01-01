# 新建连接 · 连接对象、默认路径和协议认证

基准为 Tauri `321d4f8f` 的桌面分支。从概览或管理器打开[连接窗口](../../../apps/tauri/src/renderer/features/connections/connection-modal.tsx)，检查 [GPUI 常规页](../../../apps/gpui/src/editor/view.rs) 的默认值、控件可见性和事件结果。分项记录见[分组与标签](editor-identity.md)、[协议草稿](editor-drafts.md)和[别名](editor-alias.md)。

| 进入路径                                                            | 原版源码                                                                                                                                                                                                 | GPUI 对照与修复                                                                                                                                                                                                                                                                                                     |
| ------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 常规 → 端口与凭据 → 其他 → SSH Config → SFTP 或 FTP                 | [协议选项](../../../apps/tauri/src/renderer/features/connections/connection-protocol-section.tsx)                                                                                                        | [分段控件](../../../apps/gpui/src/editor/segments.rs)使用“类型”作为无障碍名称。主选项及其他协议按桌面顺序呈现。选择其他时进入 SSH Config，后续切换使用对应草稿。按[协议容器样式](../../../apps/tauri/src/renderer/features/connections/connection-protocol-section.css)恢复选择器、常规区和认证区之间的 14px 间距。 |
| SSH → 连接对象 → 网络设备 → 厂商族 → 自动识别 → 普通服务器          | [设备和路径](../../../apps/tauri/src/renderer/features/connections/connection-ssh-general-section.tsx)、[布局](../../../apps/tauri/src/renderer/features/connections/connection-ssh-general-section.css) | [常规页](../../../apps/gpui/src/editor/view.rs)显示网络设备和自动识别提示，修正双语文案与 H3C/Comware 名称。网络设备隐藏低占用和路径设置，自动识别保留厂商值，普通服务器隐藏厂商。                                                                                                                                  |
| SSH → 低占用模式 → 说明 → 更改默认值、超时或离开分区                | [计算与切换](../../../apps/tauri/src/renderer/features/connections/connection-low-resource-mode.ts)、[样式](../../../apps/tauri/src/renderer/features/connections/connection-low-resource-mode.css)      | [勾选状态](../../../apps/gpui/src/editor/view.rs)对未指定的后台命令和监控开关读取默认设置，两者与 SFTP 均关闭且超时至少 60 秒时才勾选。[开启](../../../apps/gpui/src/editor.rs)保留更长超时，关闭恢复默认开关、SFTP 和 30 秒。说明按钮报告展开状态，离开常规收起。                                                  |
| 跟随终端 → 关闭 → 输入自定义远程路径 → 再次开启                     | [默认目录](../../../apps/tauri/src/renderer/features/connections/connection-ssh-general-section.tsx#L274)                                                                                                | [字段](../../../apps/gpui/src/editor/fields.rs)令左侧标签与勾选标记共用点击区域。没有显式开关时采用[去除前后空格后的路径](../../../apps/gpui/src/editor/draft.rs)推断，空串、点和根目录默认跟随。再次开启禁用输入并保留草稿。                                                                                       |
| 选择 SSH 别名 → 滚动到认证区。FTP → 传输安全 → 隐式 FTPS → 主动模式 | [认证分支](../../../apps/tauri/src/renderer/features/connections/connection-ssh-auth-section.tsx)、[提示样式](../../../apps/tauri/src/renderer/styles/features/modals.css#L1508)                         | [凭据](../../../apps/gpui/src/editor/credentials.rs)补齐 SSH Config 读取规则和 FTP 提示，传输安全与数据通道并排，指纹输入仅在加密时显示。切回普通 FTP 清空证书指纹，检查默认端口与自定义端口。                                                                                                                      |

## 复测与边界

- [16 组并排预览](../region-previews/index.html?client=compare&q=profile-)使用同一份[样本](../../../apps/gpui/src/visual/editor_regions.json)。[Tauri 驱动](../../../apps/tauri/tests/browser/capture-dialog-previews.py)操作原版 React 表单。[GPUI 驱动](../../../apps/gpui/src/editor/profile_previews.rs)使用 Metal 离屏窗口，直接注入合成别名列表，激活窗口后进行交互。失焦、路径、厂商、端口与协议有状态断言。真实 SSH 配置与密钥不参与录制。
- [常规回归](../../../apps/gpui/src/editor/view/tests.rs)检查继承默认值、超时边界、设备禁用、路径保留和说明收起。额外检查 FTP 的选择器、端口、路径与凭据区之间的 14px 和 10px 间距，两列间距为 16px。两项测试通过。截图核对聚焦、颜色、分隔线和信息栏。两端文字栅格化和换行仍有差别，滚动到底后部分表单行有数像素偏移。备注输入框右下角的拖拽调整柄、窄窗长文案折行及动画中间帧仍待核对。
- 尚未全量核对其他认证方式、密钥弹窗、代理与跳板、串口平台限制和连接后的目录跟随。未使用真实设备、网络凭据、Windows 或 Linux 桌面进行验收。

## 编辑连接的身份与凭据

- SSH / SFTP → 常规 → 已保存主机身份 → 重新验证。[Tauri 认证区](../../../apps/tauri/src/renderer/features/connections/connection-ssh-auth-section.tsx#L313)在编辑已有指纹时显示卡片。GPUI 从高级设置移回[常规页](../../../apps/gpui/src/editor/trust_card.rs)，按[卡片样式](../../../apps/tauri/src/renderer/styles/features/modals.css#L1057)与[后置按钮规则](../../../apps/tauri/src/renderer/styles/features/modals.css#L1823)还原图标、说明、按钮与 680px 换行。两项[界面测试](../../../apps/gpui/src/editor/trust_card/tests.rs)通过，覆盖点击、取消重开、新建隐藏、中英文及 1、1.25、1.5、2 倍屏幕缩放。SSH 即时写入和 SFTP 表单清除分别记入[主机信任](editor-trust.md)。
- RDP → 高级设置 → 安全模式和服务器证书。此前误记为常规页。[实际挂载点](../../../apps/tauri/src/renderer/features/connections/connection-modal.tsx#L544)在高级设置。常规页仅随模式改变登录方式。见[证书与模式](editor-rdp-security.md)和[登录凭据](editor-secrets.md)。
- 浅色主题的分组标题上缘多出一块灰底。[原版 legend](../../../apps/tauri/src/renderer/styles/features/modals.css#L375)沿边框居中。[GPUI 共享分组](../../../apps/gpui/src/editor/fields.rs#L50)仅遮挡标题下方穿过文字的线段。浏览器与 Metal 文字抗锯齿、字重、行高取整仍有差异。
- [24 组对照](../region-previews/index.html?client=compare&q=auth-)覆盖编辑器状态。仍需沿登录挑战、私钥弹窗、串口设备刷新与平台限制继续核对。截图不代表真实服务认证或设备访问通过。

## 从凭据预览继续追踪

从[串口密码行](../region-previews/index.html?client=compare&q=auth-serial)上方追到[设备扫描与选择](editor-serial-picker.md)、[常规页参数](editor-serial-mode.md)、[输入与保存](editor-serial-data.md)和[终端设置](editor-serial-terminal.md)。旧版无设备占位与原版不符、流控和 RS-485 分行、缺少平台提示及重连次数只在自动模式出现的问题已调整。实机驱动和设备通信待验。

## 第 60 批补录测试

GPUI `editor/view/tests.rs` 的 `general_uses_effective_settings_and_keeps_custom_paths` 验证低占用超时阈值、跟随终端往返保留自定义路径、点击网络设备后隐藏低占用说明及路径控件。厂商切换后回显仍待实机。
