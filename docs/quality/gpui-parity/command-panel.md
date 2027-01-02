# 终端底部的命令面板

第 21 批基准为 `origin/main` 的 `321d4f8f`。

## 3.03 选择模板和填写参数

[文件管理器](../../../apps/tauri/src/renderer/features/files/file-manager.tsx)或[本地终端](../../../apps/tauri/src/renderer/features/workspace/local-terminal-workspace.tsx) → [命令中心](../../../apps/tauri/src/renderer/features/commands/command-center.tsx) → [预览区](../../../apps/tauri/src/renderer/features/commands/command-preview-pane.tsx) → [参数替换](../../../apps/tauri/src/renderer/features/commands/command-utils.ts)。普通模板没有清单原先假设的参数弹窗。切换模板会重置参数，编辑中显示草稿。远程预览保留未填占位符，本地预览移除空值。

对照 [commands.css](../../../apps/tauri/src/renderer/styles/features/commands.css) 和 [GPUI 视图](../../../apps/gpui/src/commands/center/view.rs)，参数栏从 40 改为 26 px，字段高 20 px，前缀 10 px、输入 9 px。普通宽度限制 120 至 420 px，聚焦为 180 至 520 px。复用横向滚动，增加代码图标、参数数量和字段提示。编辑模板时变更参数不会覆盖草稿。清空操作显式刷新预览，避免字段为空但预览仍显示上次值。

[状态](../../../apps/gpui/src/commands/center.rs) → [替换逻辑](../../../apps/gpui/src/commands/parameters.rs) → [发送前校验](../../../apps/gpui/src/commands/center/delivery.rs)。Enter 走发送校验，Shift+Enter 不发送。[测试](../../../apps/gpui/src/commands/center/tests.rs)覆盖稀疏、重复编号、清空、切换目录与过期响应。[双端预览](../region-previews/index.html?client=compare&q=session-command-param-)覆盖空值、输入、清空和八参数溢出。使用合成数据，未发送命令。

## 3.09 发送范围与目标变化

[目标选择器](../../../apps/tauri/src/renderer/features/common/session-send-target-picker.tsx) → [GPUI 目标列表](../../../apps/gpui/src/commands/center/targets.rs) → [发送前重新校验](../../../apps/gpui/src/commands/center/delivery.rs)。当前与全部点击后收起，指定会话保留列表。记住选择、全选、重连和过期目标由上面的测试覆盖。已有[范围和选择会话截图](../region-previews/index.html?client=compare&q=workspace-send-)来自工作区，未作为这个入口的截图。Tauri 在下方空间不足且上方空间较大时上翻，GPUI 使用组件锚点，待实测窗口边缘。

## 尚未对齐

- [临时命令历史](../../../apps/gpui/src/commands/center/history.rs)清空会弹二次确认，Tauri 直接清空。继续核对取消、写入失败和两个窗口同时修改。未删除保护。
- 参数宽度动画、细小字号渲染、编辑区行号和窄窗滚动待实机核对。

## 3.10 历史记录清空

[原版终端栏](../../../apps/tauri/src/renderer/features/terminal/terminal-dock.tsx)按连接 ID 异步加载，切换后忽略旧请求。打开历史清空筛选，选中第一行和首个字段。单条删除过滤同名命令，清空按钮直接清空全部历史，包含被筛掉的记录，无确认或取消分支。发送成功后按命令去重，最新在前，保留 40 条。原版先改界面再写入，没有显式写入失败回滚。

[GPUI 终端栏](../../../apps/gpui/src/session/dock/mod.rs)在连接 ID 改变时重建状态。[历史操作](../../../apps/gpui/src/session/dock/history.rs)复用[共享存储](../../../crates/fileterm-runtime/src/commands/workspace_commands.rs)，写成功后同步同连接各分屏并收敛行号，失败保留列表并显示错误。保留这项保护。回归覆盖字段插入、单条移除和同连接两面板同步清空。未验证磁盘写失败、跨进程竞争和远程发送与清空交错，待补历史菜单截图。

## 3.11 终端修饰键与历史搜索

