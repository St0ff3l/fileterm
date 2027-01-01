# 8.02 锁屏与焦点

从 [会话安全](../../../apps/tauri/src/renderer/hooks/use-session-security.ts) 进入 [锁屏组件](../../../apps/tauri/src/renderer/features/security/session-lock-screen.tsx)，主窗口接收密码，子窗口引导返回。对照 GPUI 的 [锁屏](../../../apps/gpui/src/lock_screen.rs) 与 [安全设置](../../../apps/gpui/src/settings/security.rs)。

修改超时后原先沿用旧空闲时间，缩短超时可能立刻锁屏。现在仅超时值或是否有密码发生变化时重置计时，同值刷新不延后锁屏。已锁定时保留认证要求。

检查空密码、错误后清空并聚焦、重复提交、重试成功返回首页及子窗口返回主窗口。[并排预览](../region-previews/index.html?client=compare&q=security-lock-) 展示初始焦点与错误态，未验证抖动节奏、系统唤醒、启动读取失败及三端原生焦点切换。

## 原生菜单

8.03 从 [Tauri 托盘与菜单](../../../apps/tauri/src-tauri/src/lib/menu.rs) 追到 [运行时分发](../../../apps/tauri/src-tauri/src/lib/runtime.rs)、[焦点窗口](../../../apps/tauri/src-tauri/src/lib/platform.rs) 和 [工作区](../../../apps/tauri/src/renderer/features/layout/app-main-workspace.tsx)。显示、管理器、退出确认和直接退出对照 [GPUI 托盘](../../../apps/gpui/src/tray.rs)，锁屏时不打开管理器。

[macOS 原生菜单](../../../apps/gpui/src/chrome/menubar/native.rs) 之前对主窗口直接请求关闭整窗。现在和[快捷键](../../../apps/gpui/src/tabs.rs)共用关闭路径。主机工具打开时先收起，忙时不关闭标签，有分屏先关当前分屏。子窗口继续走编辑器或表单关闭保护。Windows/Linux 的 [自绘菜单](../../../apps/tauri/src/renderer/features/layout/window-menubar.tsx) 显式请求关闭窗口，保留 Alt+F4 提示。测试覆盖主窗口新建再关闭标签、主机工具优先、子窗口关闭和锁屏禁用。未验证桌面环境抢占快捷键、Wayland 激活与托盘原生截图。

## 子窗口快捷键

第 39 批，基准 321d4f8f。[菜单](../../../apps/tauri/src-tauri/src/lib/menu.rs) → [事件](../../../apps/tauri/src-tauri/src/lib/runtime.rs) → [按焦点关窗或还原主窗口](../../../apps/tauri/src-tauri/src/lib/platform.rs)。[GPUI 工作区](../../../apps/gpui/src/main.rs)的标签快捷键不处理子窗口，原先[原生菜单](../../../apps/gpui/src/chrome/menubar/native.rs)也没有为子窗口绑定 ⌘W、⌘Q。补上子窗口按键上下文，关闭走当前窗口，退出经[主窗口](../../../apps/gpui/src/close.rs)置前后确认。调试版 F12 指向当前窗口，检查器内容未验证。

macOS 隔离数据实测，修复前连接编辑器和管理器无法用 ⌘W 关闭，从管理器点退出时主窗口确认框被遮挡。修复后新建连接和连接管理器分别按 ⌘W 只关闭子窗口，命令管理器按 ⌘Q 主窗口置前，Escape 撤销退出且管理器保留。主窗口连续新建两次后按 ⌘W、再点关闭窗口，标签依次为 3、2、1。[退出确认预览](../region-previews/index.html?client=compare&q=close-confirm)只覆盖弹窗，系统菜单和窗口堆叠没有截图。含未保存内容、锁定和最小化组合待实机。

## 8.05 托盘强制退出与连续编辑器确认

[Tauri 托盘](../../../apps/tauri/src-tauri/src/lib/runtime.rs) → [quit_application](../../../apps/tauri/src-tauri/src/commands/mod.rs) → [按窗口标签逐个请求](../../../apps/tauri/src-tauri/src/lib/state.rs) → [保存完成后重查脏状态或取消退出](../../../apps/tauri/src/renderer/hooks/use-app-workspace.ts)。即使强制退出也会先征得编辑器同意。

[GPUI 托盘](../../../apps/gpui/src/tray.rs)原先只激活首个阻塞窗口。现在由[子窗口管理](../../../apps/gpui/src/form_window.rs)按表单顺序复用[放弃确认](../region-previews/index.html?client=compare&q=file-editor-discard)。确认后重新查找阻塞窗口，取消不再继续。[保存中](../../../apps/gpui/src/file_editor.rs)记录退出意图，结束后重新检查来源、锁屏及草稿。普通退出仍保留既有提示。非编辑器忙时保持阻塞。

[双窗口测试](../../../apps/gpui/src/close.rs)先放弃第一份修改，再取消第二份，主窗口和第二份草稿保留。复用现有弹窗截图，未录制系统托盘。8.06 待查排序差异、已有确认框时重复请求、保存期间锁屏再解锁、最后一个窗口确认后的原生退出和传输清理。

