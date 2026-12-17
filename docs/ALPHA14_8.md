# Alpha 14.8 · Runtime Evidence Continuity

基线 Alpha 14.7。保留原生 callback 墙钟计时字段与所有 SkyLyn 冻结规范。
本版收紧 timing stream 完整性：相邻 `SKYLYN_RUNTIME_TIMING` 记录的
`iteration` 必须严格连续（后一条等于前一条加一）。中间缺失回调记录
会使审计 `FAIL`，避免把不完整日志误当成连续测量。首条记录仍允许从
任意非负 iteration 开始；重复 game frame 仍允许并单独计数，因为宿主
回调可能在游戏帧未推进时发生。

## Scope

- 检查 callback iteration 连续性、game frame 单调性及 interval/frame delta
  字段关系。
- 保留 callback elapsed/interval 的 median、p95、max。
- 将 timing stream 缺口与 game frame 零增量分开报告：前者是日志完整性
  失败，后者只是描述性观察。
- 不将墙钟时间解释为游戏时间，不推断暂停、SDK 接受或策略效果。

## Validation

新增两个 Python 测试：中间 callback 记录缺失必须失败；连续 callback
但 game frame 重复必须通过并计数。完整 Python 回归与冻结规范哈希检查
见 `validation/alpha14-8-runtime/`。

当前环境没有 Cargo/rustc，Rust 编译及 SC2 实机仍为 BLOCKED/NOT_RUN。
没有真实 timing stream，因此本版只验证审计器对合成输入的行为。
