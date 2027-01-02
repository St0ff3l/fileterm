# 代理与隧道

## 第 63 批保存后的刷新结果

[复核弹窗](../../../apps/tauri/src/renderer/features/proxies/ssh-proxy-assignment-dialog.tsx)把 assignSshProxy 的返回值交给代理页 onSaved。共享命令在写入完成、推送快照失败时返回 Ok(false)。[GPUI 回调与回归](../../../apps/gpui/src/library/assignments.rs)按该结果刷新本地库，等列表重载后检查 assignment-notice 仍在且状态为失败。已切回主页时只有刷新失败才显示全局错误，锁屏后不显示迟到的消息。

测试直接传入回调结果，未制造真实推送故障。已有[保存成功](../region-previews/index.html?client=compare&q=home-proxy-saved)与[刷新失败](../region-previews/index.html?client=compare&q=home-proxy-stale)对照。

基准为 Tauri `321d4f8f` 的[管理器](../../../apps/tauri/src/renderer/features/proxies/proxy-manager-page.tsx)、[关联连接](../../../apps/tauri/src/renderer/features/proxies/ssh-proxy-assignment-dialog.tsx)和[样式](../../../apps/tauri/src/renderer/features/proxies/ssh-proxy-assignment-dialog.css)。

- 首页 → 代理与隧道 → 搜索、行双击与键盘激活。[行](../../../apps/gpui/src/library/rows.rs)和[菜单](../../../apps/gpui/src/library/route_menu.rs)使用类型、用户名、端口、脚本和转发规则，遮罩时限制搜索。嵌套按钮阻止行编辑。
- 行悬停或右键 → 编辑、删除。[操作](../../../apps/gpui/src/library/actions.rs)复用密钥的异步确认，展示引用数量。提交前核对页、锁定、类型、名称、活动与引用状态。仍有关联时保留确认并提示解绑。运行中的隧道禁用编辑和删除。启停直接提交，同一 ID 等待时不重复提交，离页后丢弃旧响应。
- 关联数 → [选择连接](../../../apps/gpui/src/library/assignments.rs) → 搜索分组或出口 → 复核自定义出口替换 → 返回选择。搜索按字段匹配，复核只展示主机，保留地址遮罩。表头与滚动列表共用边框，空结果居中，禁用提交时去掉主色。刷新仍丢弃已失效或受限制的待选项，避免提交过期授权。
- [18 组并排预览](../region-previews/index.html?client=compare&q=home-proxy-)采用[合成数据](../../../apps/gpui/src/visual/proxy_regions.json)。覆盖菜单、选择与复核、引用失败、隧道确认。定向测试见 `route_menu::tests`、`assignments::tests` 和 Metal 场景断言。未连接真实代理或启动隧道。

保存后在管理器顶部区分成功与刷新失败，下次打开清除。两个预览直接注入保存结果，未实测网络故障。待核对加载与失败时的焦点、滚动位置、跨窗口启停、窄屏、字体、表格色值、复核弹窗标题和三端输入行为。未盘点代理编辑器和跳板验证的全部子弹窗。

## 第 30 批 · 两个隧道入口

### 2.25 首页 → 代理与隧道 → 独立 SSH 隧道

[管理器](../../../apps/tauri/src/renderer/features/proxies/proxy-manager-page.tsx)只给独立隧道显示启停。启动中可以停止，停止中和同一条请求等待期间禁用操作，编辑和删除同时受活动状态限制。[加载与事件](../../../apps/tauri/src/renderer/hooks/use-tunnel-library.ts)通过版本排除过期状态。[共享运行时](../../../crates/fileterm-runtime/src/services/tunnels/standalone.rs)会发出变更事件并返回快照。

