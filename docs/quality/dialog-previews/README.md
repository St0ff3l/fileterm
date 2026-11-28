# FileTerm 界面预览

预览覆盖 51 个弹窗、设置页面和独立窗口，包括“批量执行命令”与“批量运行记录”。每个界面都提供深色/浅色及胶囊圆角开启/经典小圆角四种组合，共 204 张截图。截图使用合成数据，不会启动桌面应用、建立真实连接或写入用户数据。

打开[可筛选预览索引](index.html)，可切换主题和按钮形状，也可按界面名称筛选。胶囊圆角开关关闭时，按钮恢复经典小圆角。

四份总览图：

- [深色 · 胶囊圆角](overview-dark.png)
- [浅色 · 胶囊圆角](overview-light.png)
- [深色 · 经典小圆角](overview-dark-classic.png)
- [浅色 · 经典小圆角](overview-light-classic.png)

## 重录截图

仓库根目录运行：

```bash
node apps/tauri/tests/browser/capture-dialog-previews.mjs
```

脚本用 Vite 打包当前 renderer 组件，在 Chromium 中注入合成数据，逐一截图深浅色和两种按钮形状。它会更新四个截图目录、四份总览图与 [metrics.json](metrics.json)。

只重录某一个界面时，可传入界面 ID，例如：

```bash
node apps/tauri/tests/browser/capture-dialog-previews.mjs --only form-control-radius
```

截图脚本需要 Python Playwright 与本机 Chromium/Chrome；可用 `PYTHON` 和 `PLAYWRIGHT_CHROMIUM_EXECUTABLE` 指定解释器及浏览器路径。

独立的[表单控件圆角预览](form-control-radius.html)更详细地展示输入框、下拉框、按钮与设置卡片半径；深浅色和按钮形状也包含在四套 PNG 中。

预览页面属于质量文档，截图以浏览器组件 fixture 展示 renderer，不是原生窗口截图。桌面运行和原生窗口验证遵循[开发版识别与预览说明](../desktop-ui-preview.md)。
