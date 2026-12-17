# SkyLyn Alpha 12.6 / Alpha 13 距离报告

日期：2026-12-16

## 本轮交付与验证

路线图已更新，列明 Alpha 12.6 验收门槛与 Alpha 13 的缺口。

| 检查 | 结果 |
|---|---|
| Python 工具与 trace 回归 | 48/48 通过 |
| Rust core tests | BLOCKED：缺少 Cargo/Rust |
| Rust demo | BLOCKED：缺少 Cargo |
| Native host 编译 | BLOCKED：缺少 Cargo |
| SC2 对局 | NOT RUN |

详细机器报告、原始日志和源码 SHA-256 位于 `validation/report.json` 及同目录日志中。

## 距离 Alpha 13

历史里程碑将 Alpha 13 定义为“主动军事行动与战斗 Actor 自治”。目前还不能把 12.6 算作已跨过：多 Gateway 运行时、逐 Attempt 预算、故障隔离、动态人口入口和并行 trace 已接入源码；但 Rust 编译/测试没有运行，SC2 也没有证明双 Gateway 并发、共享人口准入及单 Gateway 丢失隔离。

`combat::Defense` 已提供每个已授权 Zealot 独立的局部 Move/Attack/Hold 意图，这是 Actor 自治的防守基础；它仍受固定基地与防守半径约束。Alpha 13 的主动任务目标、敌方目标区域、出击/召回/终止生命周期和对应的 native/trace 验收尚未实现。

因此当前距离是：先完成并验收整个 Alpha 12.6（工具链编译测试 + 原生双 Gateway/故障场景），再实现 Alpha 13 的主动军事任务层。它不是只差最后一项小修复；Actor 局部决策有基础，但 Alpha 13 的主动行动目标尚未开始交付。
