# Alpha 14.5 原生 Fleet 试验入口（当前源码预览）

新增 explicit 2+2 Team pilot、统一可见观察/分任务 graph、scoped
Gate 与配对 envelope、SDK lock gate；无自动批准。优先编译和运行
真实 pilot，再扩展 epoch 2 真实批准与多策略实际运行。见
[ALPHA14_5.md](ALPHA14_5.md)。不提升符合性等级。

---

# Alpha 14.4 战略评估（当前源码预览）

同观察三视图、完整/中断/删失确认等待、额度槽·样本与缺口代理、
匹配批准的阶段延迟及 schema 7 证据。无自动学习或效用评分；
优先解决 Rust/SDK/原生 Fleet bridge 和真实对照，见
[ALPHA14_4.md](ALPHA14_4.md) 与 [协议提案](STRATEGY_EVALUATION_PROTOCOL.md)。

---

# Alpha 14.3 多报告战略反馈（当前源码预览）

接入稳定建议、连续观察趋势、匹配批准生命周期及失败冷却；
schema 6 独立回放可验证建议确认、撤回、挑战与效果证据链。
优先完成 Rust 工具链/跨语言 CI/SC2 原生 Fleet bridge，再开展预注册
稳定器有无的对照与代价/延迟统计，最后研究策略优化。见
[ALPHA14_3.md](ALPHA14_3.md)。不提升符合性等级。

---

# Alpha 13.2 局部通行边与端点协调（当前源码预览）

局部闭格边、显式间距授权、任务内端点预约、轮换和让行超时、
v7 回放/实机 gate 已接入。优先完成真实工具链及实机回归，
再推进多任务兵力承诺与独占授权移交、真实路径/碰撞证据、
预注册 E1 消融实验。见 [ALPHA13_2.md](ALPHA13_2.md)。

---

# Alpha 13.1 局部恢复（当前源码预览）

显式局部恢复授权、两跳端点前瞻、停滞替代、失败退出及 v6 回放已接入。
后续优先真实编译/SDK revision 固定/实际对局验收，再接入具有实际
边可达性证据的路径规划与 Actor 协作，后续推进多任务资源分配。
见 [ALPHA13_1.md](ALPHA13_1.md)。

---

# Alpha 13 主动任务阶段（当前）

源码预览已接入固定两名 Zealot 的区域任务、局部出击与观察撤回、
Trace v5 和实验 gate。优先补齐 SC2 实机证据、验证旧版回归；
下一阶段再扩展局部绕障规划、可观察异常恢复、多个任务间明确授权
与兵力分配，不直接跳过前置验收。见 [ALPHA13.md](ALPHA13.md)。

---

# Alpha 12.7 — Combined Defense Preview

先修正 Alpha 12.6 设施授权、回归夹具与 Trace 证据边界，再把现有
个体 Actor 防御接到双 Gateway 宿主。新增 military-defense，
但没有将基地防御误称为远征进攻。Python 回归已执行；Rust/SC2
前置仍 BLOCKED。详见 [ALPHA12_7.md](ALPHA12_7.md)。

下一步顺序不变：取得真实 Rust 编译和 C2 实机运行证据；分别跑
并行、no-call、真实 loss 与 combined-defense；再实现 L1 主动战役
目标、L2 固定成员/撤回生命周期、L3 局部推进、L4 效果证据。
在缺少实机验收前，不提升符合性等级。

---

# Alpha 10 里程碑更新

P07a 实机实验入口及 trace 审计器已有源码，Python 测试通过。真实编译/运行仍阻塞。见 [TRACE.md](TRACE.md)。优先取得实际 Rust 与 SC2 证据，再扩展玩法。

---

# Alpha 12.6 parallel production integration

Session now admits attempts across up to two explicitly authorized Gateways
against one shared budget ledger, tracks attempt-specific holds, and settles
or quarantines each attempt independently. Added two-Gateway Session coverage
and v3 trace auditing with v1/v2 compatibility. Python checks are runnable;
Cargo is absent in this environment, and native SC2 behavior is unverified.
This is an integration preview, not Alpha 12.6 acceptance. See
[Session admission](ALPHA12_6_SESSION_ADMISSION.md) and
[military runtime](MILITARY.md).

## Distance to Alpha 13 — status 2026-12-16

Alpha 13 is defined as active military operations and combat Actor autonomy.
The existing `combat::Defense` is a foundation: it gives each authorized
Zealot its own local Move/Attack/Hold intent inside a bounded base-defense
task. It does not implement an L1 offensive mission, enemy-base objective,
launch/recall policy, or full-match military strategy.

