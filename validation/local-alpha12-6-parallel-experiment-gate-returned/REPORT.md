# Alpha 12.6 并行下发实验门槛记录

日期：2026-12-16

## 本轮改动

实验门槛要求并行覆盖来自 SDK 返回成功的 Zealot 调用，并且 Attempt 命令的见证游标必须紧跟本 Attempt 的 reservation 事件。这样只有调度了两个 Attempt、但第二条 SDK 命令实际未调用的日志，不能再被计为并行成功覆盖。审计器仍报告同时持有的最大 Attempt 数，并限制为两个。

## 实际验证

| 检查 | 结果 | 说明 |
|---|---|---|
| Python 工具与 trace 回归 | 48/48 通过 | `python-tests.log`，覆盖 reservation 顺序、双路 SDK 返回、失败下发与并发上限 |
| Rust core tests | BLOCKED | 环境缺少 Cargo/Rust |
| Rust demo | BLOCKED | 环境缺少 Cargo |
| Native host 编译 | BLOCKED | 环境缺少 Cargo |
| SC2 对局 | NOT RUN | 未启动游戏 |

整体验证仍为 **BLOCKED**。探测状态与源码 SHA-256 见 `validation/report.json`。Rust 实现与原生对局未经验证，Alpha 12.6 尚未验收。