## 8.06 退出重入、锁屏与传输检查点

[Tauri 关闭注册表](../../../apps/tauri/src-tauri/src/lib/state.rs)允许退出请求等待已有关闭确认。[GPUI 子窗](../../../apps/gpui/src/form_window.rs)先前发现任意弹窗就返回，已打开的普通放弃确认无法继续托盘退出。现在通过弱引用仅加入当前放弃弹窗。重复退出复用同一决定，取消后不会影响下一次关闭。[锁屏](../../../apps/gpui/src/main.rs)同时清除保存中的关闭意图，避免解锁后过期操作重新弹出确认。

[Tauri quit_application](../../../apps/tauri/src-tauri/src/commands/mod.rs) → [transfer shutdown](../../../crates/fileterm-runtime/src/services/transfers/cleanup.rs) → [检查点持久化](../../../crates/fileterm-runtime/src/services/transfers/runtime.rs) → [停止会话](../../../crates/fileterm-runtime/src/commands/session_runtime.rs) → 删除 main.tab-ui。原 GPUI 在关窗后才尝试持久化，发生错误时已无法重试。现在[普通退出和托盘退出](../../../apps/gpui/src/close.rs)共用异步检查点，重复请求不重复提交。失败保留窗口，成功后再次核对锁屏、模态框和未保存修改。关窗后清理会话及首页状态，Windows 更新安装保留旧的关窗清理路径。隐藏窗口不走退出。

自动化验证已有确认上叠加两次退出、下一份取消、锁屏再解锁后保存结束、注入错误和空传输队列实际完成退出。涉及的放弃提示沿用[现有对比](../region-previews/index.html?client=compare&q=file-editor-discard)。8.07 保留实际传输中断与重启恢复、写入期间新建传输、真实磁盘故障、Windows 安装交叉以及真实进程退出后首页状态复核。

## 第 54 批 · 8.07 退出写入、锁屏重入与恢复

退出 → [传输持久化](../../../crates/fileterm-runtime/src/services/transfers/cleanup.rs) → [关闭应用](../../../apps/gpui/src/close.rs)。Tauri 仍在 shutdown 返回时释放锁。GPUI 持有传输生命周期锁至退出，避免写入完成后又启动任务。锁屏再解锁撤销旧退出任务，写入失败允许重试。

[数据库回归](../../../crates/fileterm-runtime/src/services/transfers/tests/transfer_database.rs)用 SQLite 触发器拒绝写入后重试，重新初始化运行时读取暂停记录。模拟远端配合真实临时文件验证中断、断点续传与完整内容。无新增可见状态。8.08 待核真实 SFTP 进程退出后首页、实际磁盘故障和 Windows 安装交叉。

## 第 55 批 · 8.08 更新与退出交叉

[首页](../../../apps/tauri/src/renderer/components/common/sidebar-update-hint/sidebar-update-hint.tsx)和[设置](../../../apps/tauri/src/renderer/features/settings/settings-modal/panels/updates-settings-panel.tsx)调用 installUpdate → [Windows 便携版](../../../crates/fileterm-runtime/src/services/updates.rs)先保存传输、停止会话，再确认安装。[GPUI](../../../apps/gpui/src/updates.rs)之前在退出检查前就确认安装。现将准备任务绑定锁屏生命周期，经[退出流程](../../../apps/gpui/src/close.rs)保存传输并复核弹窗、锁和草稿后才确认。GPUI 在主窗口关闭时停会话，辅助进程等待应用退出。回归用回调验证正常确认一次、保存失败或锁屏后不确认。Windows 二进制未执行。

[真实 OpenSSH 夹具](../../../crates/fileterm-runtime/src/sessions/ssh/tests/archive_transfer.rs)等待 SFTP 就绪，读取任务实际临时路径，32 MiB 下载尚未完成时发起退出。关闭会话，新建运行时从同目录加载暂停任务，重连原配置并恢复，检查完整文件逐字节相等和临时文件消失。首次单测及两轮 OpenSSH 套件均通过。此测试不计量网络实际重传字节数。8.09 待核独立进程重启后首页、物理磁盘写满与真实安装。

## 第 56 批 · 7.08 和 7.09

[安全设置](../../../apps/tauri/src/renderer/features/security/security-settings-panel.tsx) → [GPUI](../../../apps/gpui/src/settings/security.rs) → [回归](../../../apps/gpui/src/settings/security/tests.rs)。以 main 321d4f8f 为准。移除主密码输入当前密码，空值禁用，提交时阻止取消和重复操作。失败留在原弹窗，修改后清错重试。重置本机备份密码单独提示已有备份仍需原密码，不直接发起同步。成功按请求和窗口关闭对应确认框。隔离测试与[六种预览](../region-previews/index.html?client=compare&q=settings-security-)使用模拟响应。真实密码、锁定时迟到响应及后续云端恢复待实机。

