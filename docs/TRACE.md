# Alpha 13.2 Trace v7（military-raid-coordination）

v7 增加 graph.policy/tick/frame/tiles/actors/opening/closing，
navigation.blocks 增加 peer_conflict 与 peer_timeout。独立检查当前
图窗口、闭格边、预约借/还重建、轮换、两段前瞻边与观察协调进展。
旧 v4/v5/v6 模式的字段不变。见 [ALPHA13_2.md](ALPHA13_2.md)。

---

# Alpha 13.1 Trace v6（military-raid-recovery）

v6 新增 navigation.policy/sites/move_orders/blocks 和每条调用的
recovery（其他调用为 null）。检查显式恢复授权、两跳端点几何、
停滞窗口、先前订单关联、额度、排除端点、NoSite 超时及观察进展。
普通 raid 依旧使用 v5，其他模式仍用 v4。详见 [ALPHA13_1.md](ALPHA13_1.md)。

---

# Alpha 13 Trace v5（仅 military-raid）

旧模式保持 v4；审计仍兼容 v1–v4。v5 step 新增 operation，
记录不可变 decision、phase/reason/outcome、五个里程碑（含 contact）、
成员身份与当前位置/订单；call 新增 phase/point/target，非战斗命令
为 null。v5 校验任务阶段、成员权限、局部移动几何、接敌关联和
观察归队，实验额外要求每名成员的往返 Move 观察进展。
详见 [ALPHA13.md](ALPHA13.md)。不声明宿主接受或因果归因。

---

# Alpha 12.7 Trace v4

当前 emitter 输出 v4，独立 audit 支持 v1–v4。v3 冻结历史说明与
夹具见下文；v4 新增字段及验收区别见 [ALPHA12_7.md](ALPHA12_7.md)。
v3 防御模式本身也使用生产 Attempt；审计不再错误拒绝其 Zealot
Attempt 身份。所有 v3+ Zealot call 必须有 Attempt 身份。
新增 military-defense 只接受 v4。

---

# Alpha 10 / SC2-P07a：运行证据链与实机实验入口

## 1. 本版目的与边界

Alpha 09 的核心架构及三个神族实验模式保持不变。
不新增战略、兵种、原生命令入口或第三方依赖。
本版把既有 L2/L4 的内部状态记录成独立可复核的运行证据。
`trace.rs` 和 Python 审计器属于诊断工具，不是第六层，
不参与策略、任务创建、Actor 决策或命令准入。

当前环境缺少 Rust/Cargo，官方 Rust 下载地址也无法访问。
因此 Rust/SDK 编译及 SC2 实机仍未验证；不能把 Python
合成日志测试通过解释成 Rust 实现或真实 SC2 对局通过。

## 2. 准入时刻的证据

Session 的五处既有 `sink.invoke` 路径（Probe、Pylon/Gateway、
Zealot、Combat、Gather）均在实际调用之前捕获 `AdmissionWitness`：

| 字段 | 含义 |
|---|---|
| granted | 此时 Actor 是否在授权集合 |
| retired | 此时 Actor 是否在撤权/退役集合 |
| claim | 此时 Actor 的活动任务 ID |
| hold | 此时该任务或该 attempt 的资源占用及准入帧 |
| attempt | 并行军事生产的 attempt 序号；其他调用为 null |
| event_cursor | 此时本帧已发生的账本事件数量 |

每个成功 step 记录原始观察 bank、进入 step 前的 hold、
按顺序发生的预算事件、命令和调用结果、step 结束后的 hold。
见证不是从 step 结束时的状态倒推。例如，建造 SDK 未调用时，
该命令的准入见证仍保留其原 hold 和建造 claim，尽管随后
释放 hold、Actor 转入 Guard。

`SKYLYN_TRACE ` 前缀后新日志为 v3 JSON，记录一般任务 holds、
attempt-keyed holds、本帧观察缺失的已绑定 Gateway，以及累计的
Attempt 状态快照。独立审计器继续读取历史 v1/v2 日志。
v1 兼容仅适用于非军事模式；三个 military 模式必须使用可携带
Attempt 身份的 v2 或更新 schema。只有 v3 能提供 Gateway 丢失与
Attempt 隔离状态之间的可重放关联。
原有可读日志仍保留。
`start` 记录初始帧和固定模式，`step` 记录成功观察帧，
`rejected` 记录被拒绝的观察回调，`end` 记录回调序号总数。
不把被拒绝的帧算作有效 step。缺少 end 不得算完整运行。
trace 不含敌人隐藏信息、账户凭据或任意用户输入字符串。
`protoss-defense` 的三个模式和 `protoss-military` 的
`military-parallel`、`military-no-call`、`military-loss` 模式接入新 trace；历史原生示例仍保留，不宣称它们
具有相同审计覆盖。
并行模式若 trace 起点已有未结算 attempt hold，连续性检查会因缺少前序
reservation 记录而拒绝该日志。

