# 传输详情中的任务行

基准为 `origin/main` 的 `321d4f8f`。从「文件传输」或会话底部打开「传输任务」，用状态和方向筛选，再看单行的按钮、描述和进度。原版 [TransferCenter](../../../apps/tauri/src/renderer/features/transfers/transfer-center.tsx) 将当前范围的任务交给 [TransferPopover](../../../apps/tauri/src/renderer/features/transfers/transfer-popover.tsx#L191)。GPUI 的[任务范围和异步操作](../../../apps/gpui/src/library/transfers.rs)对应同一入口，行由 [transfer_card](../../../apps/gpui/src/library/transfers/view.rs) 渲染。独立的任务队列与这个弹层有不同的确认流程。

## 字段与布局

[任务类型](../../../packages/core/src/index.ts#L1027)和 [Rust 快照](../../../crates/fileterm-runtime/src/services/transfers/model.rs#L213)保留目录清单的存在标志，传给界面时会清空目录和文件数组。当前项目标签只判断有无清单，不检查数组长度。

| 操作或条件                 | 对照与修正                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 悬停任务行、文件名或路径   | 按[原版布局](../../../apps/tauri/src/renderer/styles/features/session.css#L1884)移除常驻卡片底色，悬停才显示背景。圆角 6px，上下内边距 9px，左右 10px。标题 16px，状态与附加信息 11px，时间 10px。长名称、目标路径、临时文件和附加信息省略显示，悬停可查看完整内容。                                                                                                                                                                                    |
| 上传、下载、服务器间复制   | 对照[状态和格式化函数](../../../apps/tauri/src/renderer/app/app-utils.ts#L343)及[中英文文案](../../../apps/tauri/src/renderer/i18n.ts#L1914)。[行状态](../../../apps/gpui/src/library/rows.rs#L43)按方向显示等待、运行、完成、失败、取消，暂停、中断、校验、替换目标使用通用文案。左列显示状态和本地时间，优先使用更新时间，缺失才取创建时间。右列按顺序拼接方向或来源与目标、大小、速度和百分比。                                                      |
| 总量未知、零字节、已知进度 | 未知大小只显示已有字段，去掉百分比和空进度槽。零字节仍是已知总量。按 1024 换算，KB 取整，MB 及以上不足 10 个单位保留一位小数。百分比限制在 0 至 100 并四舍五入。进度槽高 5px，宽度按 180ms 线性过渡。按[深色](../../../apps/tauri/src/renderer/styles/features/component-skins/session-skin.css#L221)和[浅色](../../../apps/tauri/src/renderer/styles/features/component-skins/light-skin.css#L711)分别取色，只有深色主题为成功、失败使用特殊进度颜色。 |
| 目标路径、断点和消息       | 有目标就显示。完成和取消后隐藏临时文件。消息与临时文件路径相同时只显示路径。其他消息独立显示，有目录清单且尚未完成、失败或取消时，在消息前加当前上传项目、当前下载项目或服务器间复制标签。                                                                                                                                                                                                                                                              |

## 按钮与请求

[操作分支](../../../apps/gpui/src/library/rows.rs#L23)与[原版按钮](../../../apps/tauri/src/renderer/features/transfers/transfer-popover.tsx#L210)逐项对照。按钮复用公共控件，按 [StableButtonLabel](../../../apps/tauri/src/renderer/features/common/stable-button-content.tsx#L39) 预留正常和处理中较宽的文案，高 22px，双按钮间距 6px。只有触发操作的按钮更换文案，同一行同时禁用。按钮悬停沿用公共组件的 120ms 缓出过渡，禁用透明度按[全局按钮样式](../../../apps/tauri/src/renderer/styles/global.css#L85)设为 0.58。

| 任务状态                   | 可见动作                                                                                                                   |
| -------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| 等待或运行                 | 可续传时显示「暂停」，不可续传时显示「终止」。                                                                             |
| 暂停、中断、失败           | 可续传时显示「继续」和「丢弃」。不可续传的暂停、中断任务仍能丢弃。不可续传的失败任务仅在有临时路径或待清理断点时显示丢弃。 |
| 校验、替换目标、完成、取消 | 常规情况下没有行内按钮。清理记录保留在弹层顶部。                                                                           |
| 断点清理失败               | 已有丢弃或终止操作时改走强制丢弃确认。其他原本没有行内按钮的状态在有待清理断点时显示「丢弃」。                             |

[共享命令](../../../crates/fileterm-runtime/src/commands/transfer_commands.rs#L100)调用[暂停、丢弃与继续](../../../crates/fileterm-runtime/src/services/transfers/cleanup.rs)，成功后回传快照。保留以下差异。

- 开启地址脱敏时，复制两端名称、路径、消息及对应悬停提示保留遮罩。原版任务行直接展示这些字段。
- 原版在任务状态变化时可提前清除忙碌文案，用独立的请求集合阻止重复操作。GPUI 保留待处理请求的行锁，直到命令返回。丢弃时可能先收到取消且断点待清理的事件，此时新按钮仍不可再次提交。
- 原版的按钮禁用透明度随过渡改变，GPUI 直接切换到禁用透明度。两端的字体栅格化和悬停提示组件也不同。

## 验证边界

[对照预览](../region-previews/index.html?client=compare&q=tasks-)中的 `tasks-active`、`tasks-busy`、`tasks-recovery`、`tasks-resuming`、`tasks-history`、`tasks-clearing`、`tasks-warning`、`tasks-force`、`tasks-discarding`、`tasks-finalizing` 对应[固定任务样本](../../../apps/gpui/src/visual/transfer_regions.json)。[行视图测试](../../../apps/gpui/src/library/transfers/view.rs)覆盖未知总量和零字节、复制信息脱敏、不同状态下的按钮与当前项目文案。已在 GPUI 隔离窗口点击「继续」，核对 100%、125%、150%、200% 四档缩放下的同排按钮高度、忙碌文案、整行禁用和切换前后控件边界。静态截图无法验证进度的逐帧变化、系统提示延迟或真实网络异步时序。未在三端连接真实主机执行续传、强制丢弃或删除。

macOS 深色胶囊按钮下，对齐到同一逻辑宽度后，比较 `active`、`busy`、`recovery`、`resuming`、`history` 和 `finalizing` 六组样本。按截图亮度范围估算，两行标题中心与原版相差不超过 0.7 个逻辑像素，进度槽中心最多约 1.4 个逻辑像素。此结果只覆盖这六组的纵向位置。清理时 GPUI 使用公共转圈图标，原版是 CSS 圆弧。浅色下仍可见进度色、字重和弹层阴影差异。

## 第 61 批测试依据 · 4.03

[GPUI 回归](../../../apps/gpui/src/library/transfers/view.rs) 中的 `resume_keeps_row_geometry_and_disables_discard` 于第 60 批全套测试通过。模拟中英文与多档缩放，恢复期间检查行尺寸和丢弃按钮。未覆盖所有悬停组合。
