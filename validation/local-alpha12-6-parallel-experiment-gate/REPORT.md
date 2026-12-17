# Alpha 12.6 并行实验覆盖门槛记录

日期：2026-12-16

## 本轮改动

`military-parallel` 实验只有在 trace 中至少一次 Zealot 准入时同时存在两个不同 Gateway 的 Attempt hold，才可报告 PASS。实验报告保留 `parallel_attempt_calls` 计数；仅有建造、Probe 或单 Gateway Zealot 调用时返回 BLOCKED。增加了真实并行 synthetic trace 与串行反例夹具。

## 实际验证

| 检查 | 结果 | 说明 |
|---|---|---|
| Python 工具与 trace 回归 | 45/45 通过 | `python-tests.log` |
| Rust core tests | BLOCKED | 环境缺少 Cargo/Rust |
| Rust demo | BLOCKED | 环境缺少 Cargo |
| Native host 编译 | BLOCKED | 环境缺少 Cargo |
| SC2 对局 | NOT RUN | 未启动游戏 |

整体验证仍为 **BLOCKED**。本机探测状态与源码 SHA-256 在 `validation/report.json`。该改动只加强实验覆盖门槛；Rust 源码和 SC2 原生行为仍需工具链及实机验证，Alpha 12.6 尚未验收。
