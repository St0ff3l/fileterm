# 终端底部的命令面板

第 21 批基准为 `origin/main` 的 `321d4f8f`。

## 3.03 选择模板和填写参数

[文件管理器](../../../apps/tauri/src/renderer/features/files/file-manager.tsx)或[本地终端](../../../apps/tauri/src/renderer/features/workspace/local-terminal-workspace.tsx) → [命令中心](../../../apps/tauri/src/renderer/features/commands/command-center.tsx) → [预览区](../../../apps/tauri/src/renderer/features/commands/command-preview-pane.tsx) → [参数替换](../../../apps/tauri/src/renderer/features/commands/command-utils.ts)。普通模板没有清单原先假设的参数弹窗。切换模板会重置参数，编辑中显示草稿。远程预览保留未填占位符，本地预览移除空值。

对照 [commands.css](../../../apps/tauri/src/renderer/styles/features/commands.css) 和 [GPUI 视图](../../../apps/gpui/src/commands/center/view.rs)，参数栏从 40 改为 26 px，字段高 20 px，前缀 10 px、输入 9 px。普通宽度限制 120 至 420 px，聚焦为 180 至 520 px。复用横向滚动，增加代码图标、参数数量和字段提示。编辑模板时变更参数不会覆盖草稿。清空操作显式刷新预览，避免字段为空但预览仍显示上次值。

[状态](../../../apps/gpui/src/commands/center.rs) → [替换逻辑](../../../apps/gpui/src/commands/parameters.rs) → [发送前校验](../../../apps/gpui/src/commands/center/delivery.rs)。Enter 走发送校验，Shift+Enter 不发送。[测试](../../../apps/gpui/src/commands/center/tests.rs)覆盖稀疏、重复编号、清空、切换目录与过期响应。[双端预览](../region-previews/index.html?client=compare&q=session-command-param-)覆盖空值、输入、清空和八参数溢出。使用合成数据，未发送命令。

## 3.09 发送范围与目标变化

[目标选择器](../../../apps/tauri/src/renderer/features/common/session-send-target-picker.tsx) → [GPUI 目标列表](../../../apps/gpui/src/commands/center/targets.rs) → [发送前重新校验](../../../apps/gpui/src/commands/center/delivery.rs)。当前与全部点击后收起，指定会话保留列表。记住选择、全选、重连和过期目标由上面的测试覆盖。已有[范围和选择会话截图](../region-previews/index.html?client=compare&q=workspace-send-)来自工作区，未作为这个入口的截图。Tauri 在下方空间不足且上方空间较大时上翻，GPUI 使用组件锚点，待实测窗口边缘。

## 尚未对齐

- GPUI 发送前检查实际文本和会话修订。Tauri 远程模板按钮条件较宽，空值和编辑态的实际发送结果尚待独立验证。保留保护，未向真实设备试发。
- [临时命令历史](../../../apps/gpui/src/commands/center/history.rs)清空会弹二次确认，Tauri 直接清空。继续核对取消、写入失败和两个窗口同时修改。未删除保护。
- 参数宽度动画、细小字号渲染、编辑区行号和窄窗滚动待实机核对。
