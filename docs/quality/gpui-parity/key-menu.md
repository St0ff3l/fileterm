# 密钥管理器右键、删除确认与导入

基准为 Tauri `321d4f8f`。从[密钥行](../../../apps/tauri/src/renderer/features/ssh-keys/ssh-key-row.tsx)和[文件夹行](../../../apps/tauri/src/renderer/features/ssh-keys/ssh-key-manager-main.tsx)追到[菜单与确认回调](../../../apps/tauri/src/renderer/features/ssh-keys/ssh-key-manager-page.tsx)。[11 组预览](../region-previews/index.html?client=compare&q=home-keys-)共用脱敏样本。

| 操作                            | GPUI 对应位置与改动                                                                                                                                                                                                            |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 密钥行 → 指纹                   | [表格](../../../apps/gpui/src/library/table.rs)保留短指纹和完整提示。去掉原版没有的点击写剪贴板行为，加密与未加密行统一用钥匙图标。                                                                                            |
| 右键 → 修改备注 / 删除          | [菜单](../../../apps/gpui/src/library/key_folders.rs)使用 144 逻辑像素最小宽度、分隔线与危险色。引用中时禁用删除，行按钮提示原因。保留明确的“删除密钥”，Tauri 简中词条复用了键盘按键名“Delete删除键”。                         |
| 其他窗口更新 → 重新判断能否删除 | [密钥事件](../../../apps/gpui/src/editor/key_import.rs)同步列表，保留目录归属。正在加载时重启带版本检查的读取。缺少引用数时拒绝删除。打开菜单后的旧回调和[确认按钮](../../../apps/gpui/src/library/actions.rs)都检查当前状态。 |
| 删除 → 确认 / 取消              | 弹窗使用“删除”并说明原始文件保留。仅打开并取消。未删除任何真实密钥。                                                                                                                                                           |
| 文件夹右键 → 重命名 → Escape    | 还原行内编辑，取消后保留原名。删除文件夹只清除归属；Tauri、Web 与 GPUI 均说明密钥移回全部密钥。                                                                                                                                |

仍需核对系统日期格式、字体、菜单定位、嵌套按钮上的右键拦截、窄窗、拖放、读屏和跨系统鼠标行为。[删除确认](../../../apps/gpui/src/library/actions.rs)提交中禁止重复确认和取消，成功后关闭，失败在原位显示并允许重试。预览通过在确认前改变引用数触发保护，未实测磁盘写入失败。真实密钥库和多窗口并发未实测。

## 第 67 批 · 删除失败后的列表反馈

[管理器](../../../apps/tauri/src/renderer/features/ssh-keys/ssh-key-manager-page.tsx)发起删除，失败时 [useSshKeyLibrary](../../../apps/tauri/src/renderer/hooks/use-ssh-key-library.ts) 保留列表错误，确认框关闭只清空本次确认的错误。GPUI 现在把引用变化和异步删除失败同时反馈给确认框与密钥列表。关闭弹窗保留列表提示，收到密钥变更、刷新或开始新操作时清除。文件夹元数据写入错误单独保留。异步删除后仍重新读取列表，以处理删除已完成但清理文件夹归属失败的情况。

[双端预览](../region-previews/index.html?client=compare&q=home-keys-retained)从未被引用的密钥开始。Tauri 夹具在删除请求中推送引用数为 1 的事件并返回失败，GPUI 在提交前收到同一引用变化并阻止删除。两端按 Escape 后列表仍显示原因。GPUI 测试 `delete_feedback_survives_cancel_until_keys_change` 继续模拟解除引用，检查提示消失并恢复删除资格。未调用真实删除服务。

## 修改备注与导入

从[右键菜单和新建抽屉](../../../apps/tauri/src/renderer/features/ssh-keys/ssh-key-manager-page.tsx)进入[备注弹窗](../../../apps/tauri/src/renderer/features/ssh-keys/ssh-key-note-dialog.tsx)，再沿[导入回调](../../../apps/tauri/src/renderer/hooks/use-ssh-key-library.ts)追到[指纹比对](../../../crates/fileterm-runtime/src/services/ssh_keys/mod.rs)。GPUI [管理器弹窗](../../../apps/gpui/src/library/keys.rs)复用[连接编辑器的文件控件](../../../apps/gpui/src/editor/key_import/dialog.rs)。

