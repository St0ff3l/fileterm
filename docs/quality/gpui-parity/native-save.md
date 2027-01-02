# 原生保存与桌面截图

第 41 批以 `origin/main` 的 `321d4f8f` 为基准。GPUI 直接使用 [rfd 保存选择器](../../../apps/gpui/src/services/save.rs)，不依赖 Tauri 进程。系统面板单独验收，未把模拟路径当作原生点击证据。

## 1.12 和 3.16 导出

- [连接导出](../../../crates/fileterm-runtime/src/commands/import_commands.rs) → [GPUI 明文确认与选择路径](../../../apps/gpui/src/manager/exchange.rs)。确认后使用 JSON 筛选和 fileterm-connections.fileterm.json。取消不写入，返回时检查锁定。模拟测试验证同名文件保留。
- [会话日志准备](../../../crates/fileterm-runtime/src/services/session_logs.rs) → [GPUI 日志命令](../../../apps/gpui/src/session/terminal/actions.rs)。使用有效日志目录、保存会话日志标题和 log、txt 筛选。取消、断线、锁定和写入结果沿用原有测试。
- 两类导出和截图先写同目录临时文件。原生选择后已有可写普通文件允许替换，复查长度和修改时间。模拟选择或原本不存在的路径拒绝覆盖。测试覆盖新建、确认替换、晚到的文件变化、符号链接。检查与替换之间仍有竞争窗口，同大小同时间的替换也无法识别。三端仍需实测重名确认、取消、文件权限和系统面板焦点。

## 6.13 截图

[工具栏](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-toolbar.tsx) → [工作区](../../../apps/tauri/src/renderer/features/workspace/remote-desktop-workspace.tsx) → [系统保存](../../../apps/tauri/src-tauri/src/commands/tauri_ipc/desktop_media.rs)。[GPUI 截图](../../../apps/gpui/src/session/desktop/screenshot.rs)补齐图标、PNG 文案、分隔线、选中和处理期间禁用。编码后再选路径，切换会话、断开或锁定时拒绝过期结果。已开始的磁盘写入不能撤回。

[双端预览](../region-previews/index.html?client=compare&q=desktop-rdp-screenshot)使用合成桌面。Metal 测试点击保存，正常时关闭，处理中仍打开。另测文件名替换。未接真实 RDP/VNC 帧，待验系统剪贴板与落盘。两端夹具缩放读数不同，菜单焦点环、阴影、禁用透明度和字重留到最终视觉验收。

## 6.14 剪贴板文件

[GPUI 文件菜单](../../../apps/gpui/src/session/desktop/toolbar/clipboard_menu.rs)使用原文件名、不限制扩展名。取消不下载，返回后检查会话。文件索引和版本交给[共享下载实现](../../../crates/fileterm-runtime/src/sessions/desktop/clipboard.rs)，沿用其临时文件提交逻辑。此路径不经过上述导出写入器，仍需实测远端剪贴板变化、下载中断及覆盖。

## 6.15 跨操作队列

Tauri 工作区 queueAction 同键去重、异键串行，失败后释放。GPUI [工具栏](../../../apps/gpui/src/session/desktop/toolbar.rs)和[显示设置](../../../apps/gpui/src/session/desktop/toolbar/display.rs)有独立忙状态。截图防重已覆盖，仍需逐项核对共享目录、剪贴板、显示重连与截图之间的排队、错误恢复和会话失效。

第 42 批已接入[按会话等待与逐项禁用](desktop-session.md#615-操作等待与重连)。真实 RDP 代次变化与系统选择器仍待实机验证。

## 第 61 批测试依据 · 6.14

[共享剪贴板回归](../../../crates/fileterm-runtime/src/sessions/desktop/clipboard.rs) 的 `downloads_remote_clipboard_file_via_size_and_range` 先断言版本 0 被拒，再用版本 1 下载。`failed_or_cancelled_download_preserves_existing_destination` 覆盖远端错误、字节过少或过多、取消后保留原文件。两项均在上批 Rust 测试通过。系统另存对话框取消与下载通道取消分开，前者待实机。