[原版双击判定](../../../apps/tauri/src/renderer/features/terminal/terminal-modifier-tap.ts) → [终端和历史焦点切换](../../../apps/tauri/src/renderer/features/terminal/terminal-dock.tsx)对照 [GPUI 事件](../../../apps/gpui/src/session/dock/focus.rs)与[窗口失焦](../../../apps/gpui/src/main.rs)。两次相同 Control 或 Meta 释放相隔严格小于 400 毫秒，组合键中断。终端切到命令输入或已打开的历史搜索，再次双击返回终端。失焦清除各分屏的按键记录。使用 GPUI 调度器时钟，测试可控制边界，保留原断言。原版历史面板打开时监听范围更宽，GPUI 限于终端、输入和搜索，系统快捷键与输入法待实机。

## 第 77 批 · 分屏单发与批量发送

[可见标签和当前窗格](../../../apps/tauri/src/renderer/hooks/use-workspace-tabs.ts)是两组不同的目标。右窗格激活时，当前会话写入 right，全部 SSH 会话写入 root、peer 各一次，指定会话只保留仍在列表的目标。[Tauri 模板执行](../../../apps/tauri/src/renderer/hooks/use-app-data-operations.ts)原先把 right 当作隐藏标签再次过滤。现在直接使用已解析的目标并去重。[GPUI 命令面板](../../../apps/gpui/src/commands/center/delivery.rs)原先把 right 也加入批量列表。现按根标签显示序号与当前标识，单发仍保留子窗格及其会话修订。切回左窗格后旧请求不能再提交。

[Tauri 底栏发送](../../../apps/tauri/src/renderer/hooks/workspace-tabs-session-actions.ts)在指定目标已失效时拒绝提交，[输入栏](../../../apps/tauri/src/renderer/features/terminal/terminal-dock.tsx)不再误写历史或清除草稿。成功回调只清除提交后没有修改的输入，与 GPUI 底栏一致。

[分屏预览](../region-previews/index.html?client=compare&q=workspace-send-split)由 Chrome 和 Metal 实际渲染。浏览器断言两个终端只列一个目标，模拟拒绝、延迟完成和正常清空。[Tauri 调用测试](../../../apps/tauri/tests/renderer/connection-host-trust.test.mjs)与 [GPUI 请求测试](../../../apps/gpui/src/commands/center/tests.rs)核对三种范围的目标 ID。[失效目标测试](../../../apps/tauri/tests/renderer/workspace-tab-navigation.test.mjs)核对提示和零写入。测试没有向真实 SSH 会话发送命令。

## 模板编辑与并发保存

两端发送按钮均检查实际替换后的命令和编辑状态；此前的 Tauri 空值与编辑态疑问已由[浏览器回归](../../../apps/tauri/tests/browser/command-template-delivery.mjs)覆盖。编辑模板时，Tauri/Web 收到其他窗口更新会保留草稿，保存带上开始编辑时的完整模板；保存期间禁用切换和编辑，失败后恢复草稿并提示。GPUI 原有草稿保护现在也通过[共享条件更新](../../../crates/fileterm-runtime/src/commands/profile_commands.rs)在库锁内再次核对，避免检查后被并发写入覆盖。旧调用保留无条件接口。

浏览器覆盖外部更新、旧版本提交、保存失败及切换；共享运行时新增[并发用例](../../../crates/fileterm-runtime/src/commands/tests/command_template_edit_race.rs)。未发送真实命令。保存冲突的独立双端截图、原生窗口测试和实际跨窗口验证仍待补；[命令列表预览](../region-previews/index.html?client=compare&q=session-command-list)仅展示常规状态。

命令管理器内嵌编辑、Tauri 独立表单和 Web 弹层也使用[同一表单入口](../../../apps/tauri/src/renderer/features/commands/command-form-host.tsx)：等待首次快照后固定原始模板，目标不存在时不能误建；失败保留输入并显示错误，成功才关闭。Web 另按弹层身份关闭，保存期间禁止 Escape 关闭。[浏览器回归](../../../apps/tauri/tests/browser/command-draft-window.mjs)覆盖这三个入口、加载、外部变更、失败、目标删除与叠层迟到回调；原生图形窗口与真实存储冲突仍待验。
