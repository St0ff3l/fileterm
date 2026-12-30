# FileTerm 控件清单

从仓库根目录运行 [control-inventory.mjs](../../apps/tauri/scripts/control-inventory.mjs)。脚本用 TypeScript 语法树扫描当前工作区 `apps/tauri/src/renderer` 下的 TSX，包含未提交的新文件。

| 命令                                                    | 用途                                                                               |
| ------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| `node apps/tauri/scripts/control-inventory.mjs`         | 查看制表符分隔的明细，依次为分类、文件与行列、标签、标识、内容摘要、声明尺寸       |
| `node apps/tauri/scripts/control-inventory.mjs --json`  | 按 `file`、`line`、`column`、`tag`、`kind`、`identity`、`label` 和 `size` 检索来源 |
| `node apps/tauri/scripts/control-inventory.mjs --write` | 新增、移动或迁移控件后刷新下方目录统计，保留手写说明                               |
| `node apps/tauri/scripts/control-inventory.mjs --check` | 运行内置分类自检并对比各目录分类数量，过期时以非零状态退出                         |

按控件类型或功能目录缩小范围。按钮优先查 `text` 和 `mixed`，输入框同时查封装和内部控件。以下命令在 Windows、macOS 和 Linux 均可使用。

```sh
node apps/tauri/scripts/control-inventory.mjs | rg '^(text|mixed)\s'
node apps/tauri/scripts/control-inventory.mjs | rg '^(input|search|number|textarea|field)\s'
node apps/tauri/scripts/control-inventory.mjs | rg '\t(Input|Textarea|input|textarea|select|DropdownSelect)\t'
node apps/tauri/scripts/control-inventory.mjs | rg 'server-management/|file-transfer/|path-bookmarks-button'
```

## 交互入口

| 入口               | 操作与边界                                                                 | 定位                                                                 |
| ------------------ | -------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| 管理器浮动操作栏   | 展开和收起、导入导出、新建项目或文件夹，分别查看图标与文字间距             | [连接][connections]、[命令][commands]、[密钥][keys]、[代理][proxies] |
| 服务器总览与检查器 | 全部连接、状态计数、标签下拉、卡片和列表、批量操作、连接、终端、编辑       | [总览][overview]、[详情操作][actions]                                |
| 拓扑画板           | 代理和跳板连接、添加连接、节点大小、显示内容、服务状态，保留选中与禁用状态 | [画板][topology]、[节点显示][nodes]                                  |
| 路径收藏           | 收藏当前目录、设为默认目录、移序和删除；名称与路径两行分别检查截断         | [路径收藏][bookmarks]                                                |
| 文件传输           | 同名处理、复制、两侧连接下拉、刷新、文件名过滤方式                         | [工作区][transfer]、[传输窗格][pane]                                 |
| 公共控件与弹窗     | 普通按钮、图标按钮、带加载占位的确定操作、菜单、分段与子标签               | [公共组件][common]、[稳定按钮内容][stable]                           |
| 搜索和路径         | 查找、筛选、路径编辑、前后缀图标、清除按钮、输入法组合态                   | [终端查找][find]、[文件窗格][file-bars]、[主机搜索][host-search]     |
| 数值与凭据         | 端口、空值、上下限、步进按钮、密码显隐与禁用                               | [服务状态][service]、[连接参数][ssh]、[密码框][secret]               |
| 多行及组合输入     | 备注换行、代码行号、滚动、只读、标签与候选项                               | [节点备注][memo]、[命令编辑][editor]、[标签输入][tags]               |

## 尺寸复核

`size` 保留 JSX 中显式的 `sizeVariant` 或组件 `size`，空值表示未显式声明。原生输入框的 `size` 表示字符数，故不作尺寸档位。结合[公共输入框样式][input-css]与[基础尺寸变量][tokens]检查渲染结果。

- 对齐同一行的按钮、下拉和输入框时，按可见外框测量高度。分开记录边框、内边距、文字、图标和焦点环。弹窗页脚、紧凑工具栏与各页面的选择器可能覆盖默认值。
- [Input 与 Textarea][inputs] 分别检查空白占位、真实中英文内容、焦点、错误和禁用状态。单行输入检查光标、选区和文字是否裁切。多行输入检查首末行、行距、换行和滚动。保留原生编辑行为。

## 按目录统计

每行明细代表一个 JSX 源码位置。组件调用与其内部控件分别计数，循环渲染的同一位置只计一次。每个位置仅归一类，例如带 `onClick` 的重命名框归入单行输入。`components` 覆盖组件目录，其余功能目录相对 `features/`。两表分别列出有匹配项的目录。统计不代表已在每个平台实测。

<!-- control-inventory -->

共 1178 个源码位置。

### 按钮、选择控件与其他操作

