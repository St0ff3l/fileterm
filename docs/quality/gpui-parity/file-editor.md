# 文件编辑器保存与放弃更改

第 22 批基准为 `origin/main` 的 `321d4f8f`。[四组对比](../region-previews/index.html?client=compare&q=file-editor-)使用合成 YAML。原版编辑器内部没有另存为命令，原清单中假设的另存覆盖路径拆成了实际的保存、关闭与外部修改冲突。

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

禁用态按 60% 透明度绘制。上边距按实际生效的通用错误区样式取 12 px。背景合成仍有单通道 1 级差异，禁用文字边缘、字重、确认框阴影和位置仍有差别。合成窗口下确认框中心比 Tauri 高约 10 逻辑像素，未用固定偏移补偿。
