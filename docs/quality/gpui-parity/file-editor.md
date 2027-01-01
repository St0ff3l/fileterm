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

## 4.13–4.15 文件、偏好设置、编辑、搜索和状态栏

以 321d4f8f 的[文件编辑器](../../../apps/tauri/src/renderer/features/files/file-editor-modal.tsx)、[样式](../../../apps/tauri/src/renderer/styles/features/file-editor.css)与[编码和语言](../../../apps/tauri/src/renderer/features/files/file-editor-config.ts)为基准，对应 [GPUI 控件](../../../apps/gpui/src/file_editor/controls.rs)、[文档](../../../apps/gpui/src/file_editor.rs)、[换行符历史](../../../apps/gpui/src/file_editor/model.rs)、[语言列表](../../../apps/gpui/src/file_editor/languages.rs)与[繁简转换](../../../apps/gpui/src/file_editor/conversion.rs)。[七组菜单预览](../region-previews/index.html?client=compare&q=file-editor-menu-)均使用有草稿的 YAML。

- 4.13 文件菜单保存依赖可编辑和有修改，保存期间显示忙态文案。重新按编码打开从文件菜单切到状态栏列表，替换原悬停子菜单。偏好开关保持菜单展开，允许连续调整。空白字符写入 UI 状态，换行、行号和缩略图保留在文档中。
- 4.14 编辑菜单检查撤销、重做、全选和两种转换。GPUI 异步转换期间保留只读保护并比对原文。搜索菜单进入查找、替换和跳转。按 Monaco 0.58 的 findController.js 和 standaloneGotoLineQuickAccess.js，macOS 用 Cmd+G、Cmd+Shift+G 查找下一个和上一个，Ctrl+G 跳行，Cmd+Option+F 替换。三端支持 F3 和 Shift+F3。未验证系统剪贴板对搜索词的影响。
- 4.15 换行符标明平台，状态栏菜单向上靠右展开。编码列表保留 15 个选项，草稿、读取或保存期间禁用重载操作，仍可查看。过期来源额外禁止写入或重载。选择语言切换高亮，不更改文档正文。

[回归测试](../../../apps/gpui/src/file_editor/regression.rs)直接点击偏好、文件、重新打开、换行符、编码和语言，检查偏好切换不收起、Escape、修改后不能重载、语言选择与关闭。另测查找前进后退、替换、Ctrl+G、撤销重做、繁简转换和保存中关闭。测试环境为 macOS，未验证所有语言的高亮质量、系统输入法和跨平台键盘。菜单字重和选中底色仍待视觉验收。

## 4.16–4.17 新发现的二级路径

Monaco 的 gotoLineQuickAccess.js 支持负行列、逗号和井号分隔、可见列、偏移量和零基准按钮。GPUI 当前使用独立行列弹窗，严格解析正数行列，缺少上述能力与定位预览。继续比对选区查找、正则、整词、历史、无匹配回退与快捷键焦点。两条暂未勾选。

## 第 48 批 · 跳转到行和字符偏移

[搜索菜单](../../../apps/tauri/src/renderer/features/files/file-editor-modal.tsx) → `editor.action.gotoLine` → Monaco 的 `contrib/quickAccess/browser/gotoLineQuickAccess.js`。对照 `common/core/cursorColumns.js` 和 `common/model/indentationGuesser.js`，在 [打开](../../../apps/gpui/src/file_editor.rs)和[重读](../../../apps/gpui/src/file_editor/model.rs)时检测缩进。[位置计算](../../../apps/gpui/src/file_editor/location.rs)区分屏幕列和 UTF-16 偏移，支持冒号、逗号、井号、负数回数和边界裁剪。偏移按 LF 或 CRLF 计算。

[搜索 → 跳转到行或 Ctrl+G](../../../apps/gpui/src/file_editor/controls.rs)打开顶部输入框。输入行列时预览目标行，保留原光标。第二个冒号显示偏移基准按钮，设置写入 GPUI 状态。Enter 或点击结果定位，Esc 恢复滚动。[按键测试](../../../apps/gpui/src/file_editor/regression.rs)覆盖预览、取消和确认。[并排预览](../region-previews/index.html?client=compare&q=file-editor-goto)覆盖初始、3:5 和 ::10。未验证折叠或长行折行后屏外目标的居中精度、跨进程恢复偏移设置及三端原生焦点。屏外位置依赖逻辑行高估算。