[GPUI 操作](../../../apps/gpui/src/library/actions.rs)按请求身份释放等待状态，版本一致才应用即时快照，成功后仍重新读取列表。失败在列表下方显示，下一次操作清除。[表格](../../../apps/gpui/src/library/table.rs)和[窄布局](../../../apps/gpui/src/library/rows.rs)显示等待指示及可换行的行内错误。区分后台失败与本次操作被拒绝。恢复代理认证锁图标、徽标语义色、停止按钮悬停和状态字号。

[回归](../../../apps/gpui/src/library/route_menu.rs)用受控回包验证启动中停止、失败重试、旧请求迟到及刷新版本变化。[预览](../region-previews/index.html?client=compare&q=home-proxy-)包含停止请求、停止中、停止失败、启动错误。跨窗口实机事件顺序、键盘焦点和多语言换行仍未验证。

### 2.28 SSH 会话 → 底部隧道 → 临时规则 → 删除

[Tauri 行操作](../../../apps/tauri/src/renderer/features/workspace/ssh-tunnel-panel.tsx)仅为运行时规则提供删除。取消后保留列表错误，重新打开清空弹窗错误。[GPUI 状态](../../../apps/gpui/src/session/files/tunnels/mod.rs)保留原有遮罩和会话校验。[确认框](../../../apps/gpui/src/session/files/tunnels/dialog.rs)初始聚焦取消，提交中显示加载指示并阻止 Escape，失败保留对话框和列表提示。新建规则的校验错误补充警报语义。

[回归](../../../apps/gpui/src/session/files/tunnels/tests.rs)覆盖取消、重开、重试、失去能力、断开及锁定。[删除预览](../region-previews/index.html?client=compare&q=session-tunnel-delete-)使用同名本地转发。确认与等待状态两端逻辑高度分别为 178 和 176，失败为 246 和 240.8。宽度均为 540。高度与字重仍有差异。GPUI 对完整快照的变更仍按会话串行，Tauri 按行禁用。真实转发启动、监听释放和跨端恢复尚未实测。

## 第 61 批测试依据 · 2.23

[GPUI 回归](../../../apps/gpui/src/library/assignments.rs) 中的 `assign_reject_stale_and_detach_in_local_library` 于第 60 批全套测试通过。临时库验证关联成功、旧基线重复提交被拒、刷新后解除关联。保存成功后工作区刷新失败的通知仍缺独立断言。

## 代理与隧道表单的加载和生命周期

Tauri/Web 的[代理](../../../apps/tauri/src/renderer/features/proxies/proxy-form-host.tsx)与[隧道](../../../apps/tauri/src/renderer/features/tunnels/tunnel-form-host.tsx)编辑入口等待列表加载，失败可重试；初始目标缺失时显示错误，不再转成新建。取得目标后固定原始数据，后续列表刷新或目标删除不会清除草稿；共享服务仍按原 ID 拒绝更新已删除的配置。GPUI 打开编辑器时已持有源配置，并复用相同的共享服务。代理测试和保存会阻止重复提交，端口必须是整数。

两个表单成功后只关闭一次，Web 保存和代理测试期间阻止 Escape 关闭所属弹层。[浏览器回归](../../../apps/tauri/tests/browser/route-form-lifecycle.mjs)使用合成配置覆盖加载失败重试、目标缺失和删除、保存失败重试、重复提交、测试及关闭；未连接代理或启动隧道。新加载/缺失状态和实际桌面窗口尚缺双端截图及实机验证。两端表单现已携带打开时版本，共享服务对列表、保存和删除使用跨进程文件锁并拒绝过期编辑；浏览器合成夹具和基于实际保存源码的双进程隔离夹具通过。完整 Rust 与实际跨窗口验证因磁盘不足待执行。连接配置内嵌编辑入口现固定打开时的目标，Chromium 夹具覆盖目标删除、恢复、取消、重开及保存。HTTP 隧道显式清除令牌与凭据读取失败处理也已修正；共享服务完整测试、内部读取的一致性和异常写入恢复待验证，见[后续计划](../../plans/active/route-form-lifecycle.md)。
