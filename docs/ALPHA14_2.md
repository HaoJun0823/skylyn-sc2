# Alpha 14.2 · Strategic Advisory Layer（只读 L1 战略建议，Core 源码预览）

基线 Alpha 14.1，冻结 SkyLyn v1.0 规范不变。研究问题：在多个
已授权 task/Team、保守单 Actor 调拨协议以及排他 claim 约束下，
能否将全局战略建议与实际资源承诺、Actor 决策和指令授权隔离，
并独立复算建议、排序、弃权与后续显式批准的匹配证据？

## 1. 显式启用与证据边界

Session::enable_advisory_fleet(teams, entries, separation) 原子复用
14.1 adaptive 安装。旧 fixed Fleet、adaptive Fleet、portfolio/
handoff 模式均不自动获得建议；原原生模式不变。新模块
src/advisory.rs 不持有 Session 可变引用、CommandSink、SDK
handle、grant ID 生成器或订单提交入口。

每个 accepted StepReport 的 advisory 字段，在全部 L2 分派、
L3/L4 dispatch、全局 claim reconciliation 完成后，由已生成的
portfolio audit、当帧 Combat Observation、真实 operation 历史
settled 检查一次产生。建议只描述**本报告边界**，不改变本帧或
后续调用、任务 phase、member、quota、lease、grant、预算或
任务 priority。不为未来兵力作承诺。不对拒绝/重复帧另发建议。
旧模式字段为 None。建议不是新 task、SC2 intent 或任何 permit。
即使外部操作者使用建议，仍须单独构造有 ID 的 h::Grant，通过
原 request_fleet_transfer 的当前状态再验证。建议不是自动签发，
而且不取代 14.1 两次新鲜 Idle、同帧整组事务或过期边界。

## 2. 输入与任务诊断

每 task 包括 task/team 标识、当前 active claim 数、等待任务的
fresh_ready、shortage、launch_slack、home_contacts、
objective_contacts、reason、donor_options、review_return。
终态或已启动任务也报告观察计数，但 fresh_ready/shortage 为 0。

fresh_ready 只计已登记本 Team、当前 pre-dispatch Guard、live
grant、非 retired、无 pre/post claim、可观察位置在任务 home、
Idle 且 Move 可用、从未 consumed 且无 lease 的 Actor。
用 post-commit membership 和 consumed/claims 避免把同帧已用/
no-call 释放者误计为新鲜兵力。已经获 handoff 的 Actor 不作
fresh_ready；有 Pending grant 时采用下面的保守弃权。
shortage = max(0, required_members - fresh_ready)（仅 Waiting）。
launch_slack = max(0, launch_deadline - frame)，仅表示帧索引
差值，不表示秒数或保证未来 accepted observation 的频率。

风险代理：从当帧 adapter 提供的 enemy map 取 visible、ground、
targetable 为真者（按 tag 升序），只记录 tag 与位置。不推断
实际武器、伤害、敌方意图、己方损失概率或不可见单位。对每 task
算其 home / objective 圆内可见地面接触数（含边界）。最多保存
128 条投影；记录 observed_contacts 总数及 contacts_complete，
若超过上限，则所有建议与 return review 都弃权，已报告接触数
仅为部分观察的下界。零接触只表示该投影没有已观察到接触，不
意味着安全。原生 adapter 尚未实现，不能认证这些观察或其完整性。

## 3. 可解释的建议与弃权

本版只建议一枚额度随一个已归队 Actor 迁移，严格复用 14.1
能力，不设计多源抢占、自动扩编、跨 Team 循环任期。

等待任务依固定顺序检查（reason 为首个匹配原因）：

| 原因 | 条件 |
|---|---|
| not_waiting | 已启动或终态，无增援建议 |
| higher_priority | 原 L2 同 Team 更高优先级阻塞 |
| internal_conflict | 没有可复算的 Insufficient 分派 |
| no_shortage / multi_shortage | 缺口不是恰好一个 |
| deadline | 建议 expiry 距当前帧不超过两新鲜样本所需的最小帧差 |
| grant_limit | 历史 grant 记录达 32 条 |
| transfer_busy | 原跨 Team 单槽 Pending/同边界签发或取消/撤权规则禁止 |
| target_pending | 目标存在其他 Pending handoff（即使仍在等待） |
| contact_limit | 观察投影超限 |
| home_contact | 目标 home 圆内已有可见地面接触 |
| quota_limit | 目标实时额度已达 8 |
| no_donor | 当前没有合格且已 settled 的调出成员 |
| candidate | 至少一个满足全部已知约束的候选 |

expiry = min(launch_deadline, saturating(frame + 8))；
必须 expiry - frame > 2，保证在连续帧索引的理想情况下有
两次未来新鲜观察，但不是等待耗时预测或调拨成功保证。

