# FileTerm 默认界面字体

- 从华为设计文档的官方资源包中取出 HarmonyOS Sans 和 HarmonyOS Sans SC 可变字体，保留原始文件、版权声明和许可。将来源和校验值纳入现有字体打包检查。
- Windows、Linux 和 Web 共用默认界面字体。保留 macOS 原字体栈、用户明确选择的字体、品牌字标和终端等宽字体。
- macOS 可在「界面字体」中显式选择「HarmonyOS Sans」，中英文分别使用内置的两份字体。选择「系统默认」可恢复原字体栈。
- Windows 和 Linux 可选择「系统字体」。主题保存该选择，加载时按本机的 `system-ui` 解析，中文缺字优先尝试 Windows 的微软雅黑或 Linux 的 Noto Sans CJK SC，再用随包字体。切回「HarmonyOS Sans（默认）」会清除该选择。
- 在设置中标出默认字体，在「关于」页直接展示使用声明并提供离线协议全文。
- 生产打包检查验证两份字体及原始协议的 SHA-256。Chrome 和 WebKit 分别检查四个平台的默认值、手动选择、恢复默认与离线许可。Web 由桥接层统一标记为 `web`，不按浏览器宿主系统区分。
- 去掉 Linux 首页按钮为旧字体设置的上移补偿。浏览器以 1、1.25、2 倍像素比检查中英文按钮和侧栏，未见裁切。另用 Windows Edge 和 WSL WebKitGTK 在 100%、125%、150% 下检查「系统字体」的中英文控件。Linux 使用 WebView 页面缩放，未覆盖原生桌面分数缩放和 Windows WebView2。
