# 路径收藏移除与默认目录

Tauri 的 `PathBookmarksButton` 在确认中调用共享收藏更新服务；请求完成前禁止关闭，失败留在确认框显示错误，成功关闭确认并保留列表。GPUI 的 `session/files/bookmarks.rs` 先前点击确认即关闭，异步失败后只能回到列表。现保持确认框直到写入成功，按窗口和弹窗 ID 关闭目标，并在失败后保留原项与重试入口；旧请求回调不会结束新请求。

验证使用合成收藏和受控结果：Tauri 浏览器 `apps/tauri/tests/browser/bookmark-removal-lifecycle.mjs` 覆盖忙态、Escape、失败、重试与成功；GPUI `bookmark_removal_waits_and_retries_without_closing_parent` 覆盖对应窗口栈和过期回调。没有修改真实收藏数据。

[收藏列表与移除确认双端预览](../region-previews/index.html?client=compare&q=bookmarks)包含提交中和失败状态，使用四种外观、相同合成路径与错误。确认标题及按钮文案已按 Tauri 对齐；画面尺寸和抗锯齿留待最终视觉验收。真实文件系统、不同平台窗口行为仍待实机。设为默认目录的两个入口均通过同一配置服务保存；Tauri 在请求期间锁定列表，成功后关闭、失败后显示错误。GPUI 已对齐该弹窗生命周期，只关闭本次操作所属的弹窗，列表刷新不会阻止成功关闭。隔离配置库测试覆盖失败后重试及保存后的实际配置，浏览器夹具覆盖请求参数和关闭时机。
