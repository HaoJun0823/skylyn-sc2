# Alpha 12.6 并行生产后续修复记录

日期：2026-12-16

## 本轮源码修复

并行候选归因的完整图会继续包含所有未结算的 Attempt。隔离状态的 Attempt 仍会阻挡其他 Attempt 抢占同一候选单位，但现在不能在后续观察中从隔离状态转成成功结算。新增 Rust 回归测试覆盖这两个约束。

## 实际验证

| 检查 | 结果 | 说明 |
|---|---|---|
| Python 工具与 trace 回归 | 41/41 通过 | `python-tests.log` |
| Rust core tests | BLOCKED | 未找到 Cargo/Rust；新 Rust 回归测试未执行 |
| Rust demo | BLOCKED | 未找到 Cargo |
| Native host 编译 | BLOCKED | 未找到 Cargo |
| SC2 对局 | NOT RUN | 未启动游戏 |

整体状态仍为 **BLOCKED**。完整探测结果与源码 SHA-256 在 `validation/report.json`；Rust 改动还没有编译验证，因此 Alpha 12.6 尚未完成验收。
