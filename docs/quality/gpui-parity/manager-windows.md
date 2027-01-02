# 连接和命令管理器的独立窗口

## 第 63 批导入重试与独立搜索焦点

[Tauri 提交](../../../apps/tauri/src/renderer/hooks/use-app-shell-state.ts)在成功后关闭预览，失败时保留计划。GPUI 还会核对计划是否已被消费。[导入回归](../../../apps/gpui/src/manager/exchange/interaction_tests.rs)用隔离目录阻止传输数据库打开，令提交在获取连接库写锁之前失败。检查未写入、取消勾选仍有效、提交按钮恢复。恢复数据库后在原弹窗重试，仅导入选中的一项。已消费的计划由另一测试验证不能重复提交。

连接和命令管理器分别由 React 搜索输入框更新本窗口的 searchQuery。GPUI 的 search_field 点击后聚焦对应窗口的 InputState。[独立窗口回归](../../../apps/gpui/src/manager/tests.rs)同时打开两种管理器，重复打开命令窗口后依次点击搜索，核对输入前和重新渲染后焦点、输入值及窗口关闭后的主页。此处验证点击聚焦，未假设弹窗打开时自动聚焦。

基准为 `321d4f8f`。原版的[连接管理器](../../../apps/tauri/src/renderer/features/connections/connection-manager-modal.tsx#L592)和[命令管理器](../../../apps/tauri/src/renderer/features/commands/command-manager-modal.tsx#L615)都区分独立窗口、弹窗和内嵌页。GPUI [开窗](../../../apps/gpui/src/form_window.rs#L148)后进入[管理器](../../../apps/gpui/src/manager.rs)并按窗口选择搜索框、选中组和菜单状态。

| 路径                                                                     | 核对和修改                                                                                                                                                                                                                                                                                                                                                                     |
| ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 主窗口 → 打开独立管理器                                                  | 连接与命令分别使用原版的 `settings_ethernet` 和 `terminal`。按[标题栏网格](../../../apps/tauri/src/renderer/styles/features/session.css#L2775)设置 48px 高度。搜索框伸展填满中间列，左右各留出 12px 列距和 12px 外边距。保留标题和两侧空白的拖窗区域。设置窗口共用标题栏，不更改其搜索布局                                                                                     |
| 名称 → 选择排序方式                                                      | [原版表头](../../../apps/tauri/src/renderer/components/common/manager-sort-header/manager-sort-header.tsx)和 [GPUI 表头](../../../apps/gpui/src/ui/select.rs)按当前文字宽度定位箭头。搜索焦点使用[输入框样式](../../../apps/tauri/src/renderer/components/common/input/input-focus.css)对应的内描边。进程和网络等普通工作区搜索保留原控件                                      |
| 全部 → [选择分组](../../../apps/gpui/src/manager/rows.rs) → 输入过滤条件 | 按[原版页脚](../../../apps/tauri/src/renderer/styles/features/session.css#L3350)显示全部条目数、14px 分隔线、分组数，右侧显示当前分组。无可用分组时回到全部连接或全部命令。使用 32px 高度、16px 水平内边距、9px 间隔。深色按[表单皮肤覆盖](../../../apps/tauri/src/renderer/styles/features/component-skins/forms-skin.css#L694)使用主背景，浅色沿用侧栏色。内嵌页不生成此页脚 |
| 关闭独立窗口 → 返回原页面                                                | [窗口测试](../../../apps/gpui/src/manager/tests.rs)核对独立筛选词、分组选择、文件夹草稿和 Esc 取消，不覆盖主窗口搜索。对照[连接](../region-previews/index.html?client=compare&q=connection-manager)和[命令](../region-previews/index.html?client=compare&q=command-manager)使用[相同数据](../../../apps/gpui/src/visual/manager_regions.json)                                  |

## 展开后的入口

- [内嵌样式](../../../apps/tauri/src/renderer/styles/features/home.css#L371)保留 280px 搜索框、右侧 12px 留白和列表底部四行滚动空间。独立窗口去掉内容卡片边框与圆角。连接表头和列表预留 8px 滚动条，命令表格不预留，操作标题靠右。缩进只影响名称列。
- 自右下角展开[操作区](../../../apps/gpui/src/manager/actions.rs)后，连接可导入连接、导入文件夹、导出连接、新建文件夹或连接，命令提供新建文件夹或命令。按[原版尺寸](../../../apps/tauri/src/renderer/styles/features/session.css#L3416)限制宽度，窄窗换行。测试在 1040、760 和 640px 分别检查按钮范围、收起与搜索框位置。选择文件、解析导入、重名冲突与写出见下方记录。
- 从表头打开[排序](../../../apps/tauri/src/renderer/hooks/use-manager-sort.ts)，选择后同步同库的主窗口和独立窗口，连接、命令分开存储。搜索、分组、草稿、滚动位置和操作区开合仍按窗口独立。搜索从[目录与条目](manager-tree.md)查到[行操作](manager-rows.md)及[右键与删除确认](manager-actions.md)。
- 原先的预览数据只有组名，缺少父分组 ID，使两条示例连接停在根目录。本轮补齐父分组，并让[原版驱动](../../../apps/tauri/tests/browser/capture-dialog-previews.py)和 [GPUI 驱动](../../../apps/gpui/src/visual/region_previews/managers.rs)实际展开、点菜单、切排序及输入关键词。原版注入删除失败，GPUI 在确认前改变隔离条目，触发过期目标保护。重试后在写入前暂停，供[并排检查](../region-previews/index.html?client=compare&q=manage-)。提交图本身不证明磁盘写入成功。

## 验证结果与未完成项

- macOS 上 `cargo test --locked manager::` 通过 41 项。含跨窗排序、独立草稿、菜单按键、删除后子项归属、拖动落点及三种窗口宽度。选中排序项后，核对另一窗口和存储值，独立查询保持原值。
- [原版下拉](../../../apps/tauri/src/renderer/components/common/dropdown-select/dropdown-select.tsx)取触发器字号，再按选项宽度决定最小宽度。[GPUI 排序下拉](../../../apps/gpui/src/ui/select.rs)按选项文本、勾选列和边距测宽，至少 144px，打开时显示焦点内描边。并排图仍可见首项高亮背景、菜单阴影与输入框边框明暗不同。

尚未实机核对原生标题栏、跨窗拖放、读屏、所有缩放和中英文混合文本。离屏截图不能证明两个平台字体的栅格化或全部过渡帧一致。

## 导入预览的提交、取消与反馈

从[文件选择](manager-exchange-paths.md)进入[列表和策略](manager-import-list.md)。对照 [Tauri 预览组件](../../../apps/tauri/src/renderer/features/connections/connection-import-preview-modal.tsx)、[提交回调](../../../apps/tauri/src/renderer/hooks/use-app-shell-state.ts#L262)、[独立窗口](../../../apps/tauri/src/renderer/features/layout/app-standalone-windows.tsx)与 [GPUI 弹窗](../../../apps/gpui/src/manager/exchange/dialog.rs)。

- 主窗口和独立窗口共用预览。Tauri 独立管理器不加平台副标题栏，GPUI 已移除 Windows 额外的 4px 左缩进。预览按[卡片规则](../../../apps/tauri/src/renderer/styles/features/modal-components.css#L2663)限宽 760px、限高 720px，保留 32px 视口余量。在 600px 窄窗内，[原版背景网格](../../../apps/tauri/src/renderer/styles/features/modals.css)的起点是 24px。GPUI 也按可用空间调整偏移。长列表仅滚动正文。
- 取消、关闭、点背景退出时释放计划。没有选中有效连接时禁用确认。提交时保留列表和策略，禁用复选框、下拉、关闭、取消、背景与 Esc，并拦截重复提交。成功只关闭原预览，按新增、覆盖、跳过和失败汇总结果。独立管理器在[自己的窗口](../../../apps/gpui/src/form_window.rs)显示[可关闭的提示](../../../apps/gpui/src/status.rs)，15 秒后消失，关闭窗口和锁屏不向主窗口转发。
- [提交命令](../../../crates/fileterm-runtime/src/commands/import_commands.rs#L129)先取连接库锁。[写入服务](../../../crates/fileterm-runtime/src/services/connections.rs#L546)在读写配置前已取走计划，发生错误时可能已有部分写入。GPUI 成功或失败后都重新读取连接库。失败保留勾选和策略，只有计划仍在才可重试。过期时要求重新选择文件，避免重复导入。Tauri 在异常时通过全局状态提示并恢复提交按钮，GPUI 在弹窗内提示，遮罩开启时隐藏错误详情。
- 本轮 17 项连接导入与导出测试通过。[交互测试](../../../apps/gpui/src/manager/exchange/interaction_tests.rs)用隔离库验证勾选子集写入、提交时 Esc、过期计划、取消、子窗口提示范围和计时。[双端预览](../region-previews/index.html?client=compare&q=connection-import)用相同的[合成数据](../../../apps/gpui/src/visual/import_regions.json)覆盖默认、覆盖、另存、清空选择、全无效、提交、滚动到底和 600px 窄窗。提交截图冻结在等待状态，不写入真实连接。
- 待验项包括三端原生文件对话框、实际读屏与窗口焦点恢复、部分写入后的恢复和不同语言下极长错误信息。并排图仍可见字体渲染、阴影、滚动条常显时机和窄窗背景列表列宽差异。

## 第 60 批补录测试

connection-import-preview-modal.tsx 与 use-app-shell-state.ts 的提交回调对应 manager/exchange/dialog.rs。interaction_tests.rs 验证提交期间禁用关闭和 Esc、只导入选中项、计划失效后保留选择且禁止重放、取消关闭。可重试错误的真实再次提交仍需验证。

## 第 61 批测试依据 · 8.01

[GPUI 回归](../../../apps/gpui/src/manager/tests.rs) 中的 `standalone_managers_do_not_navigate_the_main_window` 于第 60 批全套测试通过。打开连接和命令管理器，重复打开去重、操作菜单及关闭后主页不变。独立窗口搜索焦点待验。
