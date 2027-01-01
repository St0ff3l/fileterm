# 代理与隧道

基准为 Tauri `321d4f8f` 的[管理器](../../../apps/tauri/src/renderer/features/proxies/proxy-manager-page.tsx)、[关联连接](../../../apps/tauri/src/renderer/features/proxies/ssh-proxy-assignment-dialog.tsx)和[样式](../../../apps/tauri/src/renderer/features/proxies/ssh-proxy-assignment-dialog.css)。

- 首页 → 代理与隧道 → 搜索、行双击与键盘激活。[行](../../../apps/gpui/src/library/rows.rs)和[菜单](../../../apps/gpui/src/library/route_menu.rs)使用类型、用户名、端口、脚本和转发规则，遮罩时限制搜索。嵌套按钮阻止行编辑。
- 行悬停或右键 → 编辑、删除。[操作](../../../apps/gpui/src/library/actions.rs)复用密钥的异步确认，展示引用数量。提交前核对页、锁定、类型、名称、活动与引用状态。仍有关联时保留确认并提示解绑。运行中的隧道禁用编辑和删除。启停直接提交，同一 ID 等待时不重复提交，离页后丢弃旧响应。
- 关联数 → [选择连接](../../../apps/gpui/src/library/assignments.rs) → 搜索分组或出口 → 复核自定义出口替换 → 返回选择。搜索按字段匹配，复核只展示主机，保留地址遮罩。表头与滚动列表共用边框，空结果居中，禁用提交时去掉主色。刷新仍丢弃已失效或受限制的待选项，避免提交过期授权。
- [14 组并排预览](../region-previews/index.html?client=compare&q=home-proxy-)采用[合成数据](../../../apps/gpui/src/visual/proxy_regions.json)。覆盖菜单、选择与复核、引用失败、隧道确认。定向测试见 `route_menu::tests`、`assignments::tests` 和 Metal 场景断言。未连接真实代理或启动隧道。

保存后在管理器顶部区分成功与刷新失败，下次打开清除。两个预览直接注入保存结果，未实测网络故障。待核对加载与失败时的焦点、滚动位置、跨窗口启停、窄屏、字体、表格色值、复核弹窗标题和三端输入行为。未盘点代理编辑器和跳板验证的全部子弹窗。
