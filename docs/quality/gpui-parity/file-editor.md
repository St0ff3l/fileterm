# 文件编辑器读取、保存与放弃更改

第 22 批基准为 `origin/main` 的 `321d4f8f`。[编辑器对比](../region-previews/index.html?client=compare&q=file-editor-)使用合成 YAML。原版编辑器内部没有另存为命令，原清单中假设的另存覆盖路径拆成了实际的保存、关闭与外部修改冲突。

## 4.06 文件右键到编辑器

[Tauri 右键菜单](../../../apps/tauri/src/renderer/features/files/file-context-menu.tsx) → [远程类型和大小检查、读取与写回](../../../apps/tauri/src/renderer/hooks/use-file-editor.ts) → [独立窗口](../../../apps/tauri/src/renderer/features/layout/app-standalone-windows.tsx) → [编辑器](../../../apps/tauri/src/renderer/features/files/file-editor-modal.tsx)。[GPUI 菜单](../../../apps/gpui/src/session/files/menu.rs) → [打开行](../../../apps/gpui/src/session/files/table.rs) → [读取](../../../apps/gpui/src/session/files/actions.rs) → [远程文件检查](../../../apps/gpui/src/session/files/classification.rs) → [编辑器](../../../apps/gpui/src/file_editor.rs)。目录进入路径，普通远程文件检查二进制后缀和超过 16 MB 的提示。本地写回保留外部变更保护。GPUI 还识别 MiB 等单位，Tauri 的近似大小转换只定义 B 到 TB。

[文件编辑器样式](../../../apps/tauri/src/renderer/styles/features/file-editor.css)与[暗色弹窗皮肤](../../../apps/tauri/src/renderer/styles/features/component-skins/modals-skin.css)对应 [GPUI 文件视图](../../../apps/gpui/src/file_editor/view.rs)。未保存使用 accent-secondary 和 accent-muted，保存中禁用，成功两秒后隐藏。失败复用带边框的错误区，暗色边框使用危险色 28%，背景 8%。读取与保存中禁用标题栏关闭。

## 4.08 系统关窗与二次确认

[关闭请求](../../../apps/tauri/src/renderer/hooks/use-app-workspace.ts) → [放弃确认](../../../apps/tauri/src/renderer/components/common/confirm-action-dialog/confirm-action-dialog.tsx) 对应 [GPUI 窗口](../../../apps/gpui/src/form_window.rs)和[确认按钮](../../../apps/gpui/src/ui/confirm.rs)。保存中只记录一次关闭意图，完成后重新检查草稿。文件来源过期或应用锁定时保留文档。未保存时显示放弃后果，默认聚焦取消。Enter、空格和 Escape 取消，显式放弃才移除窗口。

[编辑器回归](../../../apps/gpui/src/file_editor/regression.rs)模拟保存完成与失败后仍有草稿，检查取消保留修改和错误。[关闭测试](../../../apps/gpui/src/close.rs)分别验证按键取消和显式确认。预览使用合成状态，未修改用户文件。实际系统关窗、断线重连、编辑器菜单中的编码与语言列表、窄窗、字体和三端输入法继续跟踪。

## 颜色复核

从四种外观的原始 PNG 按 100% 和 125% 坐标取样。标题栏深色同为 `#242424`，浅色同为 `#f0f0f2`。以下数值按 Tauri、GPUI 顺序排列。

| 采样区域     | 深色                 | 浅色                 |
| ------------ | -------------------- | -------------------- |
| 未保存文字   | 两端 `#80b0f6`       | 两端 `#165ec2`       |
| 未保存底色   | `#303741`、`#313841` | `#d5ddec`、`#d6deec` |
| 错误区底色   | `#352828`、`#362928` | `#eddfe1`、`#eee0e2` |
| 放弃确认背景 | 两端 `#1e1e1e`       | 两端 `#fafafa`       |

第 25 批复查取消按钮。Tauri 的 `.ft-btn:focus-visible` 使用外阴影，GPUI `ui/confirm.rs` 的阴影透过透明按钮，导致深色中心区域偏黑。以弹窗底色合成次要按钮背景后，在逻辑坐标 (700, 448) 取样，GPUI 从 `#151515` 恢复为与 Tauri 一致的 `#1e1e1e`。仅作用于键盘聚焦的初始取消按钮。编辑器和双栏复制共用该分支。

禁用态按 60% 透明度绘制。上边距按实际生效的通用错误区样式取 12 px。背景合成仍有单通道 1 级差异，禁用文字边缘、字重、确认框阴影和位置仍有差别。第 22 批合成窗口下确认框偏高，原因见下。

## 4.09 首次读取失败与编码重试

[独立窗口](../../../apps/tauri/src/renderer/features/layout/app-standalone-windows.tsx) → [错误提示](../../../apps/tauri/src/renderer/features/files/file-editor-read-error.tsx) → [编码表](../../../apps/tauri/src/renderer/features/files/file-editor-config.ts) → [读取与重试](../../../apps/tauri/src/renderer/hooks/use-file-editor.ts)。GPUI 的[会话文件](../../../apps/gpui/src/session/files/actions.rs)和[双栏传输](../../../apps/gpui/src/session/files/transfer/actions.rs)都把读取结果传入独立窗口。

原先首次失败仍显示菜单、编辑区和状态栏。现在[视图](../../../apps/gpui/src/file_editor/view.rs)仅保留标题、可关闭按钮、错误与[编码重试](../../../apps/gpui/src/file_editor/controls.rs)。禁用占位项，复用 15 种编码。展开后 Escape 取消。重试时保留错误、禁用选择器。已有文档重读失败保留内容和编码。未保存、忙碌或来源失效时拒绝重载。Tauri 用读取序号排除过期结果，GPUI 单次只发起一个任务，[返回时](../../../apps/gpui/src/file_editor/model.rs)检查草稿、锁屏和会话来源。UTF-8 检测 BOM 后切换编码标记。

