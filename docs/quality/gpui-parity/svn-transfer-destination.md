# SVN 检出与导出的目标路径

- [Tauri 仓库页](../../../apps/tauri/src/renderer/features/svn/svn-workspace.tsx)允许选择目录或输入目标，将非空的目标路径原样交给 SVN；检出针对当前目录，导出针对选中文件或当前目录。
- [GPUI 目标弹窗](../../../apps/gpui/src/session/version/view/repository/transfer.rs)的选择、取消、忙态、路径及修订号交由共享 SVN 服务处理。原实现提交时对目标调用 `trim()`，在 Unix 上可能把末尾带空格的路径改成另一个位置。现在只用去空白后的值判断输入是否为空，提交仍保留原文。
- [共享服务](../../../crates/fileterm-runtime/src/sessions/svn/client/paths.rs)校验绝对路径与现有目标，检出只接受不存在的路径或空目录，导出要求目标不存在；Windows 文件名限制仍由共享服务执行。Docker Web 不提供此桌面 SVN 能力。
- 本机 SVN 1.15.0 和临时仓库的[集成测试](../../../crates/fileterm-runtime/src/sessions/svn/client/tests.rs)覆盖实际检出和导出尾随空格的路径。请求构造另覆盖两种操作；尚未用原生文件选择器和三端真实环境验证。
- GPUI 请求定向测试通过，GPUI 全套 851 通过、1 失败、46 忽略：审批按钮位置断言相差 0.5px，单独复跑仍失败。Tauri 与共享运行时测试、renderer、类型、lint、格式、两端 Clippy 和 GPUI 构建通过。
