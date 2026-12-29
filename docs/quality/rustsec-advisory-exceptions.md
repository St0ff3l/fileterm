# 依赖审计与 RustSec 例外

复查日期为 2026-12-29。维护人为 FileTerm maintainers。

## 执行规则

[依赖审计工作流](../../.github/workflows/dependency-audit.yml) 由 PR 和 main 的 CI 调用，结果计入 `validate`。每周一 02:17 UTC 还会单独检查默认分支的锁文件，无需打包应用。

- npm 生产依赖从 Low 起阻断。含开发依赖的完整报告从 High 起阻断，保留 Low 和 Moderate 的输出。
- RustSec 扫描完整的 Cargo.lock，不忽略任何漏洞。漏洞、未列入基线的 unsound 通告、例外到期和扫描失败都阻断 CI。停止维护、撤回版本和已列入基线的 unsound 通告仍显示为警告。
- [检查脚本](../../scripts/check-rustsec.py) 按包名、精确版本和公告 ID 匹配。例外在到期日 UTC 零点失效，复查后应删除失效条目。若需续期，必须重新记录依赖链、可达性和移除条件。

## 当前例外

仅限 `heapless 0.7.17`，到期日为 2027-01-29 UTC。以下九条均保留告警。

| 通告              | 涉及的操作             |
| ----------------- | ---------------------- |
| RUSTSEC-2026-0574 | FindMutView 修改后弹出 |
| RUSTSEC-2026-0575 | Spsc 队列读取          |
| RUSTSEC-2026-0576 | IndexMap 截断          |
| RUSTSEC-2026-0577 | 元素析构时发生 panic   |
| RUSTSEC-2026-0578 | SortedLinkedList 清零  |
| RUSTSEC-2026-0579 | 满容量 Deque 转换      |
| RUSTSEC-2026-0580 | Treiber 栈并发访问     |
| RUSTSEC-2026-0581 | Deque 连续化           |
| RUSTSEC-2026-0582 | 超大 IndexMap 插入     |

依赖链为 `ironrdp-connector → sspi → winscard → iso7816 → heapless`。当前 `iso7816 0.1.4` 要求 `heapless 0.7`，兼容更新未能切换到修复版。其智能卡报文处理中使用定长字节向量，未发现直接使用上述队列、映射、链表和栈。字节元素本身无自定义析构逻辑。仅核查了这条依赖链，未证明所有运行路径均不可达。

暂保留现有 RDP 兼容性。上游移除此依赖或支持 `heapless >= 0.9.4` 时，更新锁文件并删除对应例外。不得为新版本自动沿用旧例外。

## 已移除的例外

原有六条忽略项涉及 rsa、quick-xml 和 zip。复查时锁定版本分别为 0.10.0、0.41.0 和 9.2.2，关闭全部忽略项后无漏洞报告，已清空本地与 CI 的忽略列表。

## 本地复查

在仓库根目录执行以下命令。使用 Bash 的 pipefail 保留审计工具自身的失败状态。

```bash
set -o pipefail
npm audit --omit=dev --audit-level=low
npm audit --include=dev --audit-level=high
python3 tests/ci/check-rustsec.py
cargo audit --file apps/tauri/src-tauri/Cargo.lock --json | python3 scripts/check-rustsec.py
cargo tree --locked --manifest-path apps/tauri/src-tauri/Cargo.toml -i heapless@0.7.17
```
