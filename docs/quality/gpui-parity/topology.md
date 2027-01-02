# 拓扑画板

## 6.28 节点和连线删除

[原版](../../../apps/tauri/src/renderer/features/server-management/server-topology-page.tsx)从详情或右键进入 pendingRemoval，按节点名或连线两端和方向显示目标。confirmRemoval 保存成功才收起。节点详情内解除关联后保留目标，独立连线编辑器删除成功后清空选择。

[GPUI 删除确认](../../../apps/gpui/src/topology/details.rs)复用节点别名、连接名、代理名回退与[连线方向](../../../apps/gpui/src/topology/links.rs)。修复通用文案无法辨别目标、保存失败直接关闭和节点详情丢失连线目标的问题。保留锁屏、页面、选中目标和存储版本检查。

[回归](../../../apps/gpui/src/topology/tests.rs)模拟外部写入冲突，确认连线未删、弹窗保留，恢复后原地重试并检查目标仍在。节点移除按 Escape 后仍在画板。路由只读保护沿用已有测试。[并排预览](../region-previews/index.html?client=compare&q=server-topology)包含节点移除、连线删除和保存失败。6.29 待核右键打开后切换路线、并发更新与焦点返回。画板网格、详情栏滚动位置、工具栏、节点字重和确认按钮焦点样式留在 9.03。

[保存失败对照](../region-previews/index.html?client=compare&q=server-topology-link-failed)分别注入 localStorage 写入异常与存储版本冲突。两端弹窗均显示无法保存画板更改。背景中 Tauri 在详情下方显示错误，GPUI 仍有全局黄色提示，6.29 需统一错误位置与成功重试后的清理。

## 6.29 右键移除与代理刷新

对照 Tauri 的 server-topology-page.tsx、use-proxy-library.ts 与 GPUI topology/{canvas_view,details,routes,tests}.rs。右键节点 → End → Enter → 确认前该节点成为跳板 → 拒绝移除并恢复节点焦点。切换路线时清空选择，代理刷新失败保留上次用于展示的路线，忽略过期返回。保存冲突在弹窗与详情中提示，重试成功清除。22 项拓扑测试通过，含 Metal [错误与删除预览](../region-previews/index.html?client=compare&q=server-topology-)。仍待真实代理环境及不同平台键盘复核。

## 6.30 服务探测

对照 server-topology-page.tsx 的目标列表、定时器和活动标记，及节点卡和设置中 45 秒时效。topology/samples.rs 将计时从请求完成后移到独立周期。main.rs 的 replace_preferences 接受跨窗设置或菜单重载时重排周期，不改变正在探测的目标代次。忙时跳过，锁定、切页、目标变更时不接收旧结果。测试覆盖 300 秒改 20 秒、19 秒未触发、20 秒触发、端口变更、超时和过期。GPUI 端口变化立即丢弃旧读数，Tauri 依 ID 暂留。真实延迟网络待验。

后续补查发现 Tauri 按 ID 暂留旧结果会让变更后的地址或端口显示另一目标的状态。现提取 `use-topology-service-probes.ts`，按 ID、主机和端口共同判断结果归属；目标变化立即显示未知，旧请求不能回填，重命名不丢弃有效结果。纯函数测试和实际 hook 的 Chromium 交错测试通过；真实网络尚未验证。
