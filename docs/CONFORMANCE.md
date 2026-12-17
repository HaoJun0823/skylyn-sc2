# Alpha 13.2 增量记录

L0 当前局部格断言，L1 有限间距授权，L2 固定成员、预约重建与轮转，
L3 独立端点选择，L4 原准入与当前格复核。Trace v7 对通行边和预约
进行记录内检查，不证明宿主路线、物理避碰、真实接受或因果效果。
C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。
详见 [ALPHA13_2.md](ALPHA13_2.md)。

---

# Alpha 13.1 增量记录

L0 当前可见候选点；L1 独立有限恢复授权；L2 持续 claim、计数与退出；
L3 最多两跳前瞻和有限停滞恢复；L4 原 Session 唯一准入。
Trace v6 独立检查恢复记录而非实际路线或因果证据。
C0 映射草案，C1 UNTESTED，C2 BLOCKED，E1/E2 UNTESTED。
[任务与验证边界](ALPHA13_1.md)。

---

# Alpha 13 增量记录

主动任务预览：明确 L1 区域目标和独立 grant；L2 一次性固定成员、
持续阶段及退出；L3 个体独立局部规划；L4 原有 Session 同帧准入和
合法观察复核。Trace v5 追加固定成员、动作几何、阶段、接敌与归队
证据，保留旧 trace 模式。见 [ALPHA13.md](ALPHA13.md)。
C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。
Python 合成测试通过不等于 Rust/SDK 实机或研究结论成立。

---

# Alpha 12.7 增量记录

- AUTH-02/04、DEC-02、RES-01/03：最新已接受观察与两座设施累计
  授权；撤销不产生替换授权。
- TASK-01/02、EFFECT-01/02：按 Attempt 保存 order/idle、候选图、获得
  身份、预算释放和不可确证的因果归因；保留失败和不确定项。
- ACTOR-01/02/04、EXEC-01/03：组合宿主与原单 Gateway 宿主共享
  native combat adapter，个体 Actor 独立 Move/Attack/Hold，经唯一
  Session 准入；组合实验需要两个已获取 Actor 的推进观察。
- 证据等级：C0 映射草稿；C1 UNTESTED（Rust）；C2 BLOCKED；E1/E2
  UNTESTED。Python 合成 trace 审计 PASS 只是记录内部检查。

---

# Alpha 10 增量记录

P07a 新增准入见证及独立逻辑账本重放，对应 AUTH-02/04、ACTOR-02、RES-01/04、EXEC-03、EFFECT-01 的部分可观测证据。见 [TRACE.md](TRACE.md)。35 项 Python 测试实际通过；180 项 Rust 测试定义未执行。C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。

---

# Alpha 09 增量记录

P06b-2 新增独立 L1 人口策略、显式未来建造授权、跨帧请求检查和唯一额外 Pylon 承诺。详见 [SUPPLY.md](SUPPLY.md)。新增 17 项 Rust 测试定义未执行。C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。

---

# Alpha 08 增量记录

P06b-1 新增有界连续 Probe 获取承诺、累计准入预算、历史部分成果和明确未来 Worker 采矿授权。见 [WORKFORCE.md](WORKFORCE.md)。25 项新增 Rust 测试定义均未执行。C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。

---

# Alpha 07 增量记录

P06a 增加资源账本审计、固定设施释放约束、退出后合法观察、验证工具及证据归档。见 [VALIDATION.md](VALIDATION.md)。Python 验证器测试通过不等于 Rust 或 SC2 合规。C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。

---

# Alpha 06 增量记录

SC2-P05 增加独立战斗授权、排他分派、合法观察、局部意图、原生准入和效果记录。见 [COMBAT.md](COMBAT.md)。C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。命令范围不等于物理围栏，原生在途命令撤销尚未验证。以下保留历史记录。

---

# Alpha 05 增量记录

SC2-P04 增加 Gateway 依赖、数量任务、未来单位授权及 Team 名册。见 [MILITARY.md](MILITARY.md)。C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。以下保留历史记录。

---

# Alpha 04 增量记录

SC2-P03 增加建造任务、共享预算、排他交接与多阶段世界验收。见 [CONSTRUCTION.md](CONSTRUCTION.md)。C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。以下保留历史记录。

---

# Alpha 03 增量记录

SC2-P02 新增并行任务与排他分派，见 [ECONOMY.md](ECONOMY.md)。C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。以下保留历史记录，不改变其证据等级。

---

# Alpha 02 增量记录

新增 SC2-P01，见 [PROTOSS.md](PROTOSS.md)。C0 映射草案，C1 UNTESTED，C2 BLOCKED，E1/E2 UNTESTED。下文为 Alpha 01 的历史记录，未改写其证据状态。

---

# Alpha 01 — 范围与符合性记录

规范基线：SkyLyn v1.0（2026-12-16 入库版本）。
研究纲领：Manifesto v0.1。原始规范保持不变。

