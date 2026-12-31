# 桌面 UI 本地预览

以下命令在用户打开的项目目录运行；这里的目标目录不代表需要创建 worktree。

## GPUI 迁移分支

在 `apps/gpui` 目录执行 `cargo run --locked` 启动 `apps/gpui/target/debug/fileterm-gpui`。核对进程完整路径、工作目录、启动日志与窗口标题 `FileTerm GPUI v<版本>`。此入口不启动 Vite。开发预览可用环境变量 `FILETERM_DATA_DIR` 指定独立的绝对路径，便携模式除外。未经确认不要操作已安装版本。

在 Windows 图形会话中执行 `cargo test --locked native_frames -- --ignored --nocapture`，用隔离数据渲染首页、连接列表、编辑器和已连接的 SSH 工作区。测试还会切换协议与连接对象，打开命令历史和选项，收起文件面板，并检查选中区域的颜色。图片保存在 `apps/gpui/target/frames/`。其中 `session.png` 和 `session-light.png` 使用 `src/session/fixture.json` 里的虚构主机、目录、资源指标和终端输出，不会连接外部服务器。

普通 `cargo test --locked` 使用测试窗口。另在 Windows 上执行 `cargo test --locked local_pty_roundtrip -- --ignored --nocapture` 可通过应用服务启动临时本地控制台，验证调整行列、写入、接收回显和退出清理。

## 原版发布回归

- `npm run dev -w @fileterm/tauri` 必须加载 `tauri.dev.conf.json`。配置中的 productName 为 `FileTerm Dev`、bundle ID 为 `com.fileterm.desktop.dev`，但 macOS 开发运行的是未打包可执行文件 `apps/tauri/src-tauri/target/debug/fileterm`，Dock/进程名称为小写 `fileterm`。数据与日志解析到普通安装版的 `com.fileterm.desktop` 目录；旧 `.dev` 数据目录不迁移、不读取；Windows portable 继续使用 exe 旁的配置目录。
- 验证桌面 UI 时，从目标项目目录启动或复用开发版，并核对启动日志、进程完整路径、工作目录、Vite 监听端口和界面版本。开发页面应来自当前 Vite 服务，不能把 `tauri://localhost` 的旧打包版当成当前源码预览。
- Computer Use 必须精确绑定已确认的开发进程/窗口，不用可能自动启动应用的名称或包 ID 查询做探测。`FileTerm Dev` / `com.fileterm.desktop.dev` 可能自动启动 `target/debug/bundle/macos/FileTerm Dev.app` 等旧打包产物；小写 `fileterm` 也可能被忽略大小写后匹配到 `/Applications/FileTerm.app`。工具无法绑定当前未打包进程时报告具体阻碍，停止桌面操作，不启动其他 `.app` 验证。清理旧打包产物时保留配置、日志和当前 `target/debug/fileterm` 可执行文件。
- 如果默认 dev 端口 `5188` 已被目标项目目录的 Vite 服务占用，可复用该服务运行 `npm run dev -w @fileterm/tauri -- --config '{"build":{"beforeDevCommand":null}}'`；这仍会加载开发版身份配置。否则不要猜窗口版本、改用安装版或结束可能保有远程会话的进程。
- 只有确认窗口由当前项目目录的开发进程启动后，才用 Computer Use 操作或截图验证；无法区分开发版与安装版时，先报告具体阻碍。