### 待查 4.17 和 4.18

Monaco 的 `contrib/find/browser/findController.js` 分别处理 `toggleSearchScope` 和 `togglePreserveCase`。GPUI 经 `controls.rs` 进入 gpui-base 1.2.0 的 `input/editor/search.rs`，`open_search` 用选中文本填充查询，`replace_all_search_matches` 使用匹配器返回的全部区间。仍需检查上层面板有无额外范围限制，分别验证选区内外同名文本、大小写替换、捕获组和撤销。选区填充查询不能作为选区内替换的验证证据。

## 第 49 批 · 查找、替换和选区边界

[搜索菜单和挂载选项](../../../apps/tauri/src/renderer/features/files/file-editor-modal.tsx) → Monaco `findController.js` 的 StartFindAction、StartFindReplaceAction、getSelectionSearchString → `findModel.js`。GPUI [窗口捕获](../../../apps/gpui/src/file_editor/view.rs)和[菜单、F3](../../../apps/gpui/src/file_editor/controls.rs)进入[查找逻辑](../../../apps/gpui/src/file_editor/search.rs)。原生输入动作早于按键回调，单改菜单无法修复 Cmd+F。修复后[按键测试](../../../apps/gpui/src/file_editor/regression.rs)在 host、HOST、hosts 三个词上从 3 个匹配切换到 2 个再到 1 个，验证正则无效时替换数为零，修正查询后无匹配，多行选区保留查询，单行选区带入替换。空选区查找按默认分词，直接替换不带入光标词。各语言特有分词、焦点在替换输入框时重新打开和系统查找剪贴板待验。

[四组并排预览](../region-previews/index.html?client=compare&q=file-editor-find)展示 host、missing、无效表达式和替换。Tauri 用实际菜单及输入框，GPUI 经文档动作设置 SearchSession。GPUI 内建面板仍显示 0/0、Invalid 和文字按钮，缺少 Monaco 的 No results、完整错误说明、范围开关和保留大小写按钮。四组图仅记录当前差异。

- 4.18 已确认缺失。Monaco 的 toggleSearchScope 忽略空选区，跨行选区若止于第一列则回退至上一行末尾。findModel.replace 先判断当前选区是否命中，未命中只选择下一个。replaceAll 只处理作用域内匹配。replacePattern.js 仅对静态替换调用 base/common/search.js 的保留大小写逻辑，连字符或下划线分段数一致时可逐段处理。GPUI 1.2.0 的 input/search.rs 直接调用 gpui-base 的 input/editor/search.rs，单次替换按匹配索引，全部替换取全文匹配，未限制选区。修复须覆盖选区外同名文本不变、作用域随编辑移动、一次撤销、正则捕获组与只读状态。
- 4.19 另列历史与面板反馈。Monaco findWidget.js 延迟 500 毫秒分别记录非空查找词与替换词，contextScopedHistoryWidget.js 按焦点处理上下箭头及 Alt 组合。GPUI 内建面板仅保留上次查询。仍需实现历史导航并实测浮层、焦点和错误状态。

选区安全约束来自 gpui-base 的 `input/editor/decorations.rs` 和 `input/base/state.rs`。RangeDecorationCollection 跟踪 UTF-8 区间，范围被删空后撤销不会恢复标记。范围消失时不能回退到全文。replace_ranges 可一次提交多处编辑，但会主动允许编辑，调用方必须先核对锁定、来源、加载、保存和只读状态。

## 第 50 批 · 选区替换、历史与确认边界

以 main 321d4f8f 的 [file-editor-modal](../../../apps/tauri/src/renderer/features/files/file-editor-modal.tsx) 为入口。复核 Monaco 的 findController、findWidget、findModel、replacePattern、base/common/search 和 history/contextScopedHistoryWidget，分别追到按钮、键盘、编辑命令和历史导航。

