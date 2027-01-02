# 传输事件、任务范围与历史

对照基准为 `origin/main` 的 `321d4f8f`。入口包括会话底部的传输任务、独立文件传输页、普通会话文件面板和双栏目标目录。任务行和按钮见[传输详情中的任务行](transfer-rows.md)。本轮仅改 GPUI。两端仍从各自的数据目录加载任务。

## 从共享服务到主窗口

- **排队与失败回滚**。[创建任务](../../../crates/fileterm-runtime/src/services/transfers/creation.rs#L435)先检查目标占用，写入内存和日志。写入失败撤回内存项，成功才发事件和启动任务。[更新任务](../../../crates/fileterm-runtime/src/services/transfers/runtime.rs#L92)按 ID 修改记录并写更新时间。静默更新不通知窗口，普通事件推送进度，持久化事件等待日志写入。进度按任务限流，校验和替换目标阶段保留自己的状态。
- **快照与事件载荷**。[快照](../../../crates/fileterm-runtime/src/commands/window_commands.rs#L64)在锁内分配工作区修订号。快照和 `transfer:update` 都使用 [to_ui_task](../../../crates/fileterm-runtime/src/services/transfers/model.rs#L213)，去掉端点信息和下载根目录，保留清单标志，清空明细。界面不回读凭据或完整断点清单。
- **恢复与清理**。[加载日志](../../../crates/fileterm-runtime/src/services/transfers/journal.rs#L55)检查版本、导入旧记录、按原位置读取并核对清单。重启时[原活动任务](../../../crates/fileterm-runtime/src/services/transfers/model.rs#L531)按可续传能力变为暂停或取消，清空速度、保留原时间。[首次加载](../../../crates/fileterm-runtime/src/services/transfers/runtime.rs#L7)重试本地清理。[清空操作](../../../crates/fileterm-runtime/src/services/transfers/cleanup.rs#L439)复核 ID、终态、不可续传和无待清理文件这四个条件。两端共用这些分支，本轮未修改日志和清理逻辑。

## 双端入口与处理结果

1. **启动主窗口 → 首次快照前收到进度 → 快照到达**。Tauri [事件桥](../../../apps/tauri/src/bridge/shared-api.ts#L585)和 [useWorkspaceIpcSync](../../../apps/tauri/src/renderer/hooks/use-workspace-ipc-sync.ts#L539)按 ID 暂存进度，首次快照回调或初始请求结束时回放。独立连接编辑窗口只加载连接库。GPUI [Sessions](../../../apps/gpui/src/session.rs#L121)直接订阅主运行时，事件队列溢出时补拉快照。旧实现会丢掉先到而首次快照尚未包含的任务。已修正 [reconcile_transfers](../../../apps/gpui/src/library/transfers.rs#L36)，首次合并按事件顺序补齐缺失 ID，同 ID 合并进度。后续快照仍可删掉已清理的历史。
2. **任务更新 → 日志超限**。[Tauri 任务历史](../../../apps/tauri/src/renderer/features/transfers/transfer-history.ts)和 [GPUI 事件更新](../../../apps/gpui/src/library.rs#L234)都在原位更新同一 ID，首次出现追加到末尾。[保留策略](../../../apps/gpui/src/library/transfers.rs#L80)与[共享服务](../../../crates/fileterm-runtime/src/services/transfers/model.rs#L390)一致。优先保护全部非终态、可续传项和待清理项，即使超过 [200 条](../../../packages/shared/src/index.ts#L2)仍保留。其余按更新时间、缺失时按创建时间、再缺失取零，同时间保留靠后的任务，显示顺序不重排。
3. **同一连接多标签 → 分屏或切后台 → 查看传输**。Tauri [可见根标签](../../../apps/tauri/src/renderer/hooks/use-workspace-tabs.ts#L153)排除后台、关闭中及分屏子页。[主布局](../../../apps/tauri/src/renderer/features/layout/app-main-workspace.tsx#L808)再排除本地终端。[作用范围](../../../apps/tauri/src/renderer/features/transfers/transfer-scope.ts)优先匹配复制来源的标签或连接、直接目标标签，其余同连接任务仅在目标标签缺失或不可见时接管。GPUI [scoped](../../../apps/gpui/src/library/transfers.rs#L104)已排除本地终端和空 ID，复用[前后台根标签过滤](../../../apps/gpui/src/library.rs#L210)，递归处理旧快照缺少父标签字段的嵌套分屏，保留兼作首个叶节点的根。独立传输页显示全部任务，缺少活动会话或连接 ID 时会话列表为空。
4. **上传失败、暂停或中断 → 同一事件重发 → 恢复**。对照 [uploadFailureBanner](../../../apps/tauri/src/renderer/hooks/workspace-ipc-sync-utils.ts#L112) 与 [UploadNotices](../../../apps/gpui/src/status.rs#L23)。优先处理目标已更新但备份清理失败，再判断禁止删除、权限拒绝和提权命令错误。按 ID、状态、更新时间和原始消息去重，恢复到其他状态或移除任务时清理。快照不会吞掉随后到达的首次提示。
5. **普通会话文件面板 → 下载 → 当前本地目录**。Tauri [下载监听](../../../apps/tauri/src/renderer/hooks/file-operations-transfers.ts#L218)只在主桌面窗口的下载完成且父目录匹配时刷新。GPUI 原先只处理双栏传输页。已将 [Panel](../../../apps/gpui/src/session/files.rs#L277) 接入[下载完成事件](../../../apps/gpui/src/session/files/transfer/refresh.rs)。加载中或操作繁忙时合并刷新，执行前再次核对锁定状态、会话修订、连接、权限模式与目录。被动刷新复用原始路径，不唤起共享目录凭据弹窗。
6. **双栏传输 → 上传、下载或服务器间复制 → 目标目录和文件夹子目录**。对照 [订阅条件](../../../apps/tauri/src/renderer/features/file-transfer/file-transfer-workspace.tsx#L211)、[目标判断](../../../apps/tauri/src/renderer/features/file-transfer/transfer-refresh.ts)和[路径比较](../../../apps/tauri/src/renderer/hooks/file-operations-utils.ts#L93)。GPUI [affected](../../../apps/gpui/src/session/files/transfer/refresh.rs)已对齐本地大小写、盘符、正反斜杠和尾部分隔符处理，远程使用区分大小写的 POSIX 路径，按标签或连接匹配。缺失目标时仅双栏允许按方向刷新。错误端、已分离端、断开或修订已变的端不会自动发请求。[请求状态](../../../apps/gpui/src/session/files/transfer/listing.rs#L123)合并加载中的更新。

## 保留差异与验证边界

- Tauri 在主窗口初始加载结束时统一回放。GPUI 按需取首次快照，先处理到达的事件，首次合并时补齐记录。GPUI 保留既有过期进度保护，拒绝严格早于现有任务的事件，已存在任务在快照中以较新时间为准。Tauri 按到达顺序更新。两端遇到乱序、同毫秒状态变更或初始化期间先失败后成功时，提示时机和最终状态仍需实机比对。
- Tauri 关闭会话时先标记关闭中。[GPUI 关闭链路](../../../apps/gpui/src/tabs/order.rs#L245)等待命令快照移除标签，期间同连接任务的接管可能稍晚。双栏页不活跃时，Tauri 取消事件订阅，GPUI 可暂存刷新请求并在重新显示后处理。
- Node 24.15.0 下 `file-transfer`、`transfer-history`、`file-operations-download` 三组 Tauri renderer 测试共 18 项通过。GPUI 新增的 6 项测试均通过，覆盖[首次快照、历史与会话范围测试](../../../apps/gpui/src/library/transfers/events.rs)及[路径与普通面板事件测试](../../../apps/gpui/src/session/files/transfer/refresh.rs)。原有快照移除、断点清理保护、目标目录突发刷新和上传告警优先级用例也通过。普通面板夹具禁止枚举实际目录，只验证事件与待刷新状态。真实 SSH、FTP、共享目录、跨平台磁盘变更、事件乱序和多实例日志并发仍未实测。

[上传警告回归](../../../apps/gpui/src/status.rs)通过正式快照入口验证两种先后顺序。快照先到时，首条失败事件必须提示。事件先到时，空的首次快照仍保留事件且不重复提示。下一份快照移除任务后，同 ID 的新失败可以重新提示。

## 第 61 批测试依据 · 4.05

[GPUI 回归](../../../apps/gpui/src/library/transfers/events.rs) 中的 `hydration_replays_pending_events_once_in_arrival_order` 于第 60 批全套测试通过。历史加载与进度事件交错，重放待处理事件并保留更新的记录。
