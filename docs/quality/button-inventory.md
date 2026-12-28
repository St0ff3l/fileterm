# FileTerm 按钮清单

从仓库根目录运行 [button-inventory.mjs](../../apps/tauri/scripts/button-inventory.mjs)。脚本读取当前工作区 `apps/tauri/src/renderer` 下的 TSX，包含未提交的新文件。

| 命令                                                   | 用途                                                                           |
| ------------------------------------------------------ | ------------------------------------------------------------------------------ |
| `node apps/tauri/scripts/button-inventory.mjs`         | 查看全部明细，每行依次列出分类、文件与行列、标签、标识及内容摘要，以制表符分隔 |
| `node apps/tauri/scripts/button-inventory.mjs --json`  | 按 `file`、`line`、`column`、`tag`、`kind`、`identity` 和 `label` 检索原始位置 |
| `node apps/tauri/scripts/button-inventory.mjs --write` | 新增、移动或迁移按钮后刷新下方目录统计，保留手写说明                           |
| `node apps/tauri/scripts/button-inventory.mjs --check` | 对比各目录分类数量，过期时以非零状态退出                                       |

优先检查 `text` 和 `mixed`，并核对这次改动所在目录的全部入口。以下命令在 Windows、macOS 和 Linux 均可使用。

```sh
node apps/tauri/scripts/button-inventory.mjs | rg '^(text|mixed)\s'
node apps/tauri/scripts/button-inventory.mjs | rg 'server-management/|file-transfer/|path-bookmarks-button'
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

## 按目录统计

每行明细代表一个 JSX 源码位置。公共组件调用与其内部按钮分别计数，循环渲染的同一位置只计一次。`components` 覆盖组件目录，其余功能目录相对 `features/`。统计不代表已在每个平台实测。

<!-- button-inventory -->

| 目录              | 公共文字 | 显式校准 | 图标或空白 | 直接文字 | 复合 | 选择控件 | 封装调用 | 其他点击 | 合计 |
| ----------------- | -------: | -------: | ---------: | -------: | ---: | -------: | -------: | -------: | ---: |
| components        |        4 |        8 |          5 |        0 |    3 |        5 |        5 |        6 |   36 |
| ai                |        0 |       12 |         10 |        0 |    1 |        5 |        7 |        1 |   36 |
| commands          |        0 |       19 |          5 |        0 |    2 |        5 |        5 |        3 |   39 |
| common            |        1 |        4 |          1 |        0 |    0 |        8 |        1 |        6 |   21 |
| connections       |        8 |       42 |          9 |        0 |    2 |       79 |       13 |        3 |  156 |
| file-transfer     |        0 |        1 |          1 |        0 |    0 |        2 |        3 |        0 |    7 |
| files             |        7 |       30 |         10 |        0 |    2 |        8 |       29 |       14 |  100 |
| host-tools        |        4 |        1 |          1 |        0 |    1 |        2 |        1 |        0 |   10 |
| layout            |        0 |        6 |          9 |        0 |    2 |        0 |       17 |        0 |   34 |
| proxies           |       10 |       11 |          8 |        0 |    3 |       10 |        5 |        2 |   49 |
| security          |        0 |        8 |          0 |        0 |    1 |        2 |        2 |        0 |   13 |
| serial            |        0 |       20 |          1 |        0 |    0 |        2 |        1 |        1 |   25 |
| server-management |       20 |       11 |          6 |        0 |    2 |       14 |        5 |        8 |   66 |
| settings          |        2 |       37 |         12 |        0 |    1 |       68 |       12 |        5 |  137 |
| ssh-keys          |        0 |        5 |          5 |        0 |    1 |        3 |        2 |        1 |   17 |
| system            |        2 |        5 |          2 |        0 |    5 |        4 |        8 |        6 |   32 |
| terminal          |        0 |        3 |          7 |        0 |    1 |        1 |        0 |        2 |   14 |
| transfers         |        0 |        7 |          1 |        0 |    0 |        2 |        2 |        0 |   12 |
| tunnels           |        0 |        5 |          1 |        0 |    0 |        3 |        1 |        2 |   12 |
| workspace         |       10 |       30 |         12 |        0 |    8 |       12 |        8 |        3 |   83 |
| 合计              |       68 |      265 |        106 |        0 |   35 |      235 |      127 |       63 |  899 |

<!-- button-inventory -->

## 分类与复核

| 类别               | 复核方法                                                                                                                       |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------ |
| `shared` 公共文字  | `Button`、`PanelActionButton` 的单项文字或表达式。确认运行时传入字符串或数字，切换加载态时文字位置稳定。                       |
| `aligned` 显式校准 | 内容中出现 `AlignedLabel`、`SidebarAlignedLabel`、`StableButtonLabel` 或 `StableButtonContent`。核对条件分支、备用文案和计数。 |
| `icon` 图标或空白  | 单个图标、无文字按钮。检查 SVG 轮廓、点击区和无障碍名称。                                                                      |
| `text` 直接文字    | 原生按钮、折叠标题或带交互角色的元素直接渲染文字或表达式。核实文字来源与原生语义。                                             |
| `mixed` 复合       | 图标加文字、多个子节点、嵌套标签、动态渲染。逐个区分单行文字、状态标记、卡片和多行内容。                                       |
| `control` 选择控件 | 下拉、分段、单选、开关和子标签等入口。切换选项、展开菜单并检查选中态。                                                         |
| `wrapper` 封装调用 | 名称以 Button 或 Toggle 结尾的组件及常用菜单、弹窗等封装。结合其定义中的真实按钮检查。                                         |
| `click` 其他点击   | 其余带 `onClick` 的原生元素，包括阻止事件冒泡的容器。先确认是否实际承担按钮操作。                                              |

静态扫描无法确定运行时文案和实际字形，也无法展开属性透传、动态别名或第三方绘制的控件。新增包装组件时检查脚本中的控件集合。即使汇总数量未变，也应检查本次修改的明细和截图。Windows 与 Linux 各测 100%、125%、150%，区分系统缩放、应用缩放与界面字号。另查 macOS 系统默认和 HarmonyOS Sans。按[开发版识别与预览](desktop-ui-preview.md)记录实际平台、引擎、像素密度和未覆盖项。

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
