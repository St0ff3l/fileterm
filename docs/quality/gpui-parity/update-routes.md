# 应用更新线路 · 移除确认

第 88 批从 [Tauri 更新设置](../../../apps/tauri/src/renderer/features/settings/settings-modal/panels/update-route-settings.tsx)进入删除线路确认，对照 [GPUI 线路表](../../../apps/gpui/src/settings/updates/routes.rs)和[共用确认框](../../../apps/gpui/src/settings/services.rs)。Tauri 始终显示准备移除的完整地址，仅当其为当前选用线路时说明切回自动择优及后续访问其余线路。GPUI 原先不显示地址，并对所有线路提示切换。现在按当前选项区分说明，确认时仍检查设置未被其他操作改写。

[GPUI 测试](../../../apps/gpui/src/settings/updates/tests.rs)检查中英文选中与未选中说明，真实打开确认框并取消，确认线路没有删除。Metal 和 Chromium 使用合成线路生成[四种外观的双端对照](../region-previews/index.html?client=compare&q=settings-update-route-remove)。实际更新服务器、网络测速和 Windows 安装器未在此批运行。弹窗标题和确认按钮的文字差异列入最终视觉验收。
