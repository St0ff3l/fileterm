---
name: fileterm-button-alignment
description: 新增或调整 FileTerm 桌面按钮、菜单、下拉框、分段选项、工具栏或弹窗操作时使用。按按钮高度选择字号、图标与间距，排查文字偏移、裁切或宽度跳动。检查按钮清单，按 Windows 与 Linux 三档缩放验证中英文。
---

# FileTerm 按钮对齐

## 先确认影响范围

1. 从仓库根目录运行 `node apps/tauri/scripts/button-inventory.mjs`。按文件和类名查调用方、封装实现和样式覆盖，优先核对 `text`、`mixed`，手查透传的 children、renderValue 和 renderOption。
2. 对照[按钮清单](../../../docs/quality/button-inventory.md)确定受影响的窗口和操作状态。沿用[公共控件约束](../fileterm-common-components/references/controls.md)和[跨平台规则](../fileterm-multiplatform-desktop/SKILL.md)。
3. 入口变化后运行 `node apps/tauri/scripts/button-inventory.mjs --write`，检查差异，再用 `--check` 校验统计。新增封装时更新扫描器的识别规则和自检样例。

## 按实际高度选尺寸

先检查最终渲染高度。默认 Button 是 36px，放进弹窗页脚后可能只有 32px。下表单位为 CSS px，界面字号设置为 100%。中文三档只用于 Windows、Linux，其他情况使用默认值。保持用户字号缩放有效，图标保持固定尺寸。

| 高度及用途          | 默认字号 | 中文 100% | 中文 125% | 中文 150% | 图标 | 图文间距 | 每侧内边距 |
| ------------------- | -------: | --------: | --------: | --------: | ---: | -------: | ---------: |
| 26 管理器浮动栏     |       11 |        11 |      11.5 |        11 |   13 |        4 |       6–10 |
| 28 compact / sm     |       11 |        11 |      11.5 |        11 |   14 |        6 |         12 |
| 32 panel / 弹窗页脚 |       12 |        13 |      12.5 |      12.5 |   14 |        6 |    12 / 14 |
| 36 regular / md     |       13 |      13.5 |        13 |        13 |   16 |        8 |         20 |
| 40 prominent / lg   |       14 |        14 |        14 |        14 |   16 |        8 |         24 |
| 44 首页主操作       |       14 |        14 |        14 |        14 |   18 |        8 |         24 |

- 在 [foundations.css](../../../apps/tauri/src/renderer/styles/tokens/foundations.css) 维护 `--button-font-size-sm/panel/md/lg` 对应的四档字号。优先传 Button 的 size 和 icon，原生文字按钮复用同档变量。弹窗操作与面板共用 panel 字号。避免用全局正文变量给单个按钮降级。
- 面板和弹窗操作默认字重 500，浮动栏和首页主操作默认 600。保留纯图标按钮、分段选项和下拉框的独立尺寸。首页打开 AI 侧栏后按 36px 档显示，左右内边距各 16px。
- 狭窄容器先检查内边距、图标槽和可换行空间。服务器三按钮为容纳 234–240px 宽面板，图文间距与左右内边距各用 4px。复测连接中、已连接、320px 宽的路径收藏和设置页长英文文案。确需省略时保留完整可访问名称。

## 定位并修正

- 带图标时横向按整组内容居中。用 StableButtonLabel 保持不同状态的宽度。图标和长短备用文案并存时，参考路径收藏和主题保存的 `stable-icon-action`，把隐藏占位分摊到整组。测量真实图文间距，切换前后验证宽度和中心。
- 优先让 Button 接收字符串或数字。原生单行按钮只给可见文案包一层 [AlignedLabel](../../../apps/tauri/src/renderer/components/common/icon-label/icon-label.tsx)，指定 `alignTo="button"`。独立行用默认行框，侧栏用 SidebarAlignedLabel。多行卡片保留层次，纯图标保留可访问名称，系统绘制的选择器按平台实测。
- 分开测文字和 SVG。核对 Canvas 字形边界、DOM 基线及控件边缘在物理像素上的取整。英文同时看 Import Folder 和 New Folder 的基线。确认省略号、下伸字母、图标旋转、选中态字重和焦点环都正常。
- 避免给单个文案写固定偏移。字体加载和弹窗入场动画结束后再测一次，检查动画是否仍持有 transform。保留退出动画的结束状态。

## 验证

在仓库根目录执行以下回归。浏览器脚本需要 Playwright、esbuild 和对应浏览器，独立安装时用 `PLAYWRIGHT_MODULE_PATH`、`ESBUILD_MODULE_PATH` 指向模块目录。

```sh
node apps/tauri/scripts/button-inventory.mjs --check
npm run test:renderer -w @fileterm/tauri
npm run build:renderer -w @fileterm/tauri
node apps/tauri/tests/browser/bundled-fonts.mjs
node apps/tauri/tests/browser/sidebar-font-alignment.mjs
```

- Windows 用 WebView2 或 Edge，Linux 用 WebKitGTK。各测 100%、125%、150%，分别记录系统缩放、WebView 缩放、实际 devicePixelRatio 和截图宽度。WebKitGTK 页面缩放可能不改变 CSS resolution。WSL 页面缩放、模拟平台和原生桌面分开标注。
- 尺寸改动同步更新本表和 bundled-fonts.mjs 的构建样式断言。按实际高度依次核对字号、图标宽度与间距，同档保持一致。核对正常、预留加载槽、加载和禁用四种状态的宽高。改字号后允许自然宽度改变。
- Windows 和 Linux 在「界面字体」中从 HarmonyOS Sans 切到「系统字体」，重载设置后切回默认。核对中英文对齐随字体更新、选择能恢复、代码字体不变。macOS 从系统默认切到 HarmonyOS Sans 再切回。
- 另查内置字体、导入字体和缺字回退。覆盖窄窗口、长文案、禁用、选中、加载、失败和重试。检查文字可见边界与上下留白，奇数像素差允许上下相差一个物理像素。单列偏差较大的样本。
- 按[开发版识别与预览](../../../docs/quality/desktop-ui-preview.md)核实桌面进程。报告静态入口数、实际渲染样本和未测项，记录工具与产物到本机 LOCAL_TEST_TOOLS.md。