- [搜索 → 替换 → 选区开关 → 保留大小写](../../../apps/gpui/src/file_editor/search.rs)。编辑器保留 GPUI 匹配器，取消内建全文替换面板。用跟踪文本编辑的区间过滤匹配，跨行选到下一行第一列时剔除换行。未启用范围和范围已被删空分别处理。关闭或重读会释放区间。
- [单次及全部替换](../../../apps/gpui/src/file_editor/search/replace.rs)共用写入前检查。重新同步匹配，校验锁定、文件来源、加载保存和可编辑状态。单次先定位，选区等于命中时才写入。一次提交所有编辑。静态替换按连字符或下划线分段保留大小写，正则处理整段、数字捕获、转义及大小写指令。
- [浮层与历史](../../../apps/gpui/src/file_editor/search/panel.rs)按焦点区分两个输入框，500 毫秒后记录非空内容，去重并跳过当前值。查找错误、无结果、上一个、下一个、关闭返回焦点和只读按钮分别处理。历史限当前文档，不写入磁盘。尚未验证跨窗口历史、输入法组合键及不同平台键盘布局。
- [回归](../../../apps/gpui/src/file_editor/regression.rs)用三行同名文本检查中间一行大小写转换、全部替换后一次撤销、选区删除后不写入其他行。另测单次定位、保存中拒绝、Esc 焦点恢复。历史和捕获转换另有单元测试。[并排预览](../region-previews/index.html?client=compare&q=file-editor-find)更新四组并新增选区及保留大小写状态。预览选中全文以展示开关，局部边界由测试验证。
- 4.20 待走查。GPUI 底层仍为 Rust regex，不能等同 JavaScript 的回溯引用和前后查找。范围过滤作用于计数、导航和写入，编辑器底层仍可能高亮范围外命中。零宽、多选区、折叠区和撤销后再次操作须分别验证。面板字符图标与原版 Codicon、字体、焦点色和窄窗折叠仍待视觉验收。

## 第 51 批 · 多选区与零宽匹配

Tauri main 321d4f8f 的 [Monaco 挂载配置](../../../apps/tauri/src/renderer/features/files/file-editor-modal.tsx)启用 addExtraSpaceOnTop。沿 findWidget 的视图区、findModel 的作用域和 textModelSearch 的逐行及跨行路径核查，发现 gpui-base 1.2.0 的 SearchMatcher 排除了空匹配，而 element.rs 直接读取全文匹配绘制。过滤最终替换列表仍会留下选区外高亮，并遗漏选区内的行首锚点。

- [匹配及装饰](../../../apps/gpui/src/file_editor/search/matches.rs)按选区切片，区分逐行和跨行模式。选区或正则模式关闭内建全文高亮，计数、导航、装饰和[捕获组替换](../../../apps/gpui/src/file_editor/search/replace.rs)共享匹配范围。捕获展开使用原命中的片段。编辑及撤销后重新读取跟踪范围，写入前再次计算。
- [视图](../../../apps/gpui/src/file_editor/view.rs)为可见零宽位置绘制竖线，按查找或替换面板高度在文首留空。[跳转](../../../apps/gpui/src/file_editor/controls.rs)和[匹配导航](../../../apps/gpui/src/file_editor/search.rs)仅展开覆盖目标的折叠区。滚动留空采用 GPUI 布局模拟，仍需实机核查长文档滚动和折行。
- [测试](../../../apps/gpui/src/file_editor/regression.rs)覆盖两个非连续中文选区内的捕获组替换、撤销、四处零宽插入和中间同名文本保持原样。两段折叠分别通过查找和跳转展开，确认另一段不受影响。[首行选区](../region-previews/index.html?client=compare&q=file-editor-find-partial)只匹配 server 中两个 e，[行首](../region-previews/index.html?client=compare&q=file-editor-find-zero)匹配七处，包含末尾空行。
- 4.21 保留未验证。Rust regex 不支持全部 JavaScript 正则语法，特别是前后查找和反向引用。还须核对混合换行、超大匹配集的导航与替换上限、编辑中的性能。当前不能按完全兼容验收。

