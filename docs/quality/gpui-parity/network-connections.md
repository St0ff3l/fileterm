# 6.04 网络连接详情

基准为 `origin/main` 的 `321d4f8f`。Tauri 以下路径相对 `apps/tauri/src/renderer/features`，GPUI 相对 `apps/gpui/src/session/sidebar`。

## 两个入口和两层表格

- `system/system-sidebar.tsx` 经 `system-sidebar-shell.tsx`、`layout/app-main-workspace.tsx` 到 `workspace/workspace-stage.tsx`。GPUI 在 `network.rs` 的速率区和历史图点击或按回车、空格，进入 `inspector/mod.rs`。会话未连通或监控被遮挡时，网络和进程两组入口不响应激活。进程详情按钮及具体行补上键盘激活。
- `system/network-connections-workspace.tsx` 对应 `inspector/sockets.rs`。默认仅监听，按端口升序。筛选覆盖进程、PID、协议、两端地址和端口，缺失 PID、进程不以占位符匹配。排序菜单先列端口、进程，再按表头次序列剩余项。下拉选择恢复升序，点击表头可反向。窄窗口在 640、320、200 逻辑像素附近换行。
- `system/network-connections-model.ts` 按协议、端口和本地地址族关联监听端口，通配符 * 接受两族。非监听行只和自身关联。默认选筛选结果中的第一条，排序并不改变该选择。选中端口在下表展示远端 IP、端口、状态、上传和下载。双方流量分别计算，缺失值显示破折号。旧内核按已确认字节统计时追加提示。已补齐 netstat 安装说明、结果截断文案和错误翻译。
- `system/network-socket-table.tsx` 对应 `inspector/grid.rs` 和 `apps/gpui/src/scroll.rs`。修复点下表记录触发背景清空的问题。点击表体空白取消，上表 PID 或端口按钮可重新选中。按 24 逻辑像素行高吸附，进程首次定位预留前两行。常规文本单元格支持拖选，按文字实际宽度决定是否展示悬浮提示。遮罩地址仍走专门组件。远端地址中的数字按大小比较，避免 .10 排在 .9 前。

## 采集与权限

原版离开页面时取消延迟任务，隐藏时推迟采集，手动刷新防重复，报错后等显式重试。GPUI 按会话、代次、权限、用户及请求序号核验返回结果。切换权限时主动清除上一权限的数据，防止旧特权结果继续显示。刷新按钮显示加载环。权限入口显示实际 sudo 用户，普通用户经 `request_network_root` 进入提权对话框，取消后仍在连接页。未执行提权或修改远端。

## 证据与剩余差异

[双端预览](../region-previews/index.html?client=compare&q=sockets-)使用同一份合成数据，包含监听与连接详情、遮罩、netstat、缺失采集工具、平台不支持、读取失败、加载、断线和窄窗口。四种外观各九组，截取时间不同。

`inspector/sockets/tests.rs` 覆盖通配地址、流量未知、重复请求、失败保留快照、手动重试、旧权限结果、取消提权、点击下表、点击表体空白及重选。另有数字地址排序、列宽记忆和半行吸附阈值测试。

仍待核对表格外空白取消、跨单元格选择、复制和焦点恢复、超大列表虚拟化、滚动条末行裁切、不同区域设置的时间与排序、隐藏窗口暂停和真实 SSH 权限往返。GPUI 的表格底边尚未像 CSS 一样取整到完整行，字体、选中行背景与悬浮提示位置仍有差异。三端实机未验。
