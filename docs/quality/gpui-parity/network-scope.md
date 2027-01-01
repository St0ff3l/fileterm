# 网络连接详情的权限与会话切换

第 99 批从 [Tauri 网络连接详情](../../../apps/tauri/src/renderer/features/system/network-connections-workspace.tsx)追踪到 [工作区会话参数](../../../apps/tauri/src/renderer/features/workspace/workspace-stage.tsx)，再对照 [GPUI 采样范围](../../../apps/gpui/src/session/sidebar/inspector/sockets.rs)。权限、用户或连接改变时，原 Tauri 页面仍显示上一份采样，旧请求结束还可能清除新请求的忙碌标记。GPUI 已按会话、监控代次、配置及权限清除旧数据。

Tauri 和 Web 现在按标签、权限、用户、SSH 会话修订、监控代次及配置归属采样；断线立即隐藏旧数据，切回后等待新采样。范围变化也重置选中行。每次采样拥有自己的请求标记，旧响应不能解除新请求的保护。同一范围内采样失败仍保留已有结果并显示错误。

[Chromium 交互回归](../../../apps/tauri/tests/browser/network-scope-lifecycle.mjs)用受控响应验证提权切回普通用户、旧请求迟到、后台轮询期间防重复刷新、SSH 修订变化和断线重连。旧实现可复现权限切换后仍显示旧进程。GPUI 既有回归验证旧权限、旧修订和断线结果失效。[双端加载预览](../region-previews/index.html?client=compare&q=sockets-loading)复用同一等待状态；本次重录 Tauri 四种外观核对，未修改控件外观。

测试使用合成网络数据，没有访问真实 SSH 主机；真实提权、Windows 和 Linux 原生窗口时序仍待验证。

本机工作区 renderer 545 项、共享 Rust 1230 项和桌面 Rust 43 项通过，另有 GPUI 定向 1 项、网络模型 8 项及 Chromium 交互测试通过。类型、lint、项目规定的 Prettier 检查和 Tauri Clippy 通过。图库 HTML 全文件 Prettier 与现有基线均存在排版差异，本批未批量改写；新增行无额外格式差异。
