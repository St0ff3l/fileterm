# 拓扑画板

## 6.28 节点和连线删除

[原版](../../../apps/tauri/src/renderer/features/server-management/server-topology-page.tsx)从详情或右键进入 pendingRemoval，按节点名或连线两端和方向显示目标。confirmRemoval 保存成功才收起。节点详情内解除关联后保留目标，独立连线编辑器删除成功后清空选择。

[GPUI 删除确认](../../../apps/gpui/src/topology/details.rs)复用节点别名、连接名、代理名回退与[连线方向](../../../apps/gpui/src/topology/links.rs)。修复通用文案无法辨别目标、保存失败直接关闭和节点详情丢失连线目标的问题。保留锁屏、页面、选中目标和存储版本检查。

[回归](../../../apps/gpui/src/topology/tests.rs)模拟外部写入冲突，确认连线未删、弹窗保留，恢复后原地重试并检查目标仍在。节点移除按 Escape 后仍在画板。路由只读保护沿用已有测试。[并排预览](../region-previews/index.html?client=compare&q=server-topology)包含节点移除、连线删除和保存失败。6.29 待核右键打开后切换路线、并发更新与焦点返回。画板网格、详情栏滚动位置、工具栏、节点字重和确认按钮焦点样式留在 9.03。

[保存失败对照](../region-previews/index.html?client=compare&q=server-topology-link-failed)分别注入 localStorage 写入异常与存储版本冲突。两端弹窗均显示无法保存画板更改。背景中 Tauri 在详情下方显示错误，GPUI 仍有全局黄色提示，6.29 需统一错误位置与成功重试后的清理。