第 51 批用填充色替换匹配框线。深色并排复查时，两端行首位置纵向对齐，GPUI 行号栏偏窄，零宽首个高亮原先覆盖字符，改为半透明后重录确认首字可见，当前行与 Tauri 相差一行。选区整行底色宽度和字重也仍有差异。保留当前匹配定位与绘制复验，不能按像素一致验收。

4.21 部分核对。Monaco textModelSearch.js 的 Searcher 在非空命中后继续从终点匹配，到片段末尾才停止。空结果按 Unicode 码点前进。GPUI 改用 find_at，测试 a🔥a 的 a* 返回字节区间 0..1、1..1、5..6。findModel.js 与 findWidget.js 限制装饰和计数为 19999，全部替换另行遍历。GPUI 自绘装饰和面板已加上限，仍缓存所有命中供导航及替换，超大文档内存、原生普通搜索装饰和 JS 断言兼容仍待查。

## 第 52 批 · 4.21 正则与大文件

重新拉取 origin/main，基准仍为 321d4f8f。Tauri 通过 [Monaco 编辑器](../../../apps/tauri/src/renderer/features/files/file-editor-modal.tsx)进入 findWidget.js 的 gu 输入校验，findModel.js 再按选项构建搜索，textModelSearch.js 按行或整段取匹配，replacePattern.js 解析捕获。GPUI 曾经在查找、错误提示和替换三处都依赖原生 matcher 对表达式的判断，导致有效的断言和反向引用被拒绝。

[GPUI 搜索](../../../apps/gpui/src/file_editor/search/matches.rs)改用 fancy-regex 0.22，保留默认回溯限制。查找和[替换](../../../apps/gpui/src/file_editor/search/replace.rs)共用表达式和原始选区片段，编译失败或匹配中止不提供部分结果。[面板](../../../apps/gpui/src/file_editor/search/panel.rs)使用本次执行的错误。验证正向、后向断言与数字引用同时出现时只替换符合上下文的中文字符对，回溯限制触发时不暴露之前行的命中，20001 个中文结果仍可访问最后一项。[断言预览](../region-previews/index.html?client=compare&q=file-editor-find-assertion)在合成地址中匹配一处。

4.22 待查。fancy-regex 与 JavaScript 的字符类、未参与捕获组、具名引用及非法语法边界仍可能不同。载入时 [normalized](../../../apps/gpui/src/file_editor/model.rs) 已把 CRLF 和孤立 CR 转成 LF。Monaco 超过限制时整文替换会读取 LF 文本，GPUI 使用原子多段编辑。尚未验证大量替换后选区、撤销和内存占用。

## 第 53 批 · 4.22 全部替换与选区

基准 origin/main 321d4f8f。沿 Monaco findModel.js → replaceAllCommand.js、replaceCommand.js → cursor.js 的 trackSelection → intervalTree.js 的 nodeAcceptEdit 核对。用仓库内 Monaco 和 Chromium 实际启动查找替换。把“猫 ”重复 3 次，将猫替换成 ab，第二个字的列区间从 3–4 移到 4–5。命中 19999 或 20001 处时，不限范围的替换改写整段，原列号保持不变，撤销恢复原文。19998 个连续匹配走相邻合并路径。

[GPUI 替换](../../../apps/gpui/src/file_editor/search/replace.rs)以前交给 gpui-base 为每一处建立独立光标，下一次打字可能改写全部位置。现在合并相邻范围，整文达到上限时合成一次编辑，限定选区时保留范围。按 UTF-16 跟踪原选区、方向和行末插入。测试覆盖反向选择、中文、表情、删除、插入、一次撤销恢复和两万处以上的末尾命中。[全部替换后预览](../region-previews/index.html?client=compare&q=file-editor-find-applied)以 app.yaml 的六处数字替换为例，原版点全部替换，GPUI 调用同一业务处理并断言只有一个选区。四种外观单独重置上个场景的保留大小写开关。

