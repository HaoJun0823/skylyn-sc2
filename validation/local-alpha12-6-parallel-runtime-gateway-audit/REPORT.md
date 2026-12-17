# Alpha 12.6 并行生产 Gateway 排他审计记录

日期：2026-12-16

## 本轮改动

- trace v2 审计器跨帧保存 Attempt 到 Gateway 的映射。
- 只要 Attempt hold 仍未通过 no-call 或观察对账释放，同一 Gateway 就不能承接另一条 Attempt；释放后的下一次准入可以复用该 Gateway。
- 保留模式约束：`military-parallel` 的 Zealot 命令必须绑定 Attempt ID 和对应的 Attempt hold。
- 新增跨帧复用 Gateway 的反例测试。

## 实际验证

| 检查 | 结果 | 说明 |
|---|---|---|
| Python 工具与 trace 回归 | 43/43 通过 | `python-tests.log` |
| Rust core tests | BLOCKED | 环境缺少 Cargo/Rust |
| Rust demo | BLOCKED | 环境缺少 Cargo |
| Native host 编译 | BLOCKED | 环境缺少 Cargo |
| SC2 对局 | NOT RUN | 未启动游戏 |

整体验证仍为 **BLOCKED**。探测结果、各检查状态和源码 SHA-256 在 `validation/report.json`。Rust 运行时与 SC2 原生行为仍未经验证，Alpha 12.6 尚未验收。
