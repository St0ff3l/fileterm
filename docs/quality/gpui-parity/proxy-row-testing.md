# 已保存代理行内测试与刷新

第 104 批从 [Tauri 代理管理器](../../../apps/tauri/src/renderer/features/proxies/proxy-manager-page.tsx)的行按钮和右键菜单，追到[测试状态](../../../apps/tauri/src/renderer/features/proxies/use-proxy-test-states.ts)、[代理库](../../../apps/tauri/src/renderer/hooks/use-proxy-library.ts)、[共享代理服务](../../../crates/fileterm-runtime/src/services/proxies.rs)，并对照 [GPUI 行操作](../../../apps/gpui/src/library/route_menu.rs)。

Tauri 原先把已保存代理当作无密码的临时配置测试，认证代理可能因此失败。两端现在传入保存的 ID 及当前类型、地址、端口和用户名；共享服务读取已保存凭据并校验这些字段，避免配置变化后误向其他代理发送凭据。GPUI 原本只传 ID，无法校验当前行是否过期。两端均在配置的类型、地址、端口、用户名、密码存在状态、创建或更新时间发生变化时清除旧测试状态；仅引用数量变化不清除。旧请求返回不得释放或覆盖新请求。

Tauri 代理库现在只接受最新的列表刷新；成功保存或删除会使更早的读取失效，避免旧列表覆盖新结果。已发出的网络测试仍会完成，过期结果不显示。[代理右键菜单预览](../region-previews/index.html?client=compare&q=home-proxy-menu)继续展示行内测试入口，行为修改没有新增可见状态。

[Chromium 回归](../../../apps/tauri/tests/browser/proxy-manager-test-lifecycle.mjs)挂载实际管理器，覆盖已保存 ID、代理配置变化、交错回执、删除重建、列表乱序，以及保存和删除期间旧读取返回。[GPUI 回归](../../../apps/gpui/src/library/route_menu.rs)覆盖配置字段变化和旧回执。[共享服务测试](../../../crates/fileterm-runtime/src/services/proxies/tests/mod.rs)使用本地模拟 SOCKS5 服务验证两端请求格式、已保存认证及配置不匹配时拒绝。

测试未连接真实代理；Windows/Linux 原生交互、多窗口真实更新、密码内容改变但元数据完全相同的极端情况仍需验证。Docker Web 共用管理器和代理命令，浏览器交互回归使用模拟 bridge，并非已部署容器实测。

本机验证：GPUI 全量 844 项通过、44 项忽略，格式、Clippy 与构建通过；Tauri Renderer 547 项、共享 Rust 1232 项通过，另有 2 项共享 Rust 测试忽略，Tauri Rust、Web 功能测试、类型、lint、格式与 Clippy 通过。Renderer 首次运行因旧测试夹具缺少新 hook 失败，更新夹具后全量复跑通过。CSS 合约及 GPUI 新增违规检查通过；工作区既有控件清单不一致，清单一致性检查未通过。