用相同输入比对 Node RegExp gu 和 fancy-regex。未转换时，后者的单词字符包含汉字，数字包含阿拉伯文数字，猫cat猫的 cat 没有单词边界。具名反向引用和可变长后向断言样例一致。[字符类转换](../../../apps/gpui/src/file_editor/search/ecma.rs)处理单词、数字、空白、点号、边界、转义和字符类中的退格。仍有明确差异，(a)?b 之后引用未参与的第一组时，JavaScript 可匹配 b，当前引擎不匹配。独立的内联大小写标志在 JavaScript 中无效，当前引擎接受。4.23 跟踪这些情况、超量替换后重做、混合换行及限域大批量性能。

## 第 54 批 · 4.23 未参与捕获、非法分组与重做

编辑器 → 查找 → 开启正则 → [可选捕获](../region-previews/index.html?client=compare&q=file-editor-find-optional)或[非法分组](../region-previews/index.html?client=compare&q=file-editor-find-flags)。对照 Monaco 与 Node RegExp，GPUI [转换器](../../../apps/gpui/src/file_editor/search/ecma.rs)让未参与的数字和具名引用匹配空串，拒绝独立标志和原子分组。Chromium 打开深色并排页，两端均命中一处 port，独立标志均提示 Invalid group。

全部替换 → 撤销 → 重做。[替换逻辑](../../../apps/gpui/src/file_editor/search/replace.rs)将文本与选区还原纳入同一撤销组。[回归](../../../apps/gpui/src/file_editor/regression.rs)覆盖 3、19999、20001 处，重做后保留单个反向选区。4.24 待核限域大批编辑性能与其他 JS 正则边界。

9.03 复核[编辑器局部对照](../region-previews/editor-detail.png)。当前深色原图两端均有错误条，未保存文字、标签底色、错误底色与前表相符。错误条边框分别为 #6d3735 与 #6e3835。GPUI 字形更重，焦点环与面板高度仍待同缩放实机验收。

## 第 55 批 · 4.24 大选区与字符类

[编辑器实测](../../../apps/gpui/src/file_editor/regression.rs)对照 Monaco findModel 的 replaceAll → _regularReplaceAll。选区内有 20001 个以空格分开的猫，选区两头各有一个同名字符。替换为 ab 后，首尾均未改，撤销和重做分别恢复原文与结果，反向单选区仍在。四种数量和范围组合在本机两次耗时 4.16 秒和 4.37 秒。试验合并写入后耗时 38.59 秒，采样落在高亮布局，未采用该方案。耗时含初始化与绘制，不能视为纯替换耗时。

[字符类](../../../apps/gpui/src/file_editor/search/ecma.rs)按 JS gu 验证空集、否定空集、左方括号、双与号和双波浪号。避免 Rust 集合运算改变匹配。两端[实际预览](../region-previews/index.html?client=compare&q=file-editor-find-class)搜索 `p[o&&x]rt:`，均匹配 port 一处。4.25 待核非法范围、转义、多选区长行绘制。

## 第 59 批 · 4.25 转义与多选区长行

Monaco textModelSearch.js 使用 Unicode 模式。按 Node RegExp 的 gu 结果校验 file_editor/search/ecma.rs。新增控制字符、空字节、垂直制表符与十六进制范围，拒绝非法身份转义和集合充当范围端点。对照[有效转义](../region-previews/index.html?client=compare&q=file-editor-find-escape)及[非法范围](../region-previews/index.html?client=compare&q=file-editor-find-range)四种外观。GPUI 的错误提示右侧仍多出空白。

regression.rs 在同一长行首尾选择两个猫字，中间保留同名命中。按正反方向切换并绘制帧，验证只在两处间移动。matches.rs 提供范围给 GPUI 的 layout_range_decorations，后者按屏幕可见跨度裁剪。未做长行像素断言。

## 4.26 Unicode 与跨行

核对 Monaco textModelSearch.js 的 isMultilineRegexSource 与 search/matches.rs。实际换行与转义 n、r、W 可启动多行，双反斜线保持字面。search/ecma.rs 将相邻固定宽度的 UTF-16 高低代理合成单个码点，验证重复量词、表情范围与 Script=Han。未配对代理、不同引擎的 Unicode 属性别名列入后续边界，暂不扩展路径。
