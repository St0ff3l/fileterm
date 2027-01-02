---
name: fileterm-common-components
description: 修改 FileTerm renderer 的 React/TSX、组件 CSS、主题 token、公共控件或 UI 图标时使用；统一组件复用、主题变量和本地 SVG 规则。
---

# FileTerm 通用组件与主题

目标：复用公共交互，让内置和自定义主题通过同一条变量链路生效。路径以当前源码为准。

GPUI 原生界面使用 [GPUI 组件规范](../fileterm-gpui-components/SKILL.md)。跨端还原时，本技能用于确定 React 原版的控件结构、主题和交互。

## 实现边界

- 新公共视觉组件放 `apps/tauri/src/renderer/components/common/<name>/`，组件 CSS 共址；业务组件放 `features/<feature>/`。
- `features/common/` 保留行为工具、辅助组件和兼容 re-export；`styles/features/` 是迁移区，不新增组件皮肤。
- 具体颜色只进入主题 `--ref-*`；`styles/tokens/semantic.css` 映射语义变量；组件只消费语义变量，不写 hex/rgb、`--ref-*` 或旧兼容别名。布局、尺寸与排版数值可在组件 CSS 定义。
- 新颜色补齐四个内置主题与 `app/theme-config.ts` 的运行时映射；`--focus-outline` 只用于描边/光环，主按钮用 `--action-primary-*`。
- 表单用 `DropdownSelect`，箭头随实际控件高度缩放；破坏性操作用 `ConfirmActionDialog`，禁止业务原生 select / `window.confirm()`。
- 新增纵向滚动默认复用 `features/common/vertical-scrollbar.tsx` 并隐藏原生纵向滚动条；横向、第三方编辑器内部及协议组件自带滚动可保留专用实现。
- UI 图标使用本地 SVG / `AppIcon` 和 currentColor，按功能域归档；应用身份资产与 UI 图标隔离，不引入 WebFont 或 CDN。
- 同组按钮高度、圆角和内边距一致，异步操作防止重复提交并保留错误反馈。
- 卡片与面板的底部操作栏（footer）与主体保持同一背景色，仅用 1px `--border-subtle` 分隔，不为 footer 单独填充 `--surface-hover`、`--surface-inset` 等异色灰底。
- 输入框、textarea 与下拉框聚焦/展开时禁止新增彩色描边，统一消费 `--input-focus-shadow`（中性 inset 内环＋加深外阴影）；复合输入仅外壳绘制一次。既有 hover 反馈（包括文件工具栏蓝框）保持不变；按钮、复选/单选与校验状态不跟随重置。forced-colors 下保留系统键盘焦点回退，详见控件约束。
- 深色输入只保留中性内环，不绘制外部深色底层；亮色可用轻量外阴影。路径/筛选、运行时隧道和命令代码区使用既有单层 1px 边框反馈，禁止与硬内环叠成粗边。终端底部命令输入栏保持原样。

## 表单与复合控件

- 普通表单复用 [Input、Textarea](../../../apps/tauri/src/renderer/components/common/input/input.tsx)。搜索栏、数字框等已有外框或依赖直接子元素的控件使用 `Input sizeVariant="embedded"`，由外层负责图标、焦点环和单位。需要组件内置前后缀时使用标准尺寸。
- 密码和令牌显隐复用 [PasswordToggle](../../../apps/tauri/src/renderer/components/common/input/password-toggle.tsx)，提供本地化标签、当前可见性与禁用条件。保留已保存凭据的清除、撤销和占位逻辑。
- 普通文字动作使用 Button，紧凑行内操作可用 compact 和 ghost。保留 StableButtonLabel 加载占位及二次确认。盾牌开关、代码编辑器等需要专用内容或键盘语义的控件保留原交互。
- 普通布尔开关统一使用 `ToggleSwitch`。文件夹权限仅在支持递归时显示开关，开启后显示作用范围，提交期间禁用。
- 检查搜索的清空、Esc、无匹配和焦点返回。数字输入保留空草稿、前导零、范围、步长、失焦校验及单位，不把权限码转换为十进制。同步更新控件清单与[圆角预览](../../../docs/quality/region-previews/form-control-radius.html)，实时示例置顶，双端实际截图在下方折叠。

## 行内提示条

- Tauri 和 Docker Web 的表单、弹窗、列表、设置页及面板内，凡随内容布局的信息、结果、警告和加载提示，统一使用 [InlineNotice](../../../apps/tauri/src/renderer/components/common/inline-notice/inline-notice.tsx)。已有同类提示在修改时也迁入。不要单独用 div、p 或仅挂 modal-error 类重做外框。
- 按含义设置 `tone`，可选 `info`、`success`、`warning`、`error`、`neutral`、`loading`。默认使用 div，需要段落语义时用 `as="p"`。通过 [公共样式](../../../apps/tauri/src/renderer/components/common/inline-notice/inline-notice.css) 统一使用 `--radius-sm`（4px），不跟随按钮形状，不在业务 CSS 覆盖圆角。图标、多行内容、详情、重试和关闭操作放入 children，保留原有 alert/status 语义、焦点和异步状态。
- 纯字段说明、浮动反馈气泡、Toast、Tooltip 和独立对话框外壳沿用各自组件。对话框内的提示条仍遵守本节。新增变体同步检查 [GPUI 规范](../fileterm-gpui-components/SKILL.md) 和[圆角预览](../../../docs/quality/region-previews/form-control-radius.html)，上方放实时示例，下方分组折叠双端实际截图，检查深浅主题与两种按钮形状。

## 按需细节

- 修改 token、自定义主题、颜色迁移、首屏主题或编辑器主题时，读 [主题实现与迁移](references/theme-contract.md) 对应章节。
- 修改具体控件、图标、选择状态或系统指标时，读 [公共控件与资产约束](references/controls.md) 对应条目。
- 新增或调整输入框、多行文本框、下拉框、按钮等控件的尺寸、字体、图标、内边距与缩放时，按[控件对齐 skill](../fileterm-control-alignment/SKILL.md)核对清单和实测范围。
- 原生窗口、平台差异与快捷键另读 [跨平台 skill](../fileterm-multiplatform-desktop/SKILL.md)。

## 验证与完成

组件/CSS 改动前后运行（仓库根目录，均需 `rg` 和 Git；Windows 入口需要 Git for Windows）：

```bash
bash .agents/skills/fileterm-common-components/scripts/check-css-contract.sh
```

Windows PowerShell：

```powershell
pwsh -NoProfile -File .agents/skills/fileterm-common-components/scripts/check-css-contract.ps1
```

对比已有债务与本次新增问题，不为通过检查顺手重写无关样式。检查器全量检查 semantic.css 和公共组件；feature CSS 只阻塞相对 `CSS_CONTRACT_BASE`（默认 `origin/main`）的 merge-base 变更文件及未跟踪文件，避免历史债务阻塞。需要其他基准时设置该环境变量。它也检查十六进制、颜色函数和 CSS 命名颜色；四个主题文件检查是否缺失。feature TSX 行内颜色、原生 select/confirm 和自定义主题映射需另外检查。

运行改动文件的 Prettier 检查及 AGENTS.md 要求的代码门禁。验证受影响主题、自定义 accent、控件状态和平台分支；报告结果、历史债务与未验证平台。
