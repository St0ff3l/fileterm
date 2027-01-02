# SSH 密钥列表异步刷新

第 90 批沿 [Tauri 密钥管理器](../../../apps/tauri/src/renderer/features/ssh-keys/ssh-key-manager-page.tsx)和[连接表单私钥选择](../../../apps/tauri/src/renderer/features/connections/ssh-private-key-field.tsx)追到共用的 [密钥库 Hook](../../../apps/tauri/src/renderer/hooks/use-ssh-key-library.ts)。初次列表请求与密钥变化事件交错时，旧请求曾覆盖新列表。Hook 现在在事件、后续刷新和卸载时使旧请求失效，旧失败也不会覆盖当前反馈。

[浏览器回归](../../../apps/tauri/tests/browser/ssh-key-library-race.mjs)在 Chromium 和 WebKit 中使用实际 React，先发送新列表再返回旧请求，复现修复前列表倒退。另覆盖并发刷新、旧请求失败、卸载，并在真实私钥下拉框中选择新密钥。IPC 使用合成数据。[GPUI 密钥事件](../../../apps/gpui/src/editor/key_import.rs)直接更新表单与管理器，[登录挑战列表](../../../apps/gpui/src/interaction/keys.rs)检查原请求并在事件后重建选择器。GPUI 现有密钥导入测试通过。

[密钥列表预览](../region-previews/index.html?client=compare&q=home-keys-list)补充交互验证步骤，界面外观未改。真实多窗口密钥库事件和系统文件选择器尚未实机验证。
