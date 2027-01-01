# 7.15 云备份切换

对照 Tauri settings/settings-modal/panels/sync-settings-panel.tsx、同步控制器与 GPUI settings/sync.rs、sync/{model,view,tests}.rs。WebDAV 测试中切换 S3 → 保留两侧草稿和各自的反馈，合并与覆盖方式共享。等待时禁止编辑，仅来源页显示对应操作忙碌。按票据丢弃旧结果，覆盖本地按 replaced 显示数量。

[四种 S3 场景](../region-previews/index.html?client=compare&q=settings-sync-s3-)覆盖自定义证书风险、R2、缤纷云只读端点与跨页等待。pending_operations_follow_provider_across_switches 验证切换、并发保护与结果归属。保留 GPUI 未保存保护和覆盖确认。反馈位置、窄栏标签截断仍有差异，真实云端未验证。

## 7.16 确认期间配置变动

对照 settings/settings-modal/controller/sync.ts 和 common/operation-timing.ts。两端最短忙碌时间均为 360 ms。原版在解除忙碌前提交反馈，GPUI 在等待后提交。GPUI settings/sync.rs 在用户确认时读回持久化公开配置，变化或读取失败则不发起覆盖，保留草稿。测试用本地 WebDAV 配置替换远端路径，确认后检查无任务及提示。另测跨页返回 412。未验证密钥单独变化及读回后到后端执行前的竞态。

## 7.17 冲突后重试与焦点

Tauri settings-modal/panels/sync-settings-panel.tsx 调用 uploadWebDavSync，controller/sync.ts 提交错误后才释放互斥。GPUI settings/sync.rs 同步了先反馈后解锁的顺序。切换来源时票据仍绑定原服务。冲突消息使用 WebDAV 后端固定文案，避免暴露请求细节。共用 editor/feedback.rs 的可关闭通知，过期计时器按票据隔离。sync/view.rs 为上传与下载分别保留焦点。模拟 412 后验证重复提交被拦截、重试打开确认、Escape 回到上传且保留反馈。[上传冲突](../region-previews/index.html?client=compare&q=settings-sync-conflict)为两端合成回包，原版直接上传，GPUI 额外保留覆盖确认。成功反馈位置与真实云服务仍待验。
