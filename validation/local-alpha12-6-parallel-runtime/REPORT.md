# Alpha 12.6 并行生产集成验证记录

日期：2026-12-16

## 本轮源码变更

- Session 对多个已授权 Gateway 规划并下发 Zealot attempt，受剩余 attempt 数、当前 ability、设施状态及共享矿物/瓦斯/人口余额约束。
- 共享账本为每个 `(task, attempt)` 单独保留资源。明确的 SDK 未调用只释放对应 hold；之后的唯一观察证据只结算对应 attempt。
- 设施丢失或候选单位归因不唯一时隔离对应 attempt 并保留预算。仍可独立结算其他 attempt。
- `protoss-military` 接入 trace v2；`tools/experiment.py --mode military-parallel` 会选择该原生宿主。独立审计器同时支持历史 v1 trace。
- 新增双 Gateway 同帧下发、逐 attempt 结算和单设施丢失隔离的 Rust 集成测试源码。

## 实际运行结果

| 检查 | 结果 | 证据 |
|---|---|---|
| Python 工具和 trace 回归 | 41/41 通过 | `python-tests.log` |
| Rust core tests | BLOCKED | 本环境找不到 Cargo；见 `validation/report.json` |
| Rust demo | BLOCKED | 本环境找不到 Cargo |
| Native host 编译 | BLOCKED | 本环境找不到 Cargo |
| SC2 对局 | NOT RUN | 未启动游戏 |

整体验证为 **BLOCKED**，不是 Rust 通过或游戏通过。`validation/report.json`
记录了实际工具探测、各检查状态和源码哈希。

## 验收边界

可授权的并行生产路径、attempt 级共享账本、trace 格式及 Python 审计已接通。
Rust 源码和新增 Rust 测试由于工具链缺失未能编译或执行；SC2 原生 ability
和命令行为也未验证。若多个 Gateway 在同一观察帧完成且新单位无法一对一
匹配，系统保留相关 holds 并隔离 attempt，不伪造成功归属。当前最多授权两个
Gateway，attempt 总数不超过任务 `count`，不会自动重试失败项。