| Gate | Current status | Remaining evidence/work |
|---|---|---|
| Alpha 12.6 parallel runtime | Integrated in source preview | Rust core tests, demo and native host compile have not run |
| Alpha 12.6 native behavior | Gate strengthened, not run | SC2 trace must record a two-Gateway parallel pair, both attempt-keyed reconciliations, shared supply admission and single-Gateway loss isolation |
| Alpha 13 combat foundation | Partial, source only | Existing P05 bounded defense Actor logic has not compiled or run in SC2 |
| Alpha 13 active operation | Not implemented | Add an explicit L1 offensive objective and its bounded lifecycle, then individual Actor tactics and host/trace coverage |

So Alpha 13 is not one small patch away. Alpha 12.6 still needs its full
compile/runtime acceptance gate, then Alpha 13 needs the active-operation
mission layer. The combat Actor base exists, but the offensive mission does
not. No Alpha 13 acceptance claim is made here.

The local experiment gate no longer accepts dispatch-only parallel coverage.
It requires both members of the same returned parallel pair to reconcile and
at least one reconciliation while its peer hold remains live. This closes a
false-positive acceptance path but does not replace compilation or SC2 proof.
The source also includes a deterministic first-Zealot no-call mode that must
release and recover the affected Gateway before completing a parallel pair.
Physical Gateway loss remains a separate unverified native scenario.
The latest boundary hardening requires the primary Gateway before the sole
additional binding, rejects a third facility, and makes military Attempt IDs
contiguous task-local ordinals in trace v2 or newer. Trace v3 additionally
binds Gateway-loss quarantine to an observed-loss record and retains a
cumulative Attempt snapshot. These are source/audit invariants,
not substitutes for the still-missing Rust and SC2 evidence.
The `military-loss` experiment is now an explicit non-injected gate for that
evidence: it passes only when a live match records the loss quarantine, its
retained hold, and an independent peer settlement. No such match was run here.

# Alpha 09 里程碑更新

P06b-2 人口低水位与一次额外建造承诺已有源码；保留旧模式。详见 [SUPPLY.md](SUPPLY.md)。编译/实机验证仍是优先阻塞项；下一步应先获得真实运行证据，再扩展多次人口承诺、瓦斯、科技与完整对局。

---

# Alpha 08 里程碑更新

P06b-1 有界持续经济生产及新 Worker 授权已有源码；保留 Alpha 07 单次模式。当前编译/实机仍阻塞，优先获得真实验证证据；后续 P06b-2 计划有限 L1 战略更新、人口约束与后续 Pylon 建造承诺。见 [WORKFORCE.md](WORKFORCE.md)。

---

# Alpha 07 里程碑更新

P06a 验证工具与可靠性修订已有源码，Python 工具测试已运行；Rust/SC2 验证仍阻塞。P06b 优先处理真实编译及运行日志，之后扩展长期经济、生产和完整对局策略。见 [VALIDATION.md](VALIDATION.md)。

---

# Alpha 06 里程碑更新

P01–P05 已有源码初稿，尚未编译。P06 首先执行核心测试、原生编译及实机验证，随后推进完整对局策略、经济扩张与对照研究。见 [COMBAT.md](COMBAT.md)。

---

# Alpha 05 里程碑更新

P01–P04 已有源码初稿，均未编译。P05 下一步：独立 Zealot Actor 的集结/防御任务、合法观察与战斗意图；P06 完整对局与对照研究。优先实机验证既有生产链。

---

# Alpha 04 里程碑更新

P01–P03 已有源码初稿，均未编译。P04 下一步：有灵能约束的 Gateway 建造、持续 Zealot 生产、新单位显式授权。P05 战斗自治；P06 完整对局与对照研究。

---

# Alpha 03 里程碑更新

P01 原生生产、P02 持续采矿与共享 Session 已有源码初稿，均未编译。P03 下一步：建造任务、矿物预算竞争、探机任务交接、真实人口和灵能场验收。P04 Gateway/Zealot；P05 战斗自治；P06 完整对局与对照研究。

---

# 开发与研究路线

## A01：移动契约与宿主探针（本次交付）

目标：尽早暴露 L2/L3/L4 的边界问题，而不是先构造竞技开局。
完成根 crate 的实际编译与测试；单独运行只读探针，确认版本和规则暴露范围。

## A02：真实宿主最小闭环

核查 rust-sc2 的当前源码、许可证、SC2 协议、单位身份、游戏循环、
可用能力、路径查询、动作错误与回执。固定 SDK revision。
建立仅包含合法观察的快照；将当前能力与静态规则分开。
用统一 L4 准入接入一个明确的移动操作，验收原生位置变化。
不把 SDK 入队当作宿主接受；不把接受当作实际抵达。
将 mock 场景与真实宿主场景分别记录。

## A03：持续生产承诺