## C0 职责映射（草案，待评审）

| 职责 | 实际入口 | 权力与限制 |
|---|---|---|
| Player / Host | Runtime::grant_movement / revoke；MockHost | 仅模拟移动授权；不声称支持 SC2 玩家接管 |
| L0 | l0::movement / neighbors | 只读；根据 fixture 数值和当前可用性解释移动；无任务与写入权 |
| L1 | ReachDecision::fixed | 外部显式给出固定成员和目标；无自动战略 |
| L2 | Ledger::accept / reconcile / cancel | 独占任务账本与分派；暂停释放、保留观察记录；无替换或恢复策略 |
| L3 | l3::plan | 以 Actor 自身能力搜索局部路径；不改变成员或战略 |
| L4 | Gateway::submit / check | 当前授权代次、帧、任务、操作者、机制、重复尝试核对 |
| Host | MockHost::submit / advance | 接受和应用效果分离；L2 只依据观察验收 |

组合根 Runtime 持有所有可变状态，L0/L1/L3 不取得可变宿主引用。
`MockHost::submit` 的唯一调用点为 Gateway；此约束是当前源码结构，
不是对未来所有 Rust 代码的形式化证明。

## 首个场景 SC2-M01

固定参与者：地面 Actor 与飞行 Actor；起点 (0,1)，共同目标 (4,1)。
5×3 有界网格，地面阻塞点 (2,1)。空中单位可经过该点。
两个 Actor 独立搜索，不共享移动能力；L2 不指定路线。
同一帧所有固定成员都被合法观察到处于目标格，才验收完成。
允许同格仅为 mock 简化，不代表 SC2 碰撞机制。

## 测试覆盖（所有测试均未运行）

| 测试函数 | 参考场景 | 当前证据状态与限制 |
|---|---|---|
| c_l01_individual_movement_and_routes | C-L01 | UNTESTED；仅合成移动能力 |
| c_a02_revoke_after_proposal_before_submission | C-A02 | UNTESTED；模拟移动撤权 |
| c_a03_in_flight_effect_is_not_new_authority | C-A03 | UNTESTED；模拟不可撤回在途动作 |
| c_a05_regrant_does_not_revive_old_work | C-A05 | UNTESTED；授权代次 |
| c_t01_replay_and_distinct_identity | C-T01 | UNTESTED；决策重发、独立订单、冲突 |
| c_l02_single_active_task | C-L02 | UNTESTED；排他分派子集 |
| c_l03_guard_is_authorized_and_passive | C-L03 | UNTESTED；仅被动警戒 |
| c_f01_acceptance_without_effect_is_not_completion | C-F01 | UNTESTED；接受、拒绝、未生效子集 |
| c_s02_stale_and_cancelled_intents | C-S02 | UNTESTED；过期帧与取消子集 |
| c_k05_unknown_current_capability_is_not_guessed | C-K05 | UNTESTED；未知当前移动可用性子集 |
| c_r03_lost_actor_pauses_and_releases | C-R03 | UNTESTED；仅实体丢失 |

这些测试名称引用规范场景，不表示完整覆盖该场景或相应 invariant。
C0：映射草案，未评审。C1：UNTESTED（本环境无 Rust 工具链）。
C2：BLOCKED（无 SC2 客户端，真实动作适配尚未实现）。
E1/E2：UNTESTED。未列出的核心不变量全部视为未覆盖。

## 未实现清单

- 真实 SC2 单位快照、可用能力查询、路径查询、原生命令、动作错误关联；
  只读探针尚未接入契约原型。
- 真实授权主体、受影响资源（运输乘员等）、战争迷雾隔离、观察范围与规则版本。
- 生产、矿物/瓦斯/人口、队列、优先级、资产转换、身份承接及部分产出。
- 任务等待、恢复、期限、复杂协作、L3 协助请求、持久局部意图和 L4 微操技能。
- 阻塞报告目前只返回给调用者，未实现完整任务账本中的阻塞记录。
- 实际效果与 AI 因果归因尚未实现；完成只表示世界条件在 mock 中成立。
- 异步线程、实时预算、正式性能测量和公平对照。
- 真实玩家选择性托管：宿主能力待核实，不能由模拟授权代替 C2。

## 运行证据

交付前仅检查文件结构、TOML 解析和 ZIP 完整性；未执行 Rust 代码。
首次测试请记录 `rustc -Vv`、`cargo -V`、实现 commit、命令、
完整 stdout/stderr 和退出码。保留失败，不修改历史记录。


## Alpha 13.3 扩展映射（未验证的 Core Rust）

L1 显式 portfolio 条目；L2 严格优先级整组分派与唯一 Session claim，
已分派成员历史 tombstone；L3/L4 原 operation graph 准入，加 task ID
传递及旧 sink 默认拒绝。对应 RES-01、ACTOR-01 的扩展研究切片，
不是完整规范证明；无跨任务自动交接、真实授权来源或多 Team。
新增 24 Python 合成审计测试通过；9 Rust 定义未运行。
C0 草案、C1 UNTESTED、C2 BLOCKED、E1/E2 UNTESTED。


