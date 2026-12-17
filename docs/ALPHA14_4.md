# Alpha 14.4 · Strategic Evaluation（Core 源码预览）

基线 Alpha 14.3，冻结 SkyLyn v1.0 规范保持不变。研究问题：在完全
相同的已接受观察和真实授权历史上，如何分离 raw 排序、接触/冷却
过滤与稳定器造成的建议分歧，量化稳定性/覆盖率/确认延迟的权衡，
并跟踪实际额度变更及匹配建议后续的事务延迟？

## 1. 边界与安装

`Session::enable_evaluation_fleet(teams, entries, separation)` 是新
opt-in，复用原 feedback、advisory、adaptive 入口。原模式不自动
获得评估状态。新增 `src/evaluation.rs` 只持有有界测量状态，
接收已生成的 portfolio/advisory/feedback audit，不持有可变 Session、
CommandSink、SDK handle、grant ID 或控制通道。在 L2–L4 行为及
效果对账、L1 原建议发布之后，附加 `StepReport.evaluation`。
不修改任何 raw/stable 建议、授权申请、调拨资格、资源承诺、Actor
决策、任务状态或执行路径。不创建替代调拨，不根据统计自动学习。

## 2. 同观察三视图（描述性消融）

每 accepted report 同时观测：

- raw = Alpha 14.2 的首选候选；
- filtered = Alpha 14.3 风险代理增长/失败冷却过滤后的即时首选；
- stable = Alpha 14.3 实际稳定发布建议。

每个视图累积 published_samples（非空候选样本数），
adjacent_switches（两个非空不同身份），adjacent_entries（空→有），
adjacent_withdrawals（有→空）。身份比较忽略重算 expiry，其余字段
均参与比较。后三者仅计前后连续 accepted reports（1–4 frame 差）；
首报告或有 gap 不计转移，单份报告仍计 coverage。单独记录
continuous_pairs、gap_pairs，均不得把 gap 插值。采样基数 samples
为 accepted tick，拒绝/重复 observation 不进账。

raw_filtered_differences 计 raw 与 filtered 身份/空值不一致样本；
filtered_stable_differences 计 filtered 与 stable 不一致样本。两者
可同时成立，不能简单相加解释为真实策略损失。全部是同一实际观察
轨迹上的配对诊断，并非运行三个不同机器人。过滤依赖实际授权历史，
另一策略若获批准，观察轨迹可能改变，因此不能据此推断另一策略
带来的胜负、收益或执行结果。覆盖率可在离线报告中用
published_samples / samples；同时展示撤回与再进入，避免靠长期
弃权人为降低 switch 数却宣称质量改善。

## 3. 确认等待的完整/删失样本

沿用 14.3 两份连续报告确认，每个 pending report 开启一项尝试。
下一 accepted report 若身份确认/切换，则 completed+1，
累积 total_frame_delay 与 max_frame_delay；若观察连续但未确认，
interrupted+1；若观察间隔超限，则 gap_censored+1，不计算完成
延迟。报告末仍有 pending_since 则该尝试未完成（右删失）。
延迟是 frame 索引差而非秒数，不把中断/删失视为零延迟。
只对 completed 计算平均值；始终附上分母和其他尝试数量。
没有 pending 时跳过，不把 retain 算第二次完成。

## 4. 额度、任务缺口及实际提交

对每个 Team 保存初始固定 quota 和当前 post-commit quota。
分别累积 removed_slot_samples = Σ max(initial - current, 0)，
added_slot_samples = Σ max(current - initial, 0)。单位为额度槽·已接受
观察样本，提交报告即纳入，之后每份报告继续纳入，跨过缺帧不
插值。全局 transfers 计实际 rebalance 事务数（包括不匹配建议的
合法批准；no-call 不抹去已经提交的事务）。不从 grant 状态猜额度。

waiting_shortage_samples = Σ 同队各 task raw.shortage；非等待任务
为零。这是按任务累计的缺口代理，可能重复计算同一潜在兵力，
不是实际全队缺少多少独占单位。removed_slot_samples 也不是
真实机会成本：源任务已经 terminal，不能证明失去生产力、矿物、
伤害或原本能完成的替代任务。它是资源承诺变化的量化输入。
不构造任意加权 score，风险代理不能解释为概率。

## 5. 关联生命周期与延迟

仅基于 14.3 严格匹配账本，每个 grant 派生状态：

| stage | 已知证据 | 未完成阶段年龄 |
|---|---|---|
| pending | 已签发未结束 | frame - issued |
| grant_failed | cancelled/expired/invalidated | null |
| consumed_no_return | 已提交未记录 returned | frame - commit |
| returned_no_terminal | returned 但尚无非 MovedCloser 效果 | frame - first_return |
| terminal_observed | 后续关联 terminal-effect | null |

resolution_frames=ended-issued（若未结束则 null），
commit_to_return_frames=first_return-commit（仅 consumed 且 returned），
return_to_terminal_frames=first_terminal_effect.observed_frame-first_return。
这些阶段的未完成年龄表示截至该观察的证据缺失，不保证任务/Actor
实际仍可继续，也不是估计剩余时间。0 表示同索引发生，不是缺失；
null 不参与平均。取消/过期不是成功调拨；首 terminal effect 不是
任务完成、因果归因或 native acceptance。原 feedback 保留 effect kind、
returned/no-call、phase 以供解释。非匹配批准虽计入实际 quota/
transfer 指标，不进入 matched lifecycle，不能靠后填造“采纳成功”。

## 6. 证据、回归与限制

`SKYLYN_EVALUATION ` schema 7（Core portfolio schema，非 native
trace v7）：保留 schema 6 全部事实。 `trace::evaluation_step_line`
输出完整快照，旧反馈 exporter 拒绝带 evaluation 的报告；旧
Python schema 也拒绝附带该字段。独立 `tools/evaluation_evidence.py`
在原 schema 1–6 再验证之后复算计数、延迟、删失、额度和生命周期。
`--require-contrast` 要求至少一次相邻层的建议分歧；
`--require-lifecycle` 要求匹配同一已提交/returned/后续 terminal
effect 证据；它们不证明战略质量。任意伪造计数或阶段均 FAIL。
所有累计 Rust 计数饱和；state 只保存上一三视图、当前最多 4 Team
及计数，输出生命周期至多原 32 条历史 grant，无无界轨迹缓存。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
cargo test --offline --test military_session evaluation_trace_export -- --nocapture > evaluation-rust.log
python tools/evaluation_evidence.py evaluation-rust.log --require-contrast --require-lifecycle
```

合成测试通过 370 项（新增 37 项）；新增 7 项 Rust 测试定义未执行。
14.3 及旧证据原样保留，8 项冻结规范哈希一致。真实 Rust 工具链
缺失，native Fleet adapter 未实现，无真实 SC2 对局或效能数据。
不升级 C0 草案 / C1 UNTESTED / C2 BLOCKED / E1/E2 UNTESTED。
参见 validation/alpha14-4-evaluation；实验规划见
[STRATEGY_EVALUATION_PROTOCOL.md](STRATEGY_EVALUATION_PROTOCOL.md)。