## 3. 独立审计器

```sh
python tools/trace_audit.py path/to/native_run.log --out audit.json
```

`tools/trace_audit.py` 不调用 Rust 或 SC2，也不解析 Rust Debug
格式。按事件重放逻辑账本，检查：

- 帧号、回调序号、开始/结束记录及 schema；
- 每个记录的命令是否有当前授权、非退役身份及匹配 claim；
- 同一观察帧内同一 Actor 是否重复准入；
- 新任务或 attempt hold 是否超出当前 bank 减去全部已有 hold 的未占用资源；
- 支出命令是否对应同帧、唯一且先于调用的 hold；
- 三种 military 模式的 Zealot 调用是否带有唯一 attempt 身份，并使用对应 attempt hold；
- attempt 身份是否按任务从 1 连续递增，且在释放后仍保持不可复用；
- 未结算的 Attempt hold 是否仍独占其 Gateway；释放事件生效后可在同一步复用；
- v3 Attempt 快照是否覆盖全部已调用 Attempt，并保持 Gateway、SDK 返回值和合法状态迁移；
- 新出现的 `quarantined_gateway_lost` 是否有同帧丢失 Gateway 记录且继续保留 hold；
- Gateway 丢失隔离后，同伴 Attempt 是否能够单独对账释放；
- SDK 未调用后的释放、后续观察对账释放是否符合时序；
- SDK 返回的支出不得以 no-call 理由释放；
- 每帧结束账本和下一帧开始账本是否连续；
- SDK 返回不等于 native acceptance。

整数资源严格比较，人口使用 1e-5 容差（f32 算术）。同一任务可以
有多个独立 attempt reservation；每次调用见证和结算均绑定对应序号。
已有 hold 大于下一帧 bank 不必然是错误；只检查新准入
是否超出保守的未占用量。未知 bank 不允许新占用。
报告包含命令种类覆盖、支出调用、拒绝帧、剩余 hold 等数量。
无完整 trace 或无任何命令覆盖时为 BLOCKED；矛盾为 FAIL；
完整且记录的检查通过为 PASS。没有某种命令的覆盖不代表
该命令已验证。PASS 不要求获胜，也不证明全部任务完成。

**局限**：见证由同一 Rust 实现产生，不能证明未记录的调用
不存在、日志没有被伪造、原生权限和规则真实有效，或某次
观察确由 AI 导致。只检查逻辑 hold，不证明原生扣款/退款。
当前 trace 不包含所有世界效果证据和授权生命周期事件，
不独立验证因果归因、跨帧撤权事件、全部 L3 行为、宿主公平
观察、异步机制、真实任务验收或 SkyLyn 完整合规。
v3 的 Gateway 丢失记录只表示该已绑定 tag 从当前合法观察中缺失；
它不证明设施被物理摧毁，也不能替代 replay 或宿主侧独立证据。
这些项目必须依赖更丰富的实机日志、replay、故障注入及
独立审查。当前 C0 设计映射，C1 UNTESTED，C2 BLOCKED，
E1/E2 UNTESTED。

## 4. 一条命令执行本地实验

