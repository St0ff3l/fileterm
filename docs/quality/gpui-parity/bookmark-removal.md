# 路径收藏移除确认

Tauri 的 `PathBookmarksButton` 在确认中调用共享收藏更新服务；请求完成前禁止关闭，失败留在确认框显示错误，成功关闭确认并保留列表。GPUI 的 `session/files/bookmarks.rs` 先前点击确认即关闭，异步失败后只能回到列表。现保持确认框直到写入成功，按窗口和弹窗 ID 关闭目标，并在失败后保留原项与重试入口；旧请求回调不会结束新请求。

验证使用合成收藏和受控结果：Tauri 浏览器 `apps/tauri/tests/browser/bookmark-removal-lifecycle.mjs` 覆盖忙态、Escape、失败、重试与成功；GPUI `bookmark_removal_waits_and_retries_without_closing_parent` 覆盖对应窗口栈和过期回调。没有修改真实收藏数据。

[既有收藏列表双端预览](../region-previews/index.html?client=compare&q=bookmarks)补充了操作步骤；移除确认的忙态和失败状态尚无双端截图。真实文件系统、不同平台窗口行为仍待实机。设为默认目录使用独立操作，其忙态和完成后的关闭行为尚未核对，不在本次结论内。
