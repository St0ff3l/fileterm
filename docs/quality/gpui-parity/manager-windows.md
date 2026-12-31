# 连接和命令管理器的独立窗口

基准为 `321d4f8f`。原版的[连接管理器](../../../apps/tauri/src/renderer/features/connections/connection-manager-modal.tsx#L592)和[命令管理器](../../../apps/tauri/src/renderer/features/commands/command-manager-modal.tsx#L615)都区分独立窗口、弹窗和内嵌页。GPUI [开窗](../../../apps/gpui/src/form_window.rs#L148)后进入[管理器](../../../apps/gpui/src/manager.rs)并按窗口选择搜索框、选中组和菜单状态。

| 路径                                                                     | 核对和修改                                                                                                                                                                                                                                                                                                                                                                     |
| ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 主窗口 → 打开独立管理器                                                  | 连接与命令分别使用原版的 `settings_ethernet` 和 `terminal`。按[标题栏网格](../../../apps/tauri/src/renderer/styles/features/session.css#L2775)设置 48px 高度。搜索框伸展填满中间列，左右各留出 12px 列距和 12px 外边距。保留标题和两侧空白的拖窗区域。设置窗口共用标题栏，不更改其搜索布局                                                                                     |
| 名称 → 选择排序方式                                                      | [原版表头](../../../apps/tauri/src/renderer/components/common/manager-sort-header/manager-sort-header.tsx)和 [GPUI 表头](../../../apps/gpui/src/ui/select.rs)按当前文字宽度定位箭头。搜索焦点使用[输入框样式](../../../apps/tauri/src/renderer/components/common/input/input-focus.css)对应的内描边。进程和网络等普通工作区搜索保留原控件                                      |
| 全部 → [选择分组](../../../apps/gpui/src/manager/rows.rs) → 输入过滤条件 | 按[原版页脚](../../../apps/tauri/src/renderer/styles/features/session.css#L3350)显示全部条目数、14px 分隔线、分组数，右侧显示当前分组。无可用分组时回到全部连接或全部命令。使用 32px 高度、16px 水平内边距、9px 间隔。深色按[表单皮肤覆盖](../../../apps/tauri/src/renderer/styles/features/component-skins/forms-skin.css#L694)使用主背景，浅色沿用侧栏色。内嵌页不生成此页脚 |
| 关闭独立窗口 → 返回原页面                                                | [窗口测试](../../../apps/gpui/src/manager/tests.rs)核对独立筛选词、分组选择、文件夹草稿和 Esc 取消，不覆盖主窗口搜索。对照[连接](../region-previews/index.html?client=compare&q=connection-manager)和[命令](../region-previews/index.html?client=compare&q=command-manager)使用[相同数据](../../../apps/gpui/src/visual/manager_regions.json)                                  |

## 展开后的入口

- [内嵌样式](../../../apps/tauri/src/renderer/styles/features/home.css#L371)保留 280px 搜索框、右侧 12px 留白和列表底部四行滚动空间。独立窗口去掉内容卡片边框与圆角。连接表头和列表预留 8px 滚动条，命令表格不预留，操作标题靠右。缩进只影响名称列。
- 自右下角展开[操作区](../../../apps/gpui/src/manager/actions.rs)后，连接可导入连接、导入文件夹、导出连接、新建文件夹或连接，命令提供新建文件夹或命令。按[原版尺寸](../../../apps/tauri/src/renderer/styles/features/session.css#L3416)限制宽度，窄窗换行。测试在 1040、760 和 640px 分别检查按钮范围、收起与搜索框位置。选择文件、解析导入、重名冲突与写出仍需逐步核对。
- 从表头打开[排序](../../../apps/tauri/src/renderer/hooks/use-manager-sort.ts)，选择后同步同库的主窗口和独立窗口，连接、命令分开存储。搜索、分组、草稿、滚动位置和操作区开合仍按窗口独立。搜索从[目录与条目](manager-tree.md)查到[行操作](manager-rows.md)及[右键与删除确认](manager-actions.md)。
- 原先的预览数据只有组名，缺少父分组 ID，使两条示例连接停在根目录。本轮补齐父分组，并让[原版驱动](../../../apps/tauri/tests/browser/capture-dialog-previews.py)和 [GPUI 驱动](../../../apps/gpui/src/visual/region_previews/managers.rs)实际展开、点菜单、切排序及输入关键词。原版注入删除失败，GPUI 在确认前改变隔离条目，触发过期目标保护。重试后在写入前暂停，供[并排检查](../region-previews/index.html?client=compare&q=manage-)。提交图本身不证明磁盘写入成功。

## 验证结果与未完成项

- macOS 上 `cargo test --locked manager::` 通过 41 项。含跨窗排序、独立草稿、菜单按键、删除后子项归属、拖动落点及三种窗口宽度。选中排序项后，核对另一窗口和存储值，独立查询保持原值。
- [原版下拉](../../../apps/tauri/src/renderer/components/common/dropdown-select/dropdown-select.tsx)取触发器字号，再按选项宽度决定最小宽度。[GPUI 排序下拉](../../../apps/gpui/src/ui/select.rs)按选项文本、勾选列和边距测宽，至少 144px，打开时显示焦点内描边。并排图仍可见首项高亮背景、菜单阴影与输入框边框明暗不同。
- 继续从[管理器导入](../../../apps/tauri/src/renderer/hooks/use-app-shell-state.ts#L262)跟到[导入预览](../../../apps/tauri/src/renderer/features/connections/connection-import-preview-modal.tsx)与[GPUI 提交](../../../apps/gpui/src/manager/exchange.rs)。原版在提交期间禁用选择和关闭，成功才移除预览。GPUI 目前在提交后立即关闭预览，另弹结果窗口。行高、状态列、无效项透明度、失败后保留选项、重复提交与一次性计划如何兼容仍待修复。预览不应泄露被遮罩的地址或凭据。

尚未实机核对原生标题栏、跨窗拖放、读屏、所有缩放和中英文混合文本。离屏截图不能证明两个平台字体的栅格化或全部过渡帧一致。
