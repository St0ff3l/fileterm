# 终端查找与方向键操作

基准为 `321d4f8f`。从[右键](../../../apps/tauri/src/renderer/components/terminal-context-menu.tsx) → [打开查找](../../../apps/tauri/src/renderer/components/terminal-view-actions.ts) → [输入及按钮](../../../apps/tauri/src/renderer/components/terminal-find-bar.tsx) → [增量结果](../../../apps/tauri/src/renderer/components/use-terminal-view.ts)。样式在 [session.css](../../../apps/tauri/src/renderer/styles/features/session.css)。

[GPUI 查找条](../../../apps/gpui/src/ui/terminal/search.rs)调用[终端查找](../../../apps/gpui/src/services/terminal/search.rs)。对照了空查询、大小写、正则、Enter 和 Shift+Enter、上一条与下一条、350 毫秒延迟无匹配、手动提交即时无匹配、输出刷新与 Escape 关闭。关闭清空查询和选区，保留大小写与正则选项并恢复终端焦点。

[测试](../../../apps/gpui/src/ui/terminal/search/tests.rs)覆盖延迟提示、按钮焦点、被动刷新、跨高亮上限导航和宽字符换行。仍有差异。GPUI 空输入显示占位字，查询框焦点边框未随焦点变更，未命中宽度固定为 440，原版按内容调整。正则引擎、超长历史和三端输入法需要单独验证。本批仅核对，待修复与并排截图。
