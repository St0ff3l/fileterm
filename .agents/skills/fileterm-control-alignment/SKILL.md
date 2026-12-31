---
name: fileterm-control-alignment
description: 新增或调整 FileTerm GPUI、Tauri 和 Web 的输入框、搜索框、数值框、多行文本框、下拉框、按钮、菜单和分段选项时使用。按控件外框选择字号与间距，排查偏移、裁切和宽度跳动。核对控件清单，在 Windows 与 Linux 三档缩放下验证中英文。
---

# FileTerm 控件对齐

## GPUI 原生控件

从仓库根运行 `node apps/gpui/scripts/control-inventory.mjs` 查看 Rust 控件位置，按[GPUI 控件清单](../../../docs/quality/gpui-control-inventory.md)区分公共调用、直接构造和样式命中。用 `--audit` 按等级检查，结合控件用途处理复核项。用 `--check-new` 对照 HEAD 检查新增违规，已提交的分支改动请在命令末尾指定合并基准提交。调用入口变化后用 `--write` 更新统计，复核差异并运行 `--check`。新增封装时同步识别规则和 `--self-test` 用例。静态命中数与实际渲染数量分开报告。先查 [GPUI 组件规范](../fileterm-gpui-components/SKILL.md)和 Rust 调用点。以下清单扫描、CSS 修正和浏览器命令仅用于 Tauri/Web 原版。GPUI 改动按下表核对原版设计尺寸，按实际布局和字体度量修正并执行[原生验收](../fileterm-gpui-parity/SKILL.md)。

分别测量外框、行高、文本基线、光标、图标与命中区。先归一化界面缩放，再比较设计尺寸。检查奇数物理像素取整、字号独立增长、长选项和加载槽占位。额外组合 125% 系统缩放与 125% 界面字号，核对中英文切换和焦点边框不引起布局跳动。

## Tauri 与 Web 影响范围

1. 从仓库根目录运行 `node apps/tauri/scripts/control-inventory.mjs`。按文件和类名查调用方、封装和样式覆盖。表单查 `input`、`search`、`number`、`textarea`、`field` 和 `control`，按钮查 `text`、`mixed`。手查透传的 children、renderValue 和 renderOption。
2. 对照[控件清单](../../../docs/quality/control-inventory.md)确定受影响的窗口和操作状态。沿用[公共控件约束](../fileterm-common-components/references/controls.md)和[跨平台规则](../fileterm-multiplatform-desktop/SKILL.md)。
3. 入口变化后运行 `node apps/tauri/scripts/control-inventory.mjs --write`，检查差异，再用 `--check` 校验统计。新增封装时更新扫描器的识别规则和自检样例。

## 按实际高度选尺寸

清单中的 size 只记录源码声明。测量最终外框高度，例如默认 Button 在弹窗页脚为 32px，Input 看外层 `.ft-input-wrapper`。下表单位为 CSS px，界面字号设置为 100%。中文三档只用于 Windows、Linux，其他情况使用默认值。图标、图文间距和每侧内边距三列仅适用于按钮。

| 高度及用途          | 默认字号 | 中文 100% | 中文 125% | 中文 150% | 图标 | 图文间距 | 每侧内边距 |
| ------------------- | -------: | --------: | --------: | --------: | ---: | -------: | ---------: |
| 26 管理器浮动栏     |       11 |        11 |      11.5 |        11 |   13 |        4 |       6–10 |
| 28 compact / sm     |       11 |        11 |      11.5 |        11 |   14 |        6 |         12 |
| 32 panel / 弹窗页脚 |       12 |        13 |      12.5 |      12.5 |   14 |        6 |    12 / 14 |
| 36 regular / md     |       13 |      13.5 |        13 |        13 |   16 |        8 |         20 |
| 40 prominent / lg   |       14 |        14 |        14 |        14 |   16 |        8 |         24 |
| 44 首页主操作       |       14 |        14 |        14 |        14 |   18 |        8 |         24 |

- 在 [foundations.css](../../../apps/tauri/src/renderer/styles/tokens/foundations.css) 维护 `--control-font-size-sm/panel/md/lg`。Button 的同档字号引用这些变量。保留用户字号缩放，避免局部写死字号。
- Input 传 `sizeVariant`，DropdownSelect 传 `size`。默认表单用 md，侧栏用 panel。常规表单左右内边距用 `--control-field-padding-x`（10px），含图标的检索框单独核对图标槽。外框包含边框，输入元素填满剩余高度，避免按固定 2px 扣边。普通多行文本框沿用 md 字号，按内容设置行高和最小高度。代码区、终端和紧凑标签保留各自的排版。
- Button 优先传 size 和 icon，原生文字按钮复用同档变量。面板和弹窗操作默认字重 500，浮动栏和首页主操作默认 600。保留纯图标按钮和分段选项的独立尺寸。首页打开 AI 侧栏后按 36px 档显示，左右内边距各 16px。
- 狭窄容器先检查内边距、图标槽和可换行空间。服务器三按钮为容纳 234–240px 宽面板，图文间距与左右内边距各用 4px。复测连接中、已连接、320px 宽的路径收藏和设置页长英文文案。确需省略时保留完整可访问名称。