## Alpha 13.4 扩展映射（Core 源码，未编译）

L1 明确交接授权、L2 协调 grant/claim/tenure epoch、L3 不继承旧
intent、L4 再核 epoch 的切片，扩展 RES-01 与旧授权/任务身份
隔离场景。epoch 是任务任期，不是宿主玩家代次；两个新鲜 Idle
样本不能证明原生队列排空，未实现异步交接或重新委托。
新增 31 Python 合成测试 PASS，10 Rust 测试定义未运行。
C0 草案、C1 UNTESTED、C2 BLOCKED、E1/E2 UNTESTED。


## Alpha 14.0 Core 扩展映射（未编译）

L1 显式 Team grant/目标/额度，L2 reserve→Team enrollment 与任务
claim 分离、per-Team 分派和共享端点预约，L3 各 Actor 独立选择，
L4 同一 Session 复核 Team/Task/Epoch。研究 RES-01/ACTOR-01 与
合法范围，非完整约束证明；静态额度无跨队调动、独立生产或
物理碰撞保证。26 新增 Python 合成测试 PASS，11 新增 Rust
定义未执行。C0 草案、C1 UNTESTED、C2 BLOCKED、E1/E2 UNTESTED。


## Alpha 14.1 Core 扩展映射（未编译）

L1 外部显式批准、L2 跨 Team 引用既有授权容量与原子成员/额度/
claim/epoch 迁移、L3 独立 task 决策、L4 原 Fleet 权限检查。对应
RES-01/ACTOR-01 的有限扩展研究，不是完整规范或玩家 authority
证明。单一 pending 跨 Team grant，donor 上一 accepted 报告全
terminal，不能抢占在役 Actor；无自动重规划。32 新增 Python
合成回放测试 PASS、10 新增 Rust 测试定义未执行。
C0 草案、C1 UNTESTED、C2 BLOCKED、E1/E2 UNTESTED。


## Alpha 14.2 Core 扩展映射（未编译）

L1 bounded 只读建议从已接受观察及 L2 后置账本派生，不持有可变
Session 或命令能力；L2 原显式批准/额度/claim/epoch 事务，L3/L4
原独立决策和 admission 保留。扩展 RES-01/ACTOR-01 的权限分离
研究，不是完整约束或策略最优证明。39 项新增 Python 合成审计
PASS、9 项新增 Rust 测试定义未执行。C0 草案、C1 UNTESTED、
C2 BLOCKED、E1/E2 UNTESTED。


## Alpha 14.3 Core 扩展映射（未编译）

L1 自有有界诊断状态、稳定发布与匹配批准反馈；L2 原 quota/member/
claim/epoch 事务，L3/L4 原 Actor 独立决策及权限复核不变。扩展
RES-01/ACTOR-01 权限隔离与可解释建议证据研究，非完整规范证明。
33 项新增 Python 合成测试 PASS，11 项新增 Rust 定义未运行。
C0 草案、C1 UNTESTED、C2 BLOCKED、E1/E2 UNTESTED。


## Alpha 14.4 Core 扩展映射（未编译）

L1 只读观测评估状态；L2–L4 原资源事务/Actor 自主决策/准入不变。
三视图是同观察描述性比较，额度变化及缺口代理不构成真实成本、
战略收益或因果。扩展 RES-01/ACTOR-01 权限隔离与研究证据切片，
不提升符合性等级。新增 37 项 Python PASS，7 项新增 Rust 定义
未运行。C0 草案、C1 UNTESTED、C2 BLOCKED、E1/E2 UNTESTED。


## Alpha 14.5 原生 Fleet 扩展映射（未编译）

L0 同帧可见 Actor/敌人投影及分任务图，L2 原独占 claim/Team/epoch，
L4 宿主 Gate 显式核 task/team/frame/actor/epoch 语法并复用原生当前
能力/可见性检查。L1 评估仍只读，pilot 无 grant approval；无真实
原生迁移/因果/物理无碰撞证明。新增 49 项 Python PASS，4 项 Rust
测试定义未运行；C0 草案、C1 UNTESTED、C2 BLOCKED、E1/E2 UNTESTED。


## Alpha 14.6 原生 Adaptive 扩展映射（未编译）

L1 稳定发布与一次外部精确批准；Session 核当前发布状态后委托
L2 原调拨事务；L3 意图/Actor 决策未改，L4 scoped native Gate
不新增 authority。文件/日志一致性与 epoch 2 返回、随后正向
终端观察关联只覆盖研究证据切片，不证明人类身份、SDK 接受、
完整规范或竞技收益。52 项新增 Python PASS，8 项新增 Rust
定义未执行；C0 草案、C1 UNTESTED、C2 BLOCKED、E1/E2 UNTESTED。
