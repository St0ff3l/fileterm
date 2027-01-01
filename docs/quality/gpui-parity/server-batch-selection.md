# 服务器批量选择与筛选

Tauri 的服务器总览以当前可见主机生成批量目标。勾选后暂时通过标签、搜索或状态筛选隐藏，恢复筛选时勾选仍在；如果用户在筛选结果中更改勾选，隐藏项会被丢弃。列表列排序只改变显示顺序，不改变确认弹窗及批量请求的原始目标顺序。

GPUI 原先每次渲染都以可见行裁剪勾选，筛选往返后丢失选择；列表排序也改变批量目标顺序。现在分开保存勾选与可见目标，用户更改可见选择时再丢弃隐藏项，16 台限制按可见目标计算。列表排序前保留原有主机顺序。列表勾选列也由右侧移至与 Tauri 相同的名称前。两端在会话不可用或连接配置不再支持批量 SSH 时均清除勾选，重连后需重新选择；弹窗提交前再次核对目标会话版本和模板。Tauri 的共享 renderer 同样适用于 Docker Web。

[Tauri 浏览器回归](../../../apps/tauri/tests/browser/server-batch-filter-selection.mjs)与 GPUI 的 `filtering_preserves_batch_selection_until_a_visible_change` 覆盖筛选往返、筛选后改选、列排序、断线和配置变化清理；GPUI 测试另覆盖勾选列位置、最多 16 台、隐藏项不占用可见限额及提交前版本校验。未连接服务器或执行命令。[双端预览](../region-previews/index.html?client=compare&q=server-batch-filter-selected)使用同一组合成主机，显示筛选恢复后的勾选与名称倒序；重连后的状态由浏览器回归验证，尚无独立截图。不同系统焦点、真实连接与缩放仍待实机验收。
