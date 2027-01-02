---
name: fileterm-gpui-components
description: 在 apps/gpui 新增或修改 FileTerm 原生界面、窗口、主题、字体、图标、菜单或公共控件时使用。覆盖 Rust GPUI 组件复用、状态、输入和缩放。
---

# FileTerm GPUI 组件

## 先找已有实现

- 先查 [GPUI 控件清单](../../../docs/quality/gpui-control-inventory.md)，从仓库根运行 `node apps/gpui/scripts/control-inventory.mjs` 定位相同控件。用 `--audit` 查看分级，逐项复核本次改动中的直接构造与显式样式是否已有公共实现。用 `--check-new` 检查新增硬编码颜色，勿用更新清单代替修复。新增或移除调用点时更新清单并执行 `--check`。
- 从 [ui.rs](../../../apps/gpui/src/ui.rs) 和同级 ui 目录查控件定义，再查业务调用、独立窗口及覆盖样式。按职责查找 form_input、Palette 的 action_button、panel_button、icon_button、close_button，以及 select、toggle、segmented、confirm 等模块。源码移动后按符号定位。
- 同类控件共用实现。先用已有参数或增加有明确语义的变体。缺少能力时优先封装 gpui-component，公共控件归入 `apps/gpui/src/ui/`，页面只组装布局、内容和行为。不要在各页重复手绘下拉、弹窗、按钮、滚动条或提示。
- 视图保留焦点、选区和瞬时交互。客户端专属非 UI 逻辑归 services，系统差异归 platform，任务和事件分发归 runtime。沿用现有接口，避免为一次样式修正移动业务模块。

## 表单与复合控件

- 普通输入复用 [ui::form_input、compact_input、form_textarea](../../../apps/gpui/src/ui.rs)。已有外框的搜索、锁屏和工具栏使用 embedded_input，多行命令和聊天输入使用 embedded_textarea。保留 InputState、TextareaState、等宽字体、选区及焦点处理。
- 使用 [selection::radio_card](../../../apps/gpui/src/ui/selection.rs) 提供卡片单选的无障碍标签、序号和禁用语义。保留工作区布局预览和 MCP 权限卡各自的排版。密码沿用 ui::secret_input，文字和图标操作分别从 Palette 的 action_button、icon_button 构造。
- 工具栏紧凑尺寸、终端查找快捷键、菜单锚点、编辑器输入法与提交方式按场景保留。
- 普通布尔开关统一使用 `ui::toggle::Toggle`。文件夹权限仅在支持递归时显示开关，开启后显示作用范围，提交期间禁用。
- 检查搜索的清空、Esc、无匹配和焦点返回。数字输入保留空草稿、前导零、范围、步长、失焦校验及单位，不把权限码转换为十进制。同步更新控件清单与[圆角预览](../../../docs/quality/region-previews/form-control-radius.html)，实时示例置顶，双端实际截图在下方折叠。

## 行内提示条

- 表单、弹窗、列表、设置页及面板内随内容布局的提示条统一用 [crate::ui::inline_notice](../../../apps/gpui/src/ui.rs) 包装 div 或行容器。标准弹窗错误优先用已接入该组件的 [crate::interaction::modal_error](../../../apps/gpui/src/interaction.rs)。修改旧提示时一并迁入，业务层不要重复绘制外框或覆盖圆角。
- 对照 [Tauri 的 InlineNotice](../../../apps/tauri/src/renderer/components/common/inline-notice/inline-notice.tsx) 区分 `info`、`success`、`warning`、`error`、`neutral`、`loading`。GPUI 由公共函数设置边框和 `unit(4.)` 圆角，调用方使用 Palette 配色并保留图标、多行换行、详情、重试、关闭、无障碍语义和焦点。圆角不跟随按钮形状。
- 纯字段说明、浮动反馈气泡、Toast、Tooltip 和独立对话框外壳沿用各自组件。对话框内的提示条仍遵守本节。新增变体同步更新[圆角预览](../../../docs/quality/region-previews/form-control-radius.html)，上方放实时示例，下方分组折叠双端实际截图。检查深浅主题、两种按钮形状与界面缩放。

## 主题与尺寸

- 按原版控件用途选择语义颜色，通过 Palette 和主题映射统一处理文字、图标、边框、背景与焦点。检查浅色、深色、自定义主题和圆角偏好。避免在页面硬编码主题色或为单个页面复制一套尺寸。
- 使用 ui_font、code_font 和既有本地字体回退链。普通图标沿用 icon 或 inherited_icon，图标颜色随控件状态变化。应用品牌和系统图标见[应用图标规则](../fileterm-app-icons/SKILL.md)。
- 按 [scale.rs](../../../apps/gpui/src/ui/scale.rs) 区分设计尺寸、界面缩放、字号增长和系统 DPI。沿用 unit、layout 和 text 的转换，已转换的值不重复缩放。设备像素只在需要的绘制边界换算。尺寸变化执行[控件对齐检查](../fileterm-control-alignment/SKILL.md)。

## 交互与回归

- 逐项核对默认、悬停、按下、焦点、选中、禁用、加载和错误状态。保持控件身份稳定，同屏重复项使用唯一 ID。验证键盘导航、输入法、弹出层关闭后焦点恢复、窄窗口裁切与滚动区域命中。
- 破坏性操作复用确认流程。验证点击后的实际状态、持久化和失败反馈。检查禁用项不触发、一次操作只执行一次。按原版区分整行切换、圆形指示器与方框勾选。
- 更改公共实现时覆盖受影响的不同调用场景，为状态或尺寸逻辑添加针对性回归测试。迁移与视觉修复同时执行[界面还原](../fileterm-gpui-parity/SKILL.md)，报告已验证范围和缺口。