在源码根目录，先确保 Python >=3.11、Rust stable/Cargo、
SC2 客户端及已安装地图可用，rust-sc2 Git 依赖可解析。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/experiment.py --map "YourInstalledMap" --mode supply-defense
python tools/experiment.py --map "YourInstalledMap" --mode military-parallel
python tools/experiment.py --map "YourInstalledMap" --mode military-no-call
python tools/experiment.py --map "YourInstalledMap" --mode military-loss
```

`YourInstalledMap` 是占位符，替换成实际地图名称。
Windows 可用 `py -3` 替换 `python`；Wine 环境可加 `--wine`。
这不是安装脚本，不会安装 SC2 或 Rust，也不会自动寻找地图。
只有显式运行此命令才尝试启动本地对局。
`military-parallel` 实验要求至少一次 SDK 返回的 Zealot 调用准入快照中
同时存在两个不同 Gateway 的 Attempt hold。同一已观察并发对中的两个 Attempt
还必须各自出现后续观察对账释放，并且至少一次释放发生时另一个并发
Attempt 仍保持未决，才会给出 PASS。Attempt 调用见证必须紧跟自身
reservation 事件；未实际触发并行下发、只下发未结算，或只有串行结算时
均返回 BLOCKED。审计器拒绝 Attempt 跳号、倒序、复用和超过两个并行 Attempt hold，
并在实验摘要中记录最大并发数与独立结算覆盖。

`military-no-call` 使用相同 Native Host，但在首次 Zealot L4 边界明确
返回未调用，不向 SDK 发出该命令。PASS 还要求对应 attempt hold 被
no-call 释放、同一 Gateway 用新的 Attempt 身份恢复调用，并完成上述
并发对独立结算门。该模式验证确定性 L4 故障隔离，不代表 Gateway
在游戏世界中被摧毁，也不替代真实设施损失场景。

v3 实验摘要还报告 `lost_gateways_observed`、
`gateway_loss_quarantines`、`gateway_loss_peer_reconciliations` 和
`gateway_loss_holds_remaining`。这些计数只增加诊断分辨率，不放宽
`military-parallel` 的并发对完整独立结算门；只有一个同伴结算而另一项
因 Gateway 丢失被隔离的运行仍会按原规则 BLOCKED。

`military-loss` 是单独的非注入门：Native Host 不隐藏观察、不伪造
SDK 返回，也不主动摧毁设施。它要求并发 Attempt 覆盖、同帧
Gateway 缺失与 `GatewayLost` 隔离、保留 hold，以及同伴 Attempt 的
独立结算。没有发生真实世界事件时返回 BLOCKED，而不是用合成故障
代替实机证据。

实验工具依次执行：

1. 原有 `validate.py --scope all` 等价的编译/测试检查；
2. 前置检查未通过则停止，runtime=NOT_RUN；
3. 保存并检查实际 Cargo.lock、源码哈希；
4. 以 `cargo run --locked` 启动所选模式对应的 Native Host：普通防御模式
   启动 `protoss-defense`，三种 military 模式启动 `protoss-military`；
5. 保留原始 stdout/stderr、退出码、耗时、日志哈希；
6. 独立重放 trace，复核源码、lock、日志哈希及模式；
7. 输出 `experiment.json`，不覆盖旧实验目录。

`--timeout` 默认为 1800 秒，前置每项检查最多 600 秒。
超时后可能有 Cargo/SC2 子进程仍存在，需要操作者检查并
手动结束；不承诺清理所有平台上的进程树。Wine 模式的
额外 feature 由实际 cargo run 编译，前置 native check
仍检查默认 feature。`--locked` 固定本次已解析依赖，
不是跨不同机器/不同首次解析自动得到相同 Git revision。
比较实验应复用同一已保存 lock、SC2 build、地图、对手、
步长与授权参数。

默认输出 `runs/experiment-<UTC timestamp>/`：
`validation/report.json`、编译日志、lock 副本、
`native_run.log`、`trace-audit.json`、`experiment.json`。
报告不自动收集 SC2 build、replay 或地图哈希；
实机研究时需另存这些资料并记录实验条件。

## 5. 实际执行的验证

- 修正 Alpha 09 的一项矛盾测试：零空余人口时不应期待
  1 人口 Probe 生产命令。原测试改为 4 人口，另加零人口
  阻塞测试；未改变策略或生产规则。
- 新增准入时刻见证测试、trace 控制记录测试，共 3 项
  Rust 测试定义，累计 180 项，仍未执行。
- 35 项 Python 测试实际执行通过（8 项旧验证器、22 项
  trace 审计器、5 项实验入口）。使用合成日志和受控
  进程 fixture，不是实机对局。
- 本地真实前置检查因缺少 Rust/Cargo 为 BLOCKED，
  实验入口正确停止，未启动 SC2。
- `validation/local-alpha10/` 保存本次实际 Python 测试、
  合成正常/故障 trace 审计、真实前置阻塞报告。
  历史版本报告只适用于其原始源码。

## 6. 下一步

第一优先事项仍是取得真实 Rust 编译、测试和原生 SDK
编译结果。随后运行一个最小神族实验，将完整实验目录
与 replay 返回给开发流程，按真实失败逐项修复。完成
这一步前不继续扩大科技/兵种/战略规模。再开展与
VERA20K 的同语义对照实验，区分架构有效性与竞技表现。


## Alpha 13.3 单独 allocation evidence

`SKYLYN_PORTFOLIO` schema 1 并非 v8。只适用于 Core portfolio；
`trace::portfolio_step_line` 与 `tools/portfolio_evidence.py` 检查
严格优先级、整组分派、consumed 不可复用、claim 与 command witness。
`--require-parallel` 只检查同帧两任务 SDK-returned 调用证据；
没有世界效果或宿主接受证明，不能替代 v7 或 native 实验。
完整细节、限制和 Rust→Python CI 桥接见 ALPHA13_3.md。


## Alpha 13.4 handoff schema 2

另用 `SKYLYN_HANDOFF` prefix，保留 schema1 与 native v1–v7。
独立 replay 从历史 task/claim、recorded call/effect、候选输入
重算旧任务 settled、grant 生命周期、连续两帧 quiet 与整组提交，
校验 task_epoch。require-transfer 需要已提交转移与 epoch2 的
returned call；无真实订单 drain 证明。见 ALPHA13_4.md。


## Alpha 14.0 Fleet schema 3

独立 SKYLYN_FLEET prefix；不是 native v9，旧 schema1/2 与
v1–v7 发射和 replay 保留。记录 Team 额度/成员历史/独立求解分区、
当前共享位置与 opening/closing、Team scope/lease 与 returned calls。
fleet_evidence.py --require-coordination 检查同帧不同 Team
returned call 与跨 Team 局部直行易冲突候选机会，非物理碰撞、
真实接受或因果证明。详细见 ALPHA14_0.md。


## Alpha 14.1 Adaptive schema 4

独立 SKYLYN_ADAPTIVE prefix；原 schema 3 固定 Fleet 不混用。
原初始 Team grant 不变，rebalance.quotas_before/after、transfers
分别记录当前额度与 [actor,from_team,to_team,grant_id]。后置
membership 已包含成功整组事务；迁移前 roster、consumed 和旧
lease 历史保留。adaptive_evidence.py --require-rebalance 必须
有跨 Team quota+Actor 消费与其 epoch 2 returned call，不接受
只有同队 handoff 或单纯等待。不是 native trace、订单排空或因果
证明；见 ALPHA14_1.md。


## Alpha 14.2 Advisory schema 5

独立 SKYLYN_ADVISORY prefix；保留 schema4 事务字段，新增
advisory(frame, observed_contacts, contacts_complete, contacts,
tasks, alternatives, hint)。接触位置是限定的当前观察投影，非
隐藏状态或威胁真值。Python 独立 replay 复算所有 reason、缺口、
排序与 return review；--require-adoption 需要上一报告的精确
hint 匹配独立显式 grant，并有 Consumed 与对应 epoch-2 returned。
匹配不是因果或原生成功证明，原 v1–v7 证据边界不变。


## Alpha 14.3: feedback schema 6

Opt-in `trace::feedback_step_line` emits `SKYLYN_FEEDBACK ` and schema 6
only for an accepted feedback fleet report. The existing raw advisory and
allocation/handoff/fleet/rebalance facts are retained; schema 5 rejects a
feedback payload. The feedback field records accepted tick, previous frame,
continuity, per-task deltas/cooldown/stable return review, current preferred
candidate, pending streak, mode, published hint and matched-grant ledger.
Independent `tools/feedback_evidence.py` reconstructs the prior raw option list,
temporal state and ledger, rejecting mismatches. `--require-stable` requires
publication; `--require-feedback` requires same matched grant consumption,
epoch-2 returned and later non-MovedCloser observed effect. The effect is not
native acceptance, causality or task success. See ALPHA14_3.md.


## Alpha 14.4: strategy evaluation schema 7 (Core portfolio scope)

`trace::evaluation_step_line` emits `SKYLYN_EVALUATION ` with schema 7
and all schema 6 facts plus evaluation counters, three parallel policy
views, pending/completed/interrupted/gap-censored confirmation,
Team initial/current quota and slot-sample/shortage-sample totals,
and matched-grant stage/latency/open-stage-age. Schema 6 exporter
and older replay schemas reject the evaluation extension. The standalone
`tools/evaluation_evidence.py` verifies the complete underlying evidence
and independently replays all metrics. Both CLI gates are evidence
presence checks, not performance acceptance. No native trace version
change. See ALPHA14_4.md.


## Alpha 14.5 native Fleet envelope (schema 1)

`SKYLYN_FLEET_NATIVE ` is separate from native trace v1–7 and Core
portfolio schema 7. start/step/rejected/end explicitly pair accepted Core
records with scoped sink attempt witnesses and callback counters.
`tools/native_fleet_evidence.py` independently verifies the no-approval
2+2 pilot, same-frame scopes/returns and subsequent per-Team progress.
No native authentication/acceptance or causal efficacy follows from
trace text. `tools/fleet_experiment.py` verifies explicit SDK commit,
lock, source and log hashes before/after the local pilot. See ALPHA14_5.md.


## Alpha 14.6 native adaptive approval envelope (schema 1 extension)

Adaptive mode adds `run` to start; immediately after the paired accepted
step, `offer` records the exact stable publication-bound request and
`approval` records frame, status and optional parsed receipt. Maximum
four offers and one issued grant per run. The following accepted Core
records must witness that exact grant, not an unapproved alternative.
Adaptive gate requires consumed grant, matched epoch-2 returned call and
later linked arrived or target_hits_decreased; moved-closer alone is not
enough. The fixed no-approval mode stays unchanged. Runner cross-checks
separate offer/approval file contents and hashes. Neither receipt nor
hash authenticates a human, real SDK acceptance or causal effect.
See ALPHA14_6.md.