L1 明确生产类型、数量、固定/委托设施、成功条件；
L2 预留矿物、瓦斯、人口与生产槽，处理部分成果和设施损失；
L4 负责实际生产操作。工厂无局部规划时不虚构 L3。
记录累计产出、当前存活、当前已分派数量。不得用现存数量替代累计产出。
反应堆、幼虫、折跃及变形按实际规则分别解释，不预设通用生产接口已成立。

## A04：异构协作与战斗

运输席位、乘员授权、装载、运输、卸载、护卫和终止条件进入共同账本。
实现持久 L3 意图、L4 即时规避及恢复，加入真实宿主压力测试。
后续再增加经济、侦察、建造、扩张与完整对局能力。

## 研究评价

遵循主仓库 CONFORMANCE §5/§6 与 RESEARCH §4/§6。
E1 使用同一合法观察、规则、目标、地图、计算预算和技能，
分别替换 L3 局部规划、L2 持续承诺或 L0 共享服务。
不以架构标签代替对照变量。预注册具体阈值、样本和排除规则后运行。
E2 比较 VERA20K 与 SC2 的契约映射、适配工作量和必须新增的解释器，
保留失败、歧义及宿主限制。两款 RTS 不能证明非 RTS 通用性。

## 开放决策

- 首个真实对战种族未定；探针暂用 Terran，仅为连接测试。
- 初期单线程、标准库、无模型；真实宿主预算测量后再确定并行方式。
- 首个模拟任务采用固定参与者、无自动恢复、撤权/丢失时整体暂停并释放；
  这是保守切片，不是 v1.0 对所有任务的统一恢复政策。
- 路径为四连通网格，真实 SC2 使用连续坐标、实际路径与碰撞机制。
- 实现许可、远端仓库地址及正式 SDK commit 由后续确认。


## Alpha 13.3 → 13.4

Core portfolio 支持同一生产 Team 的固定区域任务优先级整组分派。
真实 Rust 和 SC2 仍未验证；端点预约仍限定任务内，累计 consumed
禁止自动再分派。优先编译回归，再设计可审计授权代次/claim 原子
交接与 task-scoped native 适配。参见 ALPHA13_3.md。独立 Team
和跨组碰撞协调暂缓，研究评价仍须依赖已执行的对照实验。


## Alpha 13.4 → 14.0

显式单次 handoff 任期、quiet 窗口、整组原子 claim 和独立 schema2
replay 已进入 Core 源码；原生订单排空、真实玩家授权与编译尚未
验证。下一步优先固定 SDK/运行 Rust 与 SC2 回归，再尝试 task/epoch
native 适配、多 Team 跨任务协调与动态重规划，不以合成数据声称
宿主接受或多队协作有效性。


## Alpha 14.0 → 14.1

Fleet 新增静态 Team enrollment/累积额度、队内优先级隔离、共享
可观察端点 board 与 Team/Task/Epoch scope；跨 Team 调动未授权。
先编译与真实 v7/native 回归，再研究 task-scoped Fleet 宿主适配、
动态 L1 重规划及明确跨 Team 资产转移。未完成实机与公平对照，
保持 C1/C2/E1/E2 原证据状态。


## Alpha 14.1 → 14.2

Adaptive 新增单一 pending 跨 Team grant、已观察 terminal donor、
当前额度守恒及整组 claim/成员/epoch 提交，保留固定模式。先解锁
Rust 编译/CI bridge/真实 SDK revision 和旧 v7 回归，再完成真正
Fleet NativeSink。下一扩展研究 L1 只读重规划/迁移建议层，量化
deadline、短缺、风险及成本，依旧通过显示批准的既有事务。合成
对照不是实机性能证据，真实战场公平重复实验待完成。


## Alpha 14.2 → 14.3

只读 L1 advisory 已进入 Core 源码，以固定优先级、缺口、帧索引
deadline 与可见接触代理稳定排序，手工批准与真实 L2 承诺独立。
先运行真正 Rust/Cargo、锁定 SDK、fixture bridge 与原实机模式
回归，再尝试 native Fleet adapter。之后设计基于实际观察反馈
和计算/等待预算的多期策略建议与公平对照。启用建议不等于
自动执行；未验证策略收益、真实接受、因果归因或竞技性能。


## Alpha 14.5 → 14.6

native Fleet 2+2 无批准固定入口、独立配对 gate → 1+1 显式本地
单次批准入口；稳定发布、当前 Session 二次校验、原调拨事务及
epoch 2 返回/终端观察关联。先解锁真实工具链与 SDK revision、
原固定回归，测量 callback cadence 与 stable/expiry 可达性，
再执行外部批准 pilot。缺员可能未发生，BLOCKED 不是失败率或
已知策略缺陷；不可注入虚假损失以追求 PASS。后续按预注册协议
做公平对照，不以不同初始配额对比声称因果收益。