| 目录              | 公共文字 | 显式校准 | 图标或空白 | 直接文字 | 复合 | 选择控件 | 封装调用 | 其他点击 | 合计 |
| ----------------- | -------: | -------: | ---------: | -------: | ---: | -------: | -------: | -------: | ---: |
| components        |        4 |        8 |          5 |        0 |    3 |        5 |        5 |        6 |   36 |
| ai                |        0 |       12 |         10 |        0 |    1 |        5 |        7 |        1 |   36 |
| commands          |        0 |       19 |          5 |        0 |    2 |        5 |        5 |        2 |   38 |
| common            |        1 |        4 |          1 |        0 |    0 |        8 |        1 |        7 |   22 |
| connections       |        8 |       42 |          9 |        0 |    2 |       79 |       13 |        2 |  155 |
| file-transfer     |        1 |        1 |          1 |        0 |    0 |        2 |        3 |        0 |    8 |
| files             |        7 |       31 |         10 |        0 |    2 |        8 |       29 |       14 |  101 |
| host-tools        |        4 |        1 |          1 |        0 |    1 |        2 |        1 |        0 |   10 |
| layout            |        0 |        6 |          9 |        0 |    2 |        0 |       17 |        0 |   34 |
| proxies           |       10 |       11 |          8 |        0 |    3 |       10 |        5 |        2 |   49 |
| security          |        0 |        8 |          0 |        0 |    1 |        2 |        2 |        0 |   13 |
| serial            |        0 |       20 |          1 |        0 |    0 |        2 |        1 |        1 |   25 |
| server-management |       20 |       11 |          6 |        0 |    2 |       14 |        5 |        8 |   66 |
| settings          |        2 |       38 |         13 |        0 |    1 |       67 |       12 |        5 |  138 |
| ssh-keys          |        0 |        5 |          5 |        0 |    1 |        3 |        2 |        0 |   16 |
| svn               |       10 |        0 |          2 |        0 |    2 |        1 |        0 |        0 |   15 |
| system            |        2 |        5 |          2 |        0 |    5 |        4 |        8 |        6 |   32 |
| terminal          |        0 |        3 |          7 |        0 |    1 |        1 |        0 |        2 |   14 |
| transfers         |        0 |        7 |          1 |        0 |    0 |        2 |        2 |        0 |   12 |
| tunnels           |        0 |        5 |          1 |        0 |    0 |        3 |        1 |        2 |   12 |
| version-control   |       10 |        3 |         16 |        2 |    6 |        5 |        2 |        0 |   44 |
| workspace         |       10 |       31 |         12 |        0 |    8 |       12 |        8 |        3 |   84 |
| 合计              |       89 |      271 |        125 |        2 |   43 |      240 |      129 |       61 |  960 |

### 输入框与输入封装

| 目录              | 单行输入 | 搜索与过滤 | 数值输入 | 多行输入 | 输入封装 | 合计 |
| ----------------- | -------: | ---------: | -------: | -------: | -------: | ---: |
| components        |        3 |          1 |        0 |        2 |        1 |    7 |
| ai                |        1 |          1 |        0 |        1 |        0 |    3 |
| commands          |        4 |          1 |        0 |        1 |        4 |   10 |
| common            |        1 |          0 |        0 |        0 |        0 |    1 |
| connections       |       27 |          1 |       20 |        2 |        9 |   59 |
| file-transfer     |        0 |          0 |        0 |        0 |        2 |    2 |
| files             |        6 |          1 |        1 |        0 |        4 |   12 |
| host-tools        |        0 |          1 |        0 |        0 |        0 |    1 |
| layout            |        0 |          0 |        0 |        0 |        1 |    1 |
| proxies           |        5 |          2 |        2 |        0 |        0 |    9 |
| security          |        8 |          0 |        0 |        0 |        0 |    8 |
| serial            |        3 |          0 |        1 |        0 |        0 |    4 |
| server-management |        5 |          1 |        1 |        1 |        2 |   10 |
| settings          |       22 |          2 |        2 |        0 |       37 |   63 |
| ssh-keys          |        2 |          1 |        0 |        1 |        1 |    5 |
| svn               |        1 |          0 |        0 |        0 |        0 |    1 |
| system            |        0 |          2 |        0 |        0 |        0 |    2 |
| terminal          |        0 |          1 |        0 |        1 |        0 |    2 |
| tunnels           |        3 |          0 |        1 |        0 |        0 |    4 |
| version-control   |        1 |          2 |        0 |        1 |        1 |    5 |
| workspace         |        4 |          1 |        4 |        0 |        0 |    9 |
| 合计              |       96 |         18 |       32 |       10 |       62 |  218 |

<!-- control-inventory -->

## 分类与复核

