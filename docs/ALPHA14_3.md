# Alpha 14.3 · Feedback-Driven Strategy（Core 源码预览）

基线 Alpha 14.2，冻结 SkyLyn v1.0 规范不变。本研究切片关注两个问题：
如何减少 L1 候选短时摇摆，以及如何独立观察建议匹配外部批准之后的
事务、调用和世界效果，而不把相关性误当作因果或执行授权。

## 1. 架构与显式 opt-in

`Session::enable_feedback_fleet(teams, entries, separation)` 复用 14.2
advisory/adaptive 安装；固定 Fleet、14.1、14.2 等旧入口不会自动启用。
新增 `src/feedback.rs` 在 accepted report 完成原 L2 分派、quota/claim/
epoch 提交、L3/L4 dispatch 与 effect reconciliation 后运行。原始
`advisory` 字段不变；新字段 `feedback` 才是稳定发布视图。

流程：观察 → 原 Session 事务与行为 → 原 raw advice → 多报告趋势与
候选稳定器 → 只读 published hint → （外部独立批准） → 原 14.1
授权检查与事务 → 未来 accepted report 关联反馈。

feedback 仅写自己的诊断 memory，不持有 Session 可变引用、SDK
handle、CommandSink 或 grant ID 生成器，不修改预算/额度/队员/
phase/claim/permit，也不拒绝合法的非匹配外部批准。原始 hint 仍为
单报告诊断，不是发布层建议。既没有自动批准，也没有自动撤回任务。

## 2. 多帧诊断和稳定发布

每 accepted report 增加独立 tick；拒绝或重复 observation 不推进它。
仅当相邻两 accepted frame 索引差为 1–4 时算连续。首报告或更大
间隔清空稳定器，不能延续确认 streak，也不比较趋势。缺口差仅当
前后 task 都 Waiting；home/objective 接触差仅在前后投影均完整且
连续时计算，否则为 null。接触差是 14.2 同样的可见地面投影变化；
不等于风险、敌军总量、胜率或敌人意图。

按 14.2 原排序生成所有当前可用候选，再过滤 objective 接触增加
或处于失败冷却的目标；不覆盖原 raw 排序和诊断。身份由 Actor、
源/目标 Task、Team、epoch、min_new_samples 确定，忽略逐报告重新
计算的 expiry。发布实际采用当前候选的新 expiry；不复用旧 grant。

| 情形 | 处理 |
|---|---|
| 无候选或原建议不再合格 | 立即撤回；无替代则 abstain |
| 新候选首次成为首选 | confirming，不发布新候选 |
| 连续第二份首选一致 | confirmed / switched |
| 原建议仍合格、挑战者首次首选 | hold_incumbent，维持当前有效建议 |
| 原建议仍是首选 | retain，并刷新 expiry |
| 观察间隔过大 | 清空，重新确认 |
| raw return review 有效两份连续报告 | 稳定 review；失效立即清零 |

固定参数 CONFIRM_SAMPLES=2、MAX_FRAME_GAP=4、FAILURE_COOLDOWN_SAMPLES=2
是此次研究预览的人工 heuristic，不是已验证最优值或秒数。
未做训练、自适应拟合或收益优化。现有 4 task / 32 历史 grant /
候选资源上限约束 retained state；累计诊断计数使用饱和运算。

## 3. 建议结果账本与失败反馈

仅在新出现的 grant 与上一 accepted report 发布的稳定 hint 的
Actor/from/to/epoch/expiry 完全相符且 issued_frame 为上一报告
frame 时，登记 tracked record；并不表示可证明外部操作者的动机。
仅 raw 或未发布的 pending 候选即使获得合法批准，也不算稳定建议
匹配。历史未匹配批准不追溯归因。旧权限检查仍独立生效。

记录 grant 状态/结束帧、目标 phase、匹配的 epoch-2 SDK returned
及 no-call 数量、首次返回、首次关联观察效果、累计效果数以及首
个 terminal effect（排除 MovedCloser）。effect 必须来自消耗后的
同 Actor/Task 已返回调用历史，admitted_frame 严格早于观察 frame。
Returned 不是 native acceptance；terminal 也可为失败或观察丢失，
不是胜利、任务完成或 AI 因果证据。

当已匹配 grant 从 Pending 首次进入 Expired/Cancelled/Invalidated，
目标本次和下一 accepted report 内都不发布增援建议（两份报告，
不是两个秒或两次指令）；不改变真实 grant、任务或候选资格，
其他目标仍可被考虑。之后新候选重新经历两份报告确认。
已消费后的 no-call / 世界效果不触发这个 grant-failure 冷却。

## 4. 可复算的证据

新增 schema 6 日志 `SKYLYN_FEEDBACK `，独立 Python 回放沿用
schema 5–1 原验证并重建 raw 候选、趋势、稳定发布、匹配账本、
冷却和 effect 关联，拒绝伪造字段。不从 schema 6 降级出 schema 5。
`--require-stable` 要求至少一次稳定发布；
`--require-feedback` 要求同一匹配 grant 消耗、epoch-2 SDK returned
及后续 terminal effect。未批准、仅 raw 批准、returned-only 或
仅 MovedCloser 均不能通过该 gate。该 gate 只测记录证据链是否齐全，
不判断战略质量。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
cargo test --offline --test military_session feedback_trace_export -- --nocapture > feedback-rust.log
python tools/feedback_evidence.py feedback-rust.log --require-feedback
```

CI 增加 Rust trace → 独立 Python gate；本环境没有 Rust/Cargo，未
执行。333 项 Python 回归（33 项新增）通过、11 项新增 Rust 测试
定义未运行；合成夹具包括暂态/持续挑战、取消后 alternate 冷却、
接触上升撤回、拒绝帧、观察间隙、只返回未见效果，以及篡改记录。
参见 validation/alpha14-3-feedback 的实际记录。未运行真实 SC2，
Fleet native adapter 仍未实现。C0 草案、C1 UNTESTED、C2 BLOCKED、
E1/E2 UNTESTED，未提升符合性等级。

下一步：先取得 Rust 编译、跨语言 trace CI 和原生授权/观察桥接证据；
再预注册固定对照/稳定器消融、延迟与失败代价，验证统计意义和
策略效果；在实机验证之前不宣称闭环策略优化或胜率提升。
