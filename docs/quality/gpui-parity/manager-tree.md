# 连接和命令管理器的树、过滤、排序与拖放

以 `origin/main` 的 `321d4f8f` 为基准。[连接管理器](../../../apps/tauri/src/renderer/features/connections/connection-manager-modal.tsx)调用[连接树](../../../apps/tauri/src/renderer/features/connections/connection-tree.ts)。[命令管理器](../../../apps/tauri/src/renderer/features/commands/command-manager-modal.tsx)在组件内构树，排序走[通用树模型](../../../apps/tauri/src/renderer/features/common/manager-sort-model.ts)。GPUI 由[管理器](../../../apps/gpui/src/manager.rs)选择连接库或命令库，两者共用[树与排序](../../../apps/gpui/src/manager/tree.rs)。

## 从分组到结果列表

| 入口                 | 对照结果                                                                                                                                                                                                                                                                                                                                                                                                |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 全部 → 分组 → 子分组 | 先列条目再列分组，缺少顺序时用合并后的索引乘 1000。同级按顺序值稳定排序。仅按有效的 `parentId` 挂载，缺失父组的条目留在根目录。侧栏按手动顺序递归显示全部分组，数量含所有后代条目，不计文件夹。选中组时，主列表从该组的直接子节点开始。                                                                                                                                                                 |
| 折叠组 → 搜索 → 清空 | 先去掉两端空白。空查询按展开集合逐层显示，非空查询递归进入折叠的子组，命中结果平铺后排序。文件夹只匹配名称。命令按名称、内容和说明拼接。搜索不改写展开状态，清空后恢复原层级。                                                                                                                                                                                                                          |
| 连接 → 跨字段短语    | GPUI 先前把协议和备注排在主机前面，端口排在标签后面，导致组合查询漏项。改为按名称、主机、端口、用户名、协议、备注、标签、[连接摘要](../../../apps/gpui/src/ui.rs)依次匹配。保留地址脱敏，屏蔽主机、登录名和仓库地址。串口摘要保留设备和波特率。                                                                                                                                                         |
| 名称 → 排序列 → 手动 | 对照[排序偏好](../../../apps/tauri/src/renderer/hooks/use-manager-sort.ts)与[列头](../../../apps/tauri/src/renderer/components/common/manager-sort-header/manager-sort-header.tsx)。手动顺序保留同级位置。按名称、主机或命令排序时，文件夹在前且维持原顺序，空字段升降序都在尾部。按类型排序时，文件夹也参与比较。IP 各段按数值排序。同一库的排序偏好在主窗口与独立窗口间同步，各自保留查询与编辑草稿。 |

[连接搜索](../region-previews/index.html?client=compare&q=manage-connection-search)使用 `server.example 22 deploy`，覆盖主机、端口、用户名三个字段。[命令搜索](../region-previews/index.html?client=compare&q=manage-command-search)使用 `remote host`，命中折叠组内的命令说明。[连接展开](../region-previews/index.html?client=compare&q=manage-connection-expanded)使用[同一组合成数据](../../../apps/gpui/src/visual/manager_regions.json)。其中连接只有 `group` 而没有 `parentId`，所以展开后会显示空文件夹，连接仍在根目录。这组样本绕过存储层自愈。

## 从拖动到持久化

1. 原版[落点判定](../../../apps/tauri/src/renderer/features/common/manager-drag.ts)按文件夹行的上下四分之一插入，两个边界及中间区域属于移入分组。普通行上半部插到前面，正中及下半部插到后面。侧栏表示移入相应组，“全部”表示移到根目录。原版另有[指针拖放](../../../apps/tauri/src/renderer/hooks/use-pointer-sort-fallback.ts)，以释放时命中的元素计算落点。
2. [GPUI 行操作](../../../apps/gpui/src/manager/rows.rs)核对手动排序、锁屏和窗口归属。树拒绝拖到自身或后代、无效条目、循环父链和非有限值。之前管理器复用了[服务器列表](../../../apps/tauri/src/renderer/features/server-management/server-management-overview.tsx)先剔除拖动源再计算邻居的规则。现在两个管理器按原始兄弟列表取相邻顺序的中点，边缘加减 1000。移入分组取原末项加 1000，空组从 1000 开始。仅移到“全部”时先排除源再追加。服务器列表保持其独立算法。
3. 相邻顺序相等时，原版仍提交父组与顺序，GPUI 过去直接放弃。现允许该操作，即使顺序不变也能完成跨组移动。等值项的最终位置仍取决于原顺序。两端均不重排整组。
4. Tauri 从[工作区操作](../../../apps/tauri/src/renderer/hooks/use-workspace-data-ops.ts)调用桥接。GPUI 分别从[连接存储](../../../apps/gpui/src/store.rs)与[命令库](../../../apps/gpui/src/commands.rs)提交。共享[命令入口](../../../crates/fileterm-runtime/src/commands/profile_commands.rs)调用[存储服务](../../../crates/fileterm-runtime/src/services/profile_ops/folders.rs)后发送新快照。移动连接同时同步组名、父组与顺序，移动命令更新父组与顺序。

## 验证及边界

- 运行 Tauri 的 `connection-tree`、`manager-sort-model`、`manager-sort-preference`、`server-management-list` 和 `connection-profile-summary` 五组测试，15 项通过。另在 Node 中直接执行基准提交两个管理器的建树、过滤和拖放函数，使用合成数据拦截提交。两者相邻插入均得到 1500，移入同组得到 3000，移回根目录得到 2000。移动到自身、后代、缺失节点和非手动排序下均未提交。
- GPUI 的 `manager::tree::tests` 包含搜索、脱敏、组计数、列排序、非法落点、相邻移动和等值跨组移动。实际拖动手势与跨窗口结果需单独核实。
- 原版使用系统语言的 `Intl.Collator`，GPUI 以小写字符串、ASCII 数字段和 Unicode 码点比较。带音标的同形字、区域大小写、标点和中文排序仍可能不同。[原版摘要](../../../apps/tauri/src/renderer/app/connection-profile-summary.ts)的 SVN 地址在基准提交中未解码，工作区已提交的 `0e02c5af` 让两个前端都按显示值处理，测试覆盖含空格的地址。