## 定位并修正

- 同屏比对相邻控件，记录外框、文字节点的计算字号、内边距和可见边界。检查原生 input、textarea、组件外壳、主题覆盖和 `font: inherit`。以回看行数 `6000` 和上方 `WebGL` 为一组，覆盖空值、占位符、聚焦、输入、禁用和错误态。数值框保留范围校验、键盘步进与光标，不给可编辑文字套 AlignedLabel。
- 下拉框同时检查收起值和展开项。自绘的单行收起值用 `alignTo="field"` 按当前字形居中，检查 `WebGL` 和 `Regular (400)`。展开项和并排按钮保留共享英文基线。Windows/Linux 核对 Portal 菜单与触发器字号，macOS 检查可见外壳、原生 select 和 option。长文案先调可用宽度或换行，检查资源监控间隔、AI 协议、同步策略及窄面板。

- 带图标时横向按整组内容居中。用 StableButtonLabel 保持不同状态的宽度。图标和长短备用文案并存时，参考路径收藏和主题保存的 `stable-icon-action`，把隐藏占位分摊到整组。测量真实图文间距，切换前后验证宽度和中心。
- 优先让 Button 接收字符串或数字。原生单行按钮只给可见文案包一层 [AlignedLabel](../../../apps/tauri/src/renderer/components/common/icon-label/icon-label.tsx)，指定 `alignTo="button"`。独立行用默认行框，侧栏用 SidebarAlignedLabel。多行卡片保留层次，纯图标保留可访问名称，系统绘制的选择器按平台实测。
- 分开测文字和 SVG。核对 Canvas 字形边界、DOM 基线及控件边缘在物理像素上的取整。英文同时看 Import Folder 和 New Folder 的基线。确认省略号、下伸字母、图标旋转、选中态字重和焦点环都正常。
- 快捷键按钮用 `<AlignedLabel as="kbd" alignTo="button">` 按整组按键的字形居中。检查 Ctrl+Shift+T、加减号和方向键。录入冲突用公共 FeedbackBubble 的 warning 提示，保持录入焦点和行高。
- 避免给单个文案写固定偏移。字体加载和弹窗入场动画结束后再测一次，检查动画是否仍持有 transform。保留退出动画的结束状态。

## 验证

在仓库根目录执行以下回归。浏览器脚本需要 Playwright、esbuild 和对应浏览器，独立安装时用 `PLAYWRIGHT_MODULE_PATH`、`ESBUILD_MODULE_PATH` 指向模块目录。

```sh
node apps/tauri/scripts/control-inventory.mjs --check
npm run test:renderer -w @fileterm/tauri
npm run build:renderer -w @fileterm/tauri
node apps/tauri/tests/browser/bundled-fonts.mjs
node apps/tauri/tests/browser/input-focus.mjs
node apps/tauri/tests/browser/sidebar-font-alignment.mjs
```

- Windows 用 WebView2 或 Edge，Linux 用 WebKitGTK。各测 100%、125%、150%，分别记录系统缩放、WebView 缩放、实际 devicePixelRatio 和截图宽度。WebKitGTK 页面缩放可能不改变 CSS resolution。WSL 页面缩放、模拟平台和原生桌面分开标注。
- 尺寸改动同步更新本表、bundled-fonts.mjs 的构建样式断言和 input-focus.mjs 的组件断言。各档检查字号、图标和间距。额外在 125% 设备缩放下将界面字号调到 125%，核对单行高度、光标、占位符、长选项和多行内容。按钮核对正常、预留加载槽、加载和禁用四种状态的宽高。
- Windows 和 Linux 在「界面字体」中从 HarmonyOS Sans 切到「系统字体」，重载设置后切回默认。核对中英文对齐随字体更新、选择能恢复、代码字体不变。macOS 从系统默认切到 HarmonyOS Sans 再切回。
- 另查内置字体、导入字体和缺字回退。覆盖窄窗口、长文案、禁用、选中、加载、失败和重试。检查文字可见边界与上下留白，奇数像素差允许上下相差一个物理像素。单列偏差较大的样本。
- 按[开发版识别与预览](../../../docs/quality/desktop-ui-preview.md)核实桌面进程。报告静态入口数、实际渲染样本和未测项，记录工具与产物到本机 LOCAL_TEST_TOOLS.md。