| 类别                | 复核方法                                                                                                                       |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| `shared` 公共文字   | `Button`、`PanelActionButton` 的单项文字或表达式。确认运行时传入字符串或数字，切换加载态时文字位置稳定。                       |
| `aligned` 显式校准  | 内容中出现 `AlignedLabel`、`SidebarAlignedLabel`、`StableButtonLabel` 或 `StableButtonContent`。核对条件分支、备用文案和计数。 |
| `icon` 图标或空白   | 单个图标、无文字按钮。检查 SVG 轮廓、点击区和无障碍名称。                                                                      |
| `text` 直接文字     | 原生按钮、折叠标题或带交互角色的元素直接渲染文字或表达式。核实文字来源与原生语义。                                             |
| `mixed` 复合        | 图标加文字、多个子节点、嵌套标签、动态渲染。逐个区分单行文字、状态标记、卡片和多行内容。                                       |
| `control` 选择控件  | 原生 `select`、`DropdownSelect`、分段、单选、开关、标签输入和子标签等入口。切换选项、展开菜单并检查选中态。                    |
| `wrapper` 封装调用  | 名称以 Button 或 Toggle 结尾的组件及常用菜单、弹窗等封装。结合其定义中的真实按钮检查。                                         |
| `click` 其他点击    | 其余带 `onClick` 的原生元素，包括阻止事件冒泡的容器。先确认是否实际承担按钮操作。                                              |
| `input` 单行输入    | `Input` 和原生 `input` 的文本、密码、邮箱、电话、网址等，包括密码显隐分支。                                                    |
| `search` 搜索与过滤 | `type="search"` 以及根据类名、占位、角色、输入模式或值表达式推断的查找和过滤框。核对实际用途。                                 |
| `number` 数值输入   | `type="number"` 或 `inputMode="numeric"`、`"decimal"`。核对端口等外观为文本框的数值字段。                                      |
| `textarea` 多行输入 | 公共 `Textarea` 和原生 `textarea`。核对行数、最小高度与编辑区边界。                                                            |
| `field` 输入封装    | 路径栏、查找栏、行内重命名、颜色 HEX 文本、命令编辑等专用封装。对照各调用点的父布局与内部控件。                                |

排除显式隐藏项以及原生文件、颜色、滑块、复选和单选输入。`input` 的提交、重置、普通按钮及图片按钮保留在文字或图标分类。`SelectionControl` 仍按公共选择控件统计。动态 `type` 仅追踪字符串字面量和三元分支，无法静态确定的类型需人工复核。

静态扫描无法确定运行时文案、样式隐藏和实际字形，也无法展开属性透传、动态别名或第三方绘制的控件。新增封装时检查脚本中的控件集合和自检样例。即使汇总数量未变，也应检查本次修改的明细和截图。Windows 与 Linux 各测 100%、125%、150%，区分系统缩放、应用缩放与界面字号。另查 macOS 系统默认和 HarmonyOS Sans。按[开发版识别与预览](desktop-ui-preview.md)记录实际平台、引擎、像素密度和未覆盖项。

[connections]: ../../apps/tauri/src/renderer/features/connections/connection-manager-modal.tsx
[commands]: ../../apps/tauri/src/renderer/features/commands/command-manager-modal.tsx
[keys]: ../../apps/tauri/src/renderer/features/ssh-keys/ssh-key-manager-main.tsx
[proxies]: ../../apps/tauri/src/renderer/features/proxies/proxy-manager-page.tsx
[overview]: ../../apps/tauri/src/renderer/features/server-management/server-management-overview.tsx
[actions]: ../../apps/tauri/src/renderer/features/server-management/server-profile-actions.tsx
[topology]: ../../apps/tauri/src/renderer/features/server-management/server-topology-page.tsx
[nodes]: ../../apps/tauri/src/renderer/features/server-management/server-topology/node-display-settings.tsx
[bookmarks]: ../../apps/tauri/src/renderer/features/files/path-bookmarks-button.tsx
[transfer]: ../../apps/tauri/src/renderer/features/file-transfer/file-transfer-workspace.tsx
[pane]: ../../apps/tauri/src/renderer/features/file-transfer/transfer-pane.tsx
[common]: ../../apps/tauri/src/renderer/components/common
[stable]: ../../apps/tauri/src/renderer/features/common/stable-button-content.tsx
[find]: ../../apps/tauri/src/renderer/components/terminal-find-bar.tsx
[file-bars]: ../../apps/tauri/src/renderer/features/files/file-tables.tsx
[host-search]: ../../apps/tauri/src/renderer/features/host-tools/host-tools-content.tsx
[service]: ../../apps/tauri/src/renderer/features/server-management/server-topology/service-status-settings.tsx
[ssh]: ../../apps/tauri/src/renderer/features/connections/connection-ssh-general-section.tsx
[secret]: ../../apps/tauri/src/renderer/features/connections/connection-secret-field.tsx
[memo]: ../../apps/tauri/src/renderer/features/server-management/server-topology/node-memo.tsx
[editor]: ../../apps/tauri/src/renderer/features/commands/command-code-editor.tsx
[tags]: ../../apps/tauri/src/renderer/components/common/tag-input/tag-input.tsx
[inputs]: ../../apps/tauri/src/renderer/components/common/input/input.tsx
[input-css]: ../../apps/tauri/src/renderer/components/common/input/input.css
[tokens]: ../../apps/tauri/src/renderer/styles/tokens/foundations.css
