# Alpha 12.6 并行 Attempt 上限验证记录

日期：2026-12-16

## 本轮改动

审计器现拒绝任何时刻超过两个并行 Attempt hold，与 Session 最多授权两个 Gateway 的边界一致；实验摘要记录 trace 中的最大并发数。`military-parallel` 仍须至少实际出现一次双 Attempt Zealot 准入才可 PASS。

## 实际验证

| 检查 | 结果 | 说明 |
|---|---|---|
| Python 工具与 trace 回归 | 46/46 通过 | `python-tests.log`，含三路并发拒绝与双路并发正例 |
| Rust core tests | BLOCKED | 环境缺少 Cargo/Rust |
| Rust demo | BLOCKED | 环境缺少 Cargo |
| Native host 编译 | BLOCKED | 环境缺少 Cargo |
| SC2 对局 | NOT RUN | 未启动游戏 |

整体验证仍为 **BLOCKED**。工具探测与源码 SHA-256 见 `validation/report.json`。Rust 和 SC2 原生行为仍未验证，Alpha 12.6 尚未验收。
