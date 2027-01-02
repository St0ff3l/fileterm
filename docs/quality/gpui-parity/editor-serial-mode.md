# 串口常规页的传输参数与 RS-485

Tauri 基准为 `321d4f8f`。从新建连接的「其他协议 → 串口」或已保存串口的「编辑 → 串口连接」进入。设备路径和刷新区域下方是本次核对的参数网格。

- Tauri 从[连接弹窗](../../../apps/tauri/src/renderer/features/connections/connection-modal.tsx#L491)经[常规分区](../../../apps/tauri/src/renderer/features/connections/connection-ssh-section.tsx#L75)进入[串口参数](../../../apps/tauri/src/renderer/features/connections/connection-ssh-general-section.tsx#L312)。对应[两列网格](../../../apps/tauri/src/renderer/styles/features/modals.css#L785)、[提示样式](../../../apps/tauri/src/renderer/styles/features/modals.css#L1116)和[双语词条](../../../apps/tauri/src/renderer/i18n.ts#L965)。
- GPUI 从[编辑器常规页](../../../apps/gpui/src/editor/view.rs#L460)进入[串口参数](../../../apps/gpui/src/editor/terminal/rs485.rs)，复用[数字输入](../../../apps/gpui/src/editor/fields.rs)、[公共选择器](../../../apps/gpui/src/ui/select.rs)和[复选框](../../../apps/gpui/src/ui/selection.rs)。显示、点击与[保存校验](../../../apps/gpui/src/editor/draft/serial.rs)共享平台判断和异常文案。

| 入口与操作                     | 原版条件及 GPUI 修复                                                                                                                                                                                                                             |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 输入波特率，选择数据位和停止位 | 波特率默认 115200，输入上限为 10 位数字，0 显示为空。数据位恢复 5、6、7、8 正序，默认 8。停止位为 1、2，默认 1。两组下拉向草稿写数字。                                                                                                           |
| 切换校验位，再改数据位         | 选项顺序恢复为无、奇、偶、标记、空格。[平台条件](../../../apps/tauri/src/renderer/features/connections/connection-modal.tsx#L136)允许 Windows 和 Linux 选择后两项，macOS 仅在 7 数据位时允许。不支持时保留灰项，已有配置保留原值并显示对应原因。 |
| 选择软件或硬件流控             | 将流控与 RS-485 模式放在同一行。软件流控显示二进制文件传输限制。硬件流控禁用半双工选项，仍显示该选项。                                                                                                                                           |
| 启用半双工，再切换流控         | Linux 和 macOS 且未启用硬件流控时可选。已选半双工时改为硬件流控，不静默关闭半双工。保留 RTS 和延迟字段，硬件冲突提示优先于平台限制。Windows 导入半双工配置可切换为「关闭」。                                                                     |
| 切换发送时 RTS，编辑前后延迟   | RTS 默认有效。数字框限制在 0～60000 毫秒。关闭半双工后隐藏子项并保留草稿。按原版两列布局，左上 RTS、右上发送前延迟、右下发送后延迟。                                                                                                             |
| 检查说明和保存失败             | 常驻校验位、RS-485 说明。macOS 开启半双工时改为外部收发器接线说明。校验与半双工错误可同时显示，[保存](../../../apps/tauri/src/renderer/features/connections/connection-modal.tsx#L364)时校验位错误优先。                                         |

原版[半双工第二行左侧](../../../apps/tauri/src/renderer/features/connections/connection-ssh-general-section.tsx#L430)实际显示 Telnet TERMINAL-TYPE 说明。该段落使用 `p.full`，原版跨列样式只包含 `label.full` 和 `.span-2`。GPUI 保留同样的文案和单列位置。两端均未因此添加 Telnet 操作。

[并排预览](../region-previews/index.html?client=compare&q=auth-serial)使用合成串口配置，包含软件流控、校验限制、半双工和硬件冲突。[交互测试](../../../apps/gpui/src/editor/terminal/rs485/tests.rs)覆盖选项顺序和禁用、草稿保留、两列布局与中英文换行。[表单测试](../../../apps/gpui/src/editor/draft/tests.rs#L379)另查平台分支和数字输入。

三项串口常规页交互测试在 macOS 上通过。中英文测试窗口覆盖 660 和 860 逻辑像素宽度，按 1、1.25、1.5、2 倍缩放交叉检查 16 种组合，断言字段同排、列边缘对齐、提示与输入框互不覆盖。已比对深色半双工、校验限制与浅色硬件冲突截图。在 860 × 680 深色半双工图中，Tauri 的发送前、发送后延迟输入框上沿为 218、283 逻辑像素，GPUI 折算为 220、284.8。GPUI 的部分中文延迟标签、校验说明与 Tauri 仍有断行和字重差异。尚未在原生 Windows、Linux 或实际串口驱动和外部收发器上验证。

## 第 61 批条件分支

[GPUI 回归测试](../../../apps/gpui/src/editor/terminal/rs485/tests.rs)覆盖以下路径。connection-ssh-general-section.tsx 按平台限制校验位和半双工选项。GPUI 测试切换数据位、停止位、流控和半双工，检查不支持的校验位仍可见、隐藏后保留 RTS 和延时。平台条件只执行本机分支。

## 第 61 批测试依据 · 2.11

[GPUI 回归](../../../apps/gpui/src/editor/draft/tests.rs) 中的 `serial_platform_capabilities_and_error_priority_match_the_form` 于第 60 批全套测试通过。按平台、5–8 数据位及三种流控组合检查扩展校验与半双工可用性。仅模拟平台条件。