[下拉菜单](../../../apps/gpui/src/ui/select.rs)原先使用组件 CSS 的 280 px，实际[会话样式](../../../apps/tauri/src/renderer/styles/features/session.css)覆盖为 320 px。统一调整通用菜单上限，长列表的首项高亮、滚动条和阴影仍需对照。文件菜单中的编码子菜单与原版状态栏弹层入口仍有差别。

[双端预览](../region-previews/index.html?client=compare&q=file-editor-read-)包含首次失败、展开和忙态。GPUI 使用真实失败入口与选择器，切换忙态及返回结果用合成数据。[回归测试](../../../apps/gpui/src/file_editor/regression.rs)检查未加载时隐藏编辑器控件、重试成功、失败、锁屏、会话替换。真实远程重试和逐编码键盘选择仍待验证。

第 23 批发现 Metal 录制在调整窗口前通知缩放，导致布局视口仍是 1220×780，画布却按 1200×800 绘制。先设尺寸再通知缩放，并断言视口与输出尺寸，重录七组。未改变生产窗口尺寸或给确认框加偏移。

## 4.10 本地外部改写

[Tauri 保存](../../../apps/tauri/src/renderer/hooks/use-file-editor.ts)调用[共享本地写入](../../../crates/fileterm-runtime/src/sessions/local_files/file_operations.rs)，未传旧内容。[GPUI 保存](../../../apps/gpui/src/file_editor.rs)额外先按当前编码读取并比较原文，内容不同拒绝写入，保留草稿和错误。保留保护，未标一致。比较和写入之间仍有竞态。临时文件测试 local_save_preserves_marker_and_refuses_changed_content 验证 BOM、换行与冲突后磁盘内容。冲突后的手工恢复和远程并发写入待验。

第 27 批直接加载[并排预览](../region-previews/index.html?client=compare&q=file-editor-)复核。深色错误背景与边框统一由 [modal_error](../../../apps/gpui/src/interaction.rs) 按 8% 和 28% 合成。Metal 录制时对照 Tauri 原图检查未保存标签、失败条、放弃确认框与取消按钮的纯色位置，每通道最大差值 1。此检查不覆盖字形、整个焦点圈或动画。

第 29 批按用户截图重新打开对比页，核对实际载入的 file-editor-failure 和 file-editor-discard。四种组合的未保存文字区域均能找到上表中的实色文字。深色取消按钮沿逻辑 x=705 取竖线，Tauri 的 y=428–429 与 GPUI 的物理 y=534–535 同为 #374456，内圈同为 #151515。蓝色边线会受到 125% 缩放下的像素覆盖率影响，字形粗细和按钮垂直位置仍需复核。

第 31 批从 HTML 实际加载的图片复核[局部并排图](../region-previews/editor-detail.png)。左侧 Tauri、右侧 GPUI，依次截取标题中央、错误条左端和确认框中央，按相同逻辑尺寸展示。保留字重、边线与焦点环的可见差异。该图为深色胶囊样式的静态快照。

第 32 批找到[深色工作台覆盖规则](../../../apps/tauri/src/renderer/styles/features/component-skins/workstation-dark-skin.css)对通用确认框的影响。[共享确认框](../../../apps/gpui/src/ui/confirm.rs)深色改用默认边框，浅色保留弱边框。实测深色左边线从 #2b2b2b 恢复为 #383838，浅色保持 #e2e2e6。[四外观截图测试](../../../apps/gpui/src/file_editor/regression.rs)新增左边线取样与未保存文字实色断言。已重录编辑器、设备粘贴、复制和隧道删除的对应预览。文字粗细与焦点环抗锯齿仍有差别。

第 39 批按用户反馈重新读取合集中的四种外观、两个状态、两端共 16 张 PNG。按原版逻辑坐标 x=580–664、y=8–31 逐点采样，GPUI 乘 1.25 后向下取整。深色“未保存”实色 #80b0f6 命中数为 35、54，浅色 #165ec2 为 36、41。两种按钮外观结果一致。采样密度不同，不能单凭此数判断字重。确认框边框、背景和取消中心在回归测试的三个采样点均一致，失败条和标签底色见表。最终验收需在相同缩放下核对文字覆盖、焦点环和失败条整体高度。

第 41 批从本地合集重新打开 file-editor-failure 和 file-editor-discard。当前两侧都显示通栏错误区和取消焦点环，保存失败与放弃确认分属两个场景。Tauri 画面 1200 × 800，GPUI 画面 1500 × 1000，缩放到同宽时仍可见文字和边缘差异。沿用上表色值，最终同倍率验收前保留待查。

## 4.13–4.15 菜单复核入口（待续）

[原版菜单和状态栏](../../../apps/tauri/src/renderer/features/files/file-editor-modal.tsx)与[GPUI 控件](../../../apps/gpui/src/file_editor/controls.rs)首轮发现三处差异。文件菜单重新按编码打开在 Tauri 切到状态栏编码列表，GPUI 打开悬停子菜单。存在草稿时原版仍可展开编码菜单并查看禁用项，GPUI 禁用整个入口。原版换行符选项明确标注 Unix / Linux 和 Windows，GPUI 只显示 LF 和 CRLF。后续核对保存期间、选中语言、编辑与搜索操作及关闭菜单后的焦点，暂不勾选。
