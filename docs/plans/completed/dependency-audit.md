# 依赖审计与兼容升级

- 更新 React、虚拟列表及 npm 和 Cargo 锁文件中的受影响依赖，保留编辑器、RDP 和 Node 类型的现有版本线。
- 让 PR、main 和每周定时扫描共用审计规则，验证风险阈值、例外期限和新增通告的失败路径。
- 核对六个桌面目标的依赖树，执行仓库质量门禁并记录平台限制。

## 结果

- 更新 React 和 React DOM 至 19.3.1、TanStack React Virtual 至 3.15.5、Tokio 至 1.55.1、rustix 至 1.1.7。更新 cross-spawn、semver 和四个已撤回的 Rust 依赖版本。
- [共用审计](../../../.github/workflows/dependency-audit.yml) 由 CI 和每周定时任务执行。[例外记录](../../quality/rustsec-advisory-exceptions.md) 列出剩余的 heapless 警告和复查期限。原六项忽略已全部移除。
- 旧锁文件触发 npm 高危和 Rust unsound 阻断。新锁文件通过两类审计。验证了过期、新通告、版本变化和最终 validate 汇总失败路径。六个桌面目标完成依赖解析，尚未执行远端 CI。
