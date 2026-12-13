# macOS SSH 监控与首条命令

[Refs #456](https://github.com/St0ff3l/fileterm/issues/456)

- [x] 核对远端 Darwin 的平台识别与系统指标采集分支。原采集器按 Linux 读取 `/proc`，导致 macOS 的负载、CPU、内存、Swap、网卡和挂载卷数据缺失。
- [x] 用 macOS 27.2.1 的交互 `zsh` PTY 复现启动脚本只写入前 1,022 字节。在未闭合的引号里发送首条命令后，`zsh` 显示续行提示。
- [x] 通过现有 exec channel 采集 Darwin 指标。用相邻网卡采样的计数差和实际间隔计算速率，首个样本建立基准。`df` 的挂载点保留空格。
- [x] 将 Darwin 的启动脚本及家目录恢复行合计限制在 1,000 字节以内，继续上报工作目录、用户和命令开始标记。
- [x] Darwin 夹具覆盖指标格式、重复网卡行、计数重置和带空格的外接卷。本机 macOS 27.2.1 的 OpenSSH 会话通过指标采集、`zsh` 首条命令和工作目录上报回归。
- [x] 类型检查、Lint、Prettier、Renderer 442 项测试和 Tauri 全量测试通过。
- [x] 全目标、全特性 Clippy 通过。

反馈中的 Mac mini 和 GitHub Release 安装包仍待验证。

## APFS 空间显示复查

同一 APFS 容器的各个卷共享可用空间。`df` 对 `/` 的已用量只计系统卷，直接套用其占用率会低报整个容器的占用。采集器按 APFS 共享容量减去可用量得到已用量，再据此计算百分比。macOS 容量统一按十进制换算。 [Apple 的 APFS 空间共享说明](https://support.apple.com/en-mide/guide/mac-help/sysp560a2952/27/mac/27)

回归夹具覆盖共享容器中的系统卷与数据卷、单独的 APFS 外接卷和使用原生占用率的其他卷。本机采集的 APFS 容量与 `diskutil` 在显示精度上一致。全量 Tauri 测试及 Clippy 通过。
