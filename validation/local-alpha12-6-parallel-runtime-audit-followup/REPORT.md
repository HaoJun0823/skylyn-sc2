# Alpha 12.6 并行生产审计强化记录

日期：2026-12-16

## 本轮改动

- v2 trace 审计器现在要求 `military-parallel` 中每条 Zealot 命令都使用 Attempt ID，并由对应的 attempt-keyed hold 见证。
- 其他命令携带 Attempt ID，或在并行模式下缺少 Attempt ID，都会被判为矛盾日志。
- 保留 Alpha 12.6 隔离规则：隔离 Attempt 留在候选图中阻止其他 Attempt 误领单位，但自身不能再被结算。

## 实际验证

| 检查 | 结果 | 说明 |
|---|---|---|
| Python 工具与 trace 回归 | 42/42 通过 | `python-tests.log` |
| Rust core tests | BLOCKED | 环境缺少 Cargo/Rust |
| Rust demo | BLOCKED | 环境缺少 Cargo |
| Native host 编译 | BLOCKED | 环境缺少 Cargo |
| SC2 对局 | NOT RUN | 未启动游戏 |

整体验证仍为 **BLOCKED**。工具探测、各项状态及源码 SHA-256 见 `validation/report.json`。并行生产 Rust 测试未编译执行，SC2 原生行为也未验证，因此 Alpha 12.6 尚未验收。
