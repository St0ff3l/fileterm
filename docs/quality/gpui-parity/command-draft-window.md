# 临时命令保存到命令管理器

Tauri 和 Web 的命令中心在“保存到命令管理器”时原先只传递命令文本，忽略当前“发送后附加回车”选项，导致关闭该选项后打开的新模板仍默认启用。GPUI 已将文本和选项一起传给独立表单。

现在 Tauri 的窗口请求和 Web 浮层事件都携带可选的 `appendCarriageReturn`，各自的新建表单使用该值；未提供时保持既有默认开启，编辑已有模板仍以原模板为准。桌面窗口沿现有 URL 编码传递，特殊字符不改变命令内容。

[浏览器组件回归](../../../apps/tauri/tests/browser/command-draft-window.mjs)验证临时命令关闭回车、Web 表单及保存结果、旧入口默认值与桌面表单状态；Tauri 和 Web 桥接测试检查参数。Rust 源码提取的隔离测试检查窗口查询参数中的 true、false、缺省及特殊字符，实际 Tauri 代码已通过 `cargo check --tests`，原生窗口尚未运行。GPUI 窗口回归验证关闭回车后新表单仍为关闭；真实终端及跨平台原生窗口尚待实机。

[关闭回车状态双端预览](../region-previews/index.html?client=compare&q=command-draft-no-cr)由两端实际组件使用同一合成草稿渲染四种外观，GPUI 为 125% 截图；细微视觉差异留待最终验收。测试使用合成命令，不发送真实终端输入。
