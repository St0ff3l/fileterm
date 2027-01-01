# 终端查找与方向键操作

基准为 `321d4f8f`。从[右键](../../../apps/tauri/src/renderer/components/terminal-context-menu.tsx) → [打开查找](../../../apps/tauri/src/renderer/components/terminal-view-actions.ts) → [输入及按钮](../../../apps/tauri/src/renderer/components/terminal-find-bar.tsx) → [增量结果](../../../apps/tauri/src/renderer/components/use-terminal-view.ts)。样式在 [session.css](../../../apps/tauri/src/renderer/styles/features/session.css)。

[GPUI 查找条](../../../apps/gpui/src/ui/terminal/search.rs)调用[终端查找](../../../apps/gpui/src/services/terminal/search.rs)。对照了空查询、大小写、正则、Enter 和 Shift+Enter、上一条与下一条、350 毫秒延迟无匹配、手动提交即时无匹配、输出刷新与 Escape 关闭。关闭清空查询和选区，保留大小写与正则选项并恢复终端焦点。

[测试](../../../apps/gpui/src/ui/terminal/search/tests.rs)覆盖延迟提示、按钮焦点、被动刷新、跨高亮上限导航和宽字符换行。

## 第 20 批

[右键与查找](../region-previews/index.html?client=compare&q=workspace-find-)覆盖无选区菜单、空输入、命中、大小写与正则组合、无匹配。Chromium 实测空输入、命中和无匹配总宽约 349、377、439 px。GPUI 去掉占位文字，查询框按边框盒 182 px 布局，结果区随内容伸展。深浅主题实际边框在聚焦前后均是同色，撤回先前依据通用规则作出的焦点边框差异判断。

[分屏](../region-previews/index.html?client=compare&q=workspace-pane-)从 [SSH 工作区](../../../apps/tauri/src/renderer/features/workspace/session-workspace.tsx)与[本地终端](../../../apps/tauri/src/renderer/features/workspace/local-terminal-workspace.tsx)进入[布局](../../../apps/tauri/src/renderer/features/workspace/split-pane-layout.tsx)和[操作](../../../apps/tauri/src/renderer/hooks/workspace-tabs-pane-actions.ts)。对照 [GPUI 窗格](../../../apps/gpui/src/session/panes.rs)、[终端](../../../apps/gpui/src/session/terminal.rs)、[快照](../../../apps/gpui/src/session/opening.rs)。临时 SSH 排除分屏。双子节点按轴拖动限制在 10% 至 90%。窗格关闭按钮跟随内部焦点和悬停，查找层位于关闭按钮之上。关闭非活动窗格仅更新快照，避免主动抢焦点。移除原根时由 sync_snapshot_tabs 接收快照推荐的根。

[Metal 用例](../../../apps/gpui/src/visual/region_previews/terminal.rs)检查菜单、结果和未命中提示，进入右窗格查找后点击关闭并检查焦点。录制使用合成 SSH 数据。待核对选区与剪贴板权限、关闭失败和过期响应、正则引擎边界、超长历史、三端输入法。截图仍见命中背景、菜单禁用色、监控数据和文件列表差异，悬停渐变未验证。

## 第 33 批关闭失败与过期焦点

[快捷键分支](../../../apps/tauri/src/renderer/hooks/workspace-tabs-context-actions.ts)与[分屏关闭按钮](../../../apps/tauri/src/renderer/features/workspace/split-pane-layout.tsx)进入 [closePane](../../../apps/tauri/src/renderer/hooks/workspace-tabs-pane-actions.ts)。关闭活动窗格后由快照选定下一窗格，关闭非活动窗格不派发聚焦事件。失败交给 onError。

[GPUI 分屏](../../../apps/gpui/src/session/panes.rs) → [任务完成与选择](../../../apps/gpui/src/session/opening.rs)。原先快照即使因修订较旧被忽略，完成回调仍可重新激活终端。现在先同步数据，再检查发起时的激活请求与当前工作区修订。切回首页后迟到结果可以更新窗格树，但不能抢回焦点。回归使用只有前端夹具存在的右侧窗格触发后端关闭失败，检查保留活动窗格，随后模拟重试成功的快照及回调前切回首页。未实测远程断线重试。

## 第 65 批 · 正文快捷键、工具栏与右键

Tauri 的 [正文按键](../../../apps/tauri/src/renderer/components/terminal-lifecycle-input.ts) 忽略重复事件，[工具栏](../../../apps/tauri/src/renderer/components/terminal-dock.tsx) 经 [handleTerminalFind](../../../apps/tauri/src/renderer/components/terminal-lifecycle-interactions.ts) 切换查找栏。右键 runFind 只调用 openFind。

GPUI 的 terminal_key 和 app-search 现在共用 toggle_terminal_find。关闭时复用 close_terminal_find 清除选区并将焦点还给正文。右键继续调用 terminal_find。窗口测试 find_shortcut_toggles_once_per_press 用自定义 F7 打开，重复调用打开入口，返回正文再按 F7 关闭，随后长按不会重开。最后连续点击工具栏查找两次，分别断言打开和关闭。修复前第二次按键的关闭断言失败，修复后通过。

[双端命中预览](../region-previews/index.html?client=compare&q=workspace-find-hit) 沿用现有静态截图，补充入口说明。真实键盘自动重复与跨平台菜单分发仍待实机验证。

## 第 76 批 · 右键清屏后继续查找

从右键菜单打开查找，输入 Ubuntu 命中，再右键清屏。GPUI 的 [清屏动作](../../../apps/gpui/src/session/terminal/actions.rs)原先销毁整个查找状态，现在和切换屏幕共用选区与命中坐标清理，保留查询与匹配选项，复用现有刷新计时。窗口测试 clear_screen_keeps_query_and_reindexes_the_retained_prompt 验证两次命中清屏后仅余提示符一处，行号回到 0。

Chrome 实拍发现 Tauri 清屏后仍显示 1/1，错误高亮了提示符。仅清理装饰并重新搜索也能复现。xterm 的行缓存依赖光标移动、换行或尺寸变化，clear 没有触发失效。[清屏](../../../apps/tauri/src/renderer/components/terminal-view-actions.ts)现在通过[当前终端的输出处理器](../../../apps/tauri/src/renderer/components/terminal-lifecycle-output.ts)释放旧搜索订阅和插件，再绑定新插件并重查。桌面和 Docker Web 共用 renderer。

[双端四种外观](../region-previews/index.html?client=compare&q=workspace-find-clear)保留 Ubuntu 并显示无匹配。Metal 通过菜单操作检查正文焦点和未命中状态，Chrome 截图后再查 demo 验证结果订阅仍有效。未实测 WebKitGTK 和 Docker 部署。