- 密钥右键 → 修改备注。区分“修改密钥备注 / 保存备注”和“导入 SSH 私钥 / 保存”，有文件夹时显示分类及说明。编辑模式隐藏来源选择。按[通用确认框](../../../apps/tauri/src/renderer/components/common/confirm-action-dialog/confirm-action-dialog.tsx)默认将取消作为首选操作，备注输入框的回车和底部保存按钮共用提交条件。
- 新建密钥 → 选择文件 → 重新选择。原先仅保留路径，保存时将重复结果当成错误。现在选取后调用同一检查服务，显示已有备注。取消不覆盖前次选择，切换到文本时清除路径和重复提示。保存使用后端返回的已有 ID 更新归属，不覆盖已有备注。
- 新建密钥 → 填写文本。恢复标题、占位、说明和 176 像素编辑区。GPUI 保留非空文本默认遮罩和显隐操作，与原版可见文本有差异。切回文件时丢弃文本。

四个新场景使用合成元数据。已有的[独立导入窗](../region-previews/index.html?client=compare&q=key-import)和[独立备注窗](../region-previews/index.html?client=compare&q=key-note)同步使用 Tauri 的文件名、分类和备注。隔离回归测试使用临时目录和测试用 Ed25519 文件，验证目标文件夹已删除时首次归属失败、重试后仅一条密钥、原备注保留、重新归类和移回根目录。另一项测试覆盖取消重选、切换来源及文本清空。来源切换复用 [GPUI 分段控件](../../../apps/gpui/src/ui/segmented.rs)，确认框内可滚动。

未实测系统文件选择器、窄窗、跨平台焦点和磁盘权限失败。默认遮罩、文本区拖动缩放、控件边框和字体仍有差异。独立弹窗中 Tauri 取消按钮有焦点环，GPUI 截图未呈现相同焦点环。未实测备注框按回车提交的完整链路。

## 文件夹与并发写入

[密钥管理器](../../../apps/tauri/src/renderer/features/ssh-keys/ssh-key-manager-page.tsx) → [行内输入](../../../apps/tauri/src/renderer/features/common/manager-inline-folder-row.tsx) → [GPUI 目录](../../../apps/gpui/src/library/key_folders.rs)。新建重名保留输入，重命名冲突退出编辑。展开空目录保留空行，名称只占首列，其他列显示占位。筛选尊重目录名称与展开状态。[拖放](../../../apps/gpui/src/library/key_folders/drag.rs)按行高四分之一和四分之三区分排序与移入。

对照[连接与命令管理器](manager-actions.md)，密钥单独写 UI 状态。原先 Tauri/Web 可用旧快照覆盖新状态，GPUI 的读取与写入之间也有竞争；现在两端以共享运行时的条件写入保护整个条目，冲突时读取新状态并提示复核，保留未知扩展字段。删除文件夹重试前检查 ID 和名称；密钥导入、备注保存或删除已完成但归属写入失败时，明确反馈已完成部分。条件写入只保证同一进程内竞争，跨进程共用数据目录不受该锁保护。

[Tauri/Web 浏览器回归](../../../apps/tauri/tests/browser/ssh-key-folder-concurrency.mjs)覆盖中英文删除提示、外部写入、冲突后重试、目录改名保护、备注草稿和扩展字段；使用合成密钥，不执行真实删除。共享运行时同快照双线程条件写入测试通过；GPUI 编译检查通过，GPUI 窗口测试与 Web 原生 RPC 测试因本机磁盘空间不足未完成。实际双窗口、拖动边界及真实磁盘失败仍待验证。

[18 组并排预览](../region-previews/index.html?client=compare&q=home-keys-)含展开、空目录、新建、重名、删除及冲突。
