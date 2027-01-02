# 连接管理器的文件选择、导入预览入口与导出

基准为 Tauri `origin/main` 的 `321d4f8f`。从[连接管理器](../../../apps/tauri/src/renderer/features/connections/connection-manager-modal.tsx)展开右下操作菜单，点击导入、导入文件夹或导出后菜单收起。GPUI 对应[操作菜单](../../../apps/gpui/src/manager/actions.rs)和[文件选择与导出](../../../apps/gpui/src/manager/exchange.rs)。命令、密钥和代理管理器不展示这三项。GPUI 在选择文件、生成计划、提交和导出期间阻止重复操作。

## 入口与分支

1. **导入连接 → 多选文件，导入文件夹 → 单选目录**。[工作区状态](../../../apps/tauri/src/renderer/hooks/use-app-shell-state.ts)传入 `files` 或 `folder`。[桌面桥](../../../apps/tauri/src/bridge/tauri-api.ts)经 [IPC](../../../apps/tauri/src-tauri/src/commands/tauri_ipc/core.rs) 到达[导入命令](../../../crates/fileterm-runtime/src/commands/import_commands.rs)。默认导入文件，其他来源报错。GPUI 用布尔值限制为两种来源。两边取消均不弹预览。GPUI 现将系统返回的空路径列表也视为取消，仍允许选择真正的空目录并进入空预览。
2. **选中路径 → 扫描 → 预览**。两边共用[导入服务](../../../crates/fileterm-runtime/src/services/connections.rs)的 `create_import_plan_from_paths`。扫描最多 500 个受支持的文件，递归深度最多 32。可显式选中符号链接，目录内跳过链接与点号开头的条目。支持大小写不敏感的 JSON、CONFIG、TXT 和名为 `config` 的文件。JSON 接受数组、含 profiles 数组的对象或单个对象，其他文件按 SSH 配置解析。通配 Host 不生成连接。超过 2 MiB、读失败或字段不合法的条目在预览中标为无效。目录遍历失败、JSON 语法错误或顶层为标量时整个请求失败。生成计划不保存新连接。GPUI 在独立管理器已关闭或锁屏时不打开预览，并回收未交付的计划。正常交付后由[预览对话框](../../../apps/gpui/src/manager/exchange/dialog.rs)管理计划和提交。
3. **导出连接 → 选择保存位置**。[主界面](../../../apps/tauri/src/renderer/features/layout/app-main-workspace.tsx)、[弹层](../../../apps/tauri/src/renderer/features/layout/app-modal-portals.tsx)和[独立窗口](../../../apps/tauri/src/renderer/features/layout/app-standalone-windows.tsx)都指定 `fileterm`。两端默认名均为 `fileterm-connections.fileterm.json`。共用 `export_bundle` 从[存储层](../../../crates/fileterm-runtime/src/services/profile_ops/healing.rs)读取完整连接库，含已保存的凭据。导出不受当前文件夹、查询或勾选限制。根对象含 `schemaVersion: 2`、`containsSecrets: true`、时间戳及全部 profiles。兼容格式和按连接拆成多个文件的后端命令在此菜单没有入口。正常写入和取消均无额外成功提示。
4. **读取或导出失败 → 来源窗口**。Tauri 在[应用错误处理](../../../apps/tauri/src/renderer/app/app-error-utils.ts)添加操作名。导出时弹层和独立窗口处理异常，主界面的导出回调仅处理成功。GPUI 原来只展示裸错误，独立窗口可能把错误留在主窗口。现在通过 `exchange_notice` 发送到发起窗口，使用现有诊断函数去掉内部错误前缀。地址遮罩开启时隐藏原始错误。文件已存在时只提示换名，不显示路径。窗口失效或锁屏后不回显，并释放忙碌状态。
5. **Docker Web** 通过 [Web 桥](../../../apps/tauri/src/bridge/web-api.ts)上传文件或下载 JSON，不经过原生选择器。本次没有修改 Tauri、Web 和共享服务。

## 保留差异与验证边界

- GPUI 保留明文凭据警告和明确确认。选择器返回后检查锁屏和窗口归属，异步等待连接库互斥锁并生成导出数据。原先生成后直接写盘，现在写盘前再检查一次，关闭来源窗口或锁屏会中止尚未开始的写入。已开始的系统写操作不会被强行取消。
- Tauri 使用原生保存对话框的覆盖确认与文件写入。GPUI 保留排他创建、Unix 权限上限 `0600` 及写入同步。共用的 `write_export` 未改动，[终端日志](../../../apps/gpui/src/session/terminal/actions.rs)和[远程桌面截图](../../../apps/gpui/src/session/desktop/screenshot.rs)继续使用调用方指定的路径。
- Tauri 的 rfd 导入标题为“选择连接配置或目录”，筛选 json、config、txt，导出筛选 json。GPUI 0.3 的 `PathPromptOptions` 不能指定文件类型或标题，Windows 和 Linux 将 prompt 用作确认按钮，macOS 不读取该字段。GPUI 从文档目录或用户目录开始保存，保留系统返回的文件名。缺少扩展名时，系统自动补全行为仍可能不同。三端原生选择器、目录授权、文件权限和实际覆盖提示均待实机验证。
- 用 Node.js 24.15.0 载入基准提交的 [i18n](../../../apps/tauri/src/renderer/i18n.ts) 和 `formatAppError`，对照中英文各四个错误样本。中文剥掉内部前缀。英文对含中文的 JSON 和写入错误会落入串口错误提示。GPUI 保留正确的导入或导出上下文，未复刻串口误报。Tauri 的错误翻译、窗口打开和 Web 桥现有 17 项测试通过，它们不覆盖真实文件选择器。
- [路径回归](../../../apps/gpui/src/manager/exchange/paths_tests.rs)使用隔离连接库和模拟系统选择器，覆盖取消、多选文件、嵌套目录、预览回收、错误与遮罩、关闭独立窗口、导出警告、内容、拒绝覆盖、等候连接库时锁屏。测试平台不保留传入的建议文件名，默认名按源码核对。本轮 6 项路径测试均通过。
- [导入预览对照](../region-previews/index.html?client=compare&q=connection-import)覆盖应用内预览。原生系统选择器和 GPUI 特有的明文警告不属于双端同一界面。

## 第 60 批补录测试

connection-manager-modal.tsx 的 onExportConnections 对应 manager/exchange.rs 的 export_connections → choose_export_path。paths_tests.rs 的 export_needs_confirmation_then_saves_one_bundle_without_replacing_it 覆盖取消明文确认、取消路径选择、成功写入与已有文件保护。路径框为模拟返回。