调出候选必须同样满足 Guard/Idle/Move 可用/live grant/无
claim/在双方 home；源 epoch=1，与首次 consumed 和当前
Team 一致；从未申请过任何 handoff；原操作 Finished、Released
且历史 attempt/effect 满足 h::settled；源 Team 全部任务已在
当前 accepted 报告中 terminal；其当前额度 >0，源 home 也无
观察接触；两 Team 不同。任何源不符就不进入候选。不会为了
建议而自动请求返回或取消仍有效的 donor task。实际请求仍
由 14.1 独立协议判断；未来观察变化可以导致弃权、拒绝、
取消、失效、等待或 no-call，建议不能保证成功。

候选以 (task.priority, launch_slack, objective_contacts,
target_task_id, actor_tag, source_task_id) 升序排序，输出全
局唯一首选与 alternatives 总数，以及各 task 的 donor_options。
这是一条可解释的词典序 heuristic，不是最优收益或概率模型；
优先级与紧迫度先于已观察目标接触数，最后以 ID 稳定决胜。
目标 objective 接触数仅排序代理，不直接授权攻击或改变
任务目标。每候选即时观测可使一名缺口补齐、至少需两新鲜样本、
额度移动 1；不测量真实路径或资源价值，也未估算风险金额。

另有只读 review_return 布尔提示：Advancing 或 Engaging、仍有
active claim、投影完整、home 内无观察接触且 objective_contacts
大于 active 数。提示操作者复核返程政策，并非证明失利、真正
撤退时机或安全路线。提示本身不请求 return，不写入 op.recall，
不决定移动/攻击，也不会因建议改变任务 phase。

## 4. 独立 trace schema 5 和验证门槛

trace::advisory_step_line(seq, &report) → SKYLYN_ADVISORY schema 5，
在 schema 4 原始任务、grant、lease、claim、effect、quota、
membership、board 和调用记录之外新增 advisory 对象：
frame/observed_contacts/contacts_complete/contacts=[tag,pos]、
tasks、alternatives、hint。旧 schema 1–4、native v1–v7 保留，
旧 adaptive trace 入口不混发 advisory 报告。新 scope 无原生
协议变更。

tools/advisory_evidence.py 使用既有独立 replay 先验证真正记录
在案的 L2 分派、跨 Team 事务、历史交接与 endpoint board，再
从已验证的 post-state、当前观察投影及当前 effect 重算所有
reason、观察计数、缺口、返回复核提示、候选排序、唯一 hint，
拒绝额外字段、错误数值、伪造 actor/epoch/expiry/排名、漏发
建议或抢先发建议。不能验证 adapter 是否漏报、篡改联系人或
实际物理接触；不是完整 native trace 或对抗性证据认证。

- --require-advice：要求至少一个符合策略的增援 hint。
- --require-adoption：至少一个**上一 accepted 报告**的 hint 与
  新显式 grant 的 actor/from/to/expected_epoch/expires 完全
  匹配，之后该 grant Consumed，且其 target epoch-2 有
  SDK-returned 调用。审批仍独立且保留 grant ID；其他合法
  但不同的外部 grant 不被拒绝，只是不计匹配证据。只有 hint、
  待审核、已批准未提交、no-call、合法不匹配的调拨，均不能
  通过 adoption 门槛；这不是因果证明，也不证明 SDK 接受。

合成匹配对照：相同 5 帧候选观察和 task 决策，9 帧已有可行
建议；未批准组在 10/11 帧继续建议，11 帧目标 Waiting、quota
不变；明确批准组经过两次新鲜 Idle，11 帧目标 Advancing，
quota 随 actor 迁移并产生 epoch-2 returned call。此为人造
输入的能力与权限分离例子，不是实际运行、更不是建议优化
表现/决策精度的统计评价。

## 5. 复现与证据

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
# 具备 Rust/Cargo 后：
cargo test --offline --test military_session advisory_trace_export -- --nocapture > advisory-rust.log
python tools/advisory_evidence.py advisory-rust.log --require-adoption
```

本轮 Python 300 项 tests PASS（39 项新增），冻结规范 8 SHA-256
一致；新增 Rust Session/fixture 测试定义 9 项未执行，包括有
无 advisory 模式在未审批的同输入下 calls、portfolio、effects
相等的对照。真实 Rust/Cargo 不可用，Core tests/demo/native
compile BLOCKED，CI Rust→Python bridge NOT_RUN，Fleet native
adapter NOT_IMPLEMENTED，SC2 NOT_RUN。原始证据见
validation/alpha14-2-advisory，历史日志不修改。
C0 草案、C1 UNTESTED、C2 BLOCKED、E1/E2 UNTESTED。

## 6. 下一步研究

先解锁真实 Rust 编译、fixture 桥接、固定 SDK revision 与
旧实机回归；再实现 scope-safe Fleet NativeSink。若核心通过，
设计多期只读建议层的真实代价模型（已观察兵力/任务收益、订单
稳定性、等待与 CPU 预算）、带反馈的建议评估和更严格的成对
实验。保持授权层独立，不能用日志匹配或合成调用数替代真实
SC2 成功、胜率或架构性能结论。
