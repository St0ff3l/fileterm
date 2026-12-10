# FileTerm 发布流水线提速

beta24 的 Docker 发布在 x86 runner 上用 QEMU 编译 ARM64 Rust，单步约 84 分钟。同一次发布中的 ARM64 原生编译约 3 分钟。PR 期间，Linux 安装检查的软件源故障还导致了多轮全量 CI。

- 用 AMD64 和 ARM64 原生 runner 并行构建和测试 Docker 镜像。测试通过后，按摘要合并并发布到 Docker Hub 和 GHCR，保留版本标签、滚动频道规则及 GitHub Release 的发布门禁。
- 让 PR 和 Release 复用同一套 Ubuntu 22.04 和 Debian 11 安装检查。临时软件源故障会切换备用源。仓库内分支第一次运行仍遇到临时 APT 故障时，自动在原提交上重跑对应的 Linux 任务一次。安装检查重用原生包。
- 用两个本地镜像仓库验证多架构索引和标签，用 PR CI 验证 Linux 安装行为。下一次正常发版记录 tag 到 GitHub Release 的耗时。
