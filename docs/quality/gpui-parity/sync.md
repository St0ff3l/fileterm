# 7.15 云备份切换

对照 Tauri settings/settings-modal/panels/sync-settings-panel.tsx、同步控制器与 GPUI settings/sync.rs、sync/{model,view,tests}.rs。WebDAV 测试中切换 S3 → 保留两侧草稿和各自的反馈，合并与覆盖方式共享。等待时禁止编辑，仅来源页显示对应操作忙碌。按票据丢弃旧结果，覆盖本地按 replaced 显示数量。

[四种 S3 场景](../region-previews/index.html?client=compare&q=settings-sync-s3-)覆盖自定义证书风险、R2、缤纷云只读端点与跨页等待。pending_operations_follow_provider_across_switches 验证切换、并发保护与结果归属。保留 GPUI 未保存保护和覆盖确认。反馈位置、窄栏标签截断仍有差异，真实云端未验证。