## 第 57 批 · 7.13

[WebDAV](../../../crates/fileterm-runtime/src/services/webdav/sync.rs)和[S3](../../../crates/fileterm-runtime/src/services/s3_backup/sync.rs)下载后先判断备份是否需要密码。加密包走[本地密码读取](../../../crates/fileterm-runtime/src/services/backup_prompt.rs)，明文旧包不触发密码请求。当前流程不触发旧版一次性密码弹窗。

[同步控制器](../../../apps/tauri/src/renderer/features/settings/settings-modal/controller/sync.ts) → [安全页](../../../apps/tauri/src/renderer/features/settings/settings-modal/controller/security.ts) → [密码框](../../../apps/tauri/src/renderer/features/security/security-settings-panel.tsx)。[GPUI](../../../apps/gpui/src/settings/sync.rs)缺少密码只跳安全页并聚焦，不叠加旧弹窗。原密码错误或备份包损坏留在同步页，显示对应原因。重试前不会自动覆盖本地数据。[隔离测试](../../../apps/gpui/src/settings/sync/tests.rs)分别注入两种服务的失败、重试、旧回复和缺密码结果，断言输入框可见且聚焦。[并排图](../region-previews/index.html?client=compare&q=settings-sync-password)使用合成设置。提示位置、平滑滚动、真实云端恢复仍待验。

## 8.09 进程退出后重新打开首页

Tauri commands/mod.rs 在编辑器同意、传输落盘与会话关闭后移除 main.tab-ui，home-workspace.tsx 默认 overview。GPUI close.rs 完成检查点，main.rs 的主窗口关闭回调执行同一清理顺序。visual.rs 的独立子进程写入合成连接并打开第二个首页，确认存储存在后走退出检查点及关闭处理。父进程重新打开同一临时目录，确认旧标签状态清除、连接保留、唯一首页与操作按钮可见。未启动打包应用或系统安装器。

## 8.10 写入容量与安装分支

Tauri commands/mod.rs → transfers::shutdown，GPUI close.rs → shutdown_checkpoint。两条路径均在持久化失败时停止退出。journal.rs 的 full_database_rolls_back_the_checkpoint_and_allows_retry 限制独立内存库的页数，触发 SQLite 实际写满错误，验证修订号、任务行回滚和扩容后重试。配合 runtime.rs 的 retry_pending 与退出失败回归。未填满主机磁盘。

services/updates.rs 的 primary_update_mode 对独立运行时区分 Windows 便携更新与发布页。GPUI updates.rs 在 Windows 准备安装后复查锁屏、弹窗和忙碌窗口，写入成功才提交。其他平台发布页模式不直接替换安装文件。已验证状态切换、忙碌拦截、目标版本和取消。实机安装与重启仍未验证。

## 第 70 批 · 8.02 解锁后的空闲计时

[Tauri](../../../apps/tauri/src/renderer/hooks/use-session-security.ts) 在锁定时仍接收公开配置，解锁后按当前超时重新建立计时器。GPUI 的 [security_reply 和 security_settings_changed](../../../apps/gpui/src/settings/security.rs) 在锁定时忽略迟到响应，[unlock](../../../apps/gpui/src/lock_screen.rs) 只重置最后活动时间。原先锁定期间保存的超时直到重启才生效。

[隔离库回归](../../../apps/gpui/src/store.rs) 在启动锁定后将“永不”改为 3 分钟。修复前解锁后读到 0。现在 verify_unlock 在密码核验成功后读取公开配置，只有接收连接库成功才恢复新的计时值。错误密码仍看不到连接，锁定期间不回填设置草稿。此分支没有新增界面。

## 第 71 批 · 7.08 与 8.02 移除密码和锁屏重叠

[Tauri](../../../apps/tauri/src/renderer/hooks/use-session-security.ts) 在收到无主密码配置后退出锁定。GPUI 不允许公开通知解锁。[安全设置提交](../../../apps/gpui/src/settings/security.rs)调用[本地运行时](../../../crates/fileterm-runtime/src/services/security.rs)验证当前密码并写入，提交反馈至少显示 360 毫秒。修复前在提交后立即锁定，隔离库复现工作区已锁定、原密码却不再有效。

[锁屏入口](../../../apps/gpui/src/main.rs)和本次删除共用互斥状态。先锁屏则取消尚未执行的删除。写入已开始时锁屏会等待本地命令结束，不等界面反馈。只有本次命令确认已无密码才跳过锁屏，错误密码仍能锁屏。已锁定的工作区不由迟到响应解锁。

[隔离测试](../../../apps/gpui/src/settings/security/tests.rs) password_removal_is_ordered_with_lock 覆盖先锁定、错误密码、删除成功后反馈前锁定，直接验证磁盘密码与锁定状态。[提交中](../region-previews/index.html?client=compare&q=settings-security-remove-busy)和[锁屏](../region-previews/index.html?client=compare&q=security-lock-focused)复用现有画面。未验证慢盘下的等待时长和多进程同时改密。
