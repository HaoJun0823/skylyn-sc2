# Alpha 09 / SC2-P06b-2：人口管理与有限战略调整

## 目标

验证 SkyLyn 中 L1 的新战略决定可以由 L2 接受为新的持续承诺，
而不需要重建现有经济、生产、防御任务。此切片只允许一座额外
Pylon，不是通用人口管理器或最优开局。

原始 SkyLyn v1.0 冻结规范未修改；沿用 Alpha 08 的 Session、
Production、Mining、Construction、Military、Defense 和共享
budget::Ledger，不新增原生命令入口。

## 1. 责任与授权

| 责任 | 实现 | C0 设计映射 |
|---|---|---|
| L0 | 当前合法人口余量、人口上限、建筑进度、供能、放置查询 | KNOW-03、KNOW-05、AUTH-05 |
| L1 | `supply::Policy::decide`，决定是否创建额外 Pylon 承诺 | DEC-01、DEC-02、DEC-03 |
| L2 | `Session` 接收有帧号的 Request，检查授权与有效性，创建唯一新任务，维护预算/分派/历史 | TASK-01–03、RES-01、RES-03、RES-04 |
| L3 | 既有 Construction 中的单 Actor 局部建造点选择 | ACTOR-01、ACTOR-02、ACTOR-04 |
| L4 | 既有 dispatch_build、CommandSink、原生放置与能力复核 | AUTH-02、AUTH-04、EXEC-01、EXEC-03、EFFECT-01/02 |

`supply::Grant` 是独立的未来任务授权，指定任务 ID、固定基地、
可选建造者集合、最大预算、位置半径、授权截止帧。只允许首次
step 前启用；不能与已有生产、采矿、建造、军事、Team、防御
ID 冲突。原有建造授权仍然必要，新采矿 Probe 不继承建造权。
Grant 本身不会创建任务，也不会触发原生命令。

L1 的 `Policy` 是独立的纯函数决策器。它读取 `Facts`，不拥有
Session 的可变引用、预算账本或 SDK。Policy 的阈值和优先级
是 L1 的选择，不是 L2 因资源不足擅自制定的战略。

## 2. 当前观察与决策边界

L2 在成功 step 后发布 `supply::Facts`：

- frame：该次验证通过的观察帧；
- base：当前固定基地及有效位置存在；
- free_supply、supply_cap：当前宿主报告，不计入预测的 Pylon
  人口增长；未知/非法/超出人口上限的余量不触发；
- prerequisites_ready：第一座 Pylon 已验收且当前仍 ready、供能，
  若配置 Gateway 则 Gateway 任务也必须已验收；
- no_unfinished_pylon：观察到的自有 Pylon 均已 ready 且位置有效；
- eligible_builders：当前有采矿 claim、原建造授权且可以转派的
  原始 Worker，至少保留一名活动矿工；
- slot_open：未创建额外任务且未来授权未到期。

标准 SC2 人口上限假设为 200；不声称适用于改变人口规则的 MOD。
余量阈值必须有限且在 0–8 内。未知或不满足条件时 L1 不提出请求。
此策略目标是维持有限人口余量，即使当前没有新的生产需求，
也可能提出额外 Pylon；不是预测未来单位需求的优化算法。
Gateway 完成条件只检查其任务已验收，不要求 Gateway 当前仍存活；
本切片不做重建 Gateway 或 Pylon 依赖迁移。

## 3. 从新战略决定到持续承诺

```text
Validated observation F
  -> L2 publishes Facts(F)
  -> L1 Policy chooses Request(based_on=F, fixed task 8)
  -> submit_supply validates grant, current frame and conditions
  -> queue (no task / no SDK call yet)
Next valid observation G
  -> reconcile existing tasks, grants, holds, builders
  -> recheck request scope, deadline, latest conditions
  -> accept new Construction task OR report explicit rejection
  -> dispatch through existing construction admission
  -> observe start / ready / power / supply evidence
```

请求只能基于最新已验证帧。下一次有效观察才消费队列；
不一致或过期观察不会消费请求。若人口恢复、第一座 Pylon
损失、授权失效、存在未完成 Pylon 或无可转派矿工，拒绝创建。
拒绝不消耗唯一任务槽，L1 可基于更新观察作出新决定。
这是同步、跨帧的有效性检查，不是通用异步 L1/LLM 调度器。

一旦创建任务，身份和参数保持不变。即使人口余量后来恢复，
L2 不自行取消已接受的战略承诺。任务完成、暂停或取消均不
自动开放第二次扩建机会。`revoke_supply` 关闭授权、清除待接收
请求，并取消未完成的额外任务；不假设宿主在途指令被撤回。

## 4. 预算、Actor、原生反馈

额外 Pylon 等待时，L1 明确指定其优先于新的 Probe/Zealot
生产准入；既有在途生产、采矿和防御继续观察/运行。
这是优先级，不是提前扣款。准入后低优先级任务可使用共享
账本中的未占用资源。放置查询缺失、资源不足等可暂时阻塞，
直到明确期限；不通过重新创建任务来重试。

额外 Pylon 使用原有 `dispatch_build`：从现有采矿任务中
原子转派一个授权 Worker，保留至少一个活动矿工，重新检查
规则、成本、能力、可见性、位置、原生放置证据。不会在同帧
同时向该 Worker 发出独立采矿命令。原生建造启动且 Worker
空闲后，按既有规则返回采矿。建造者丢失、SDK 未调用、未确认
结果或截止帧沿用 Construction 的暂停语义。已验收的第一座
Pylon 证据不被覆盖；第二座独立保存 attempt/evidence/status。

验收仍需要新的 Pylon tag、位置匹配、ready、供能及实际
人口上限观察。玩家全局人口变化不是单建筑因果证明，
attribution 保持 Unconfirmed。共享 hold 释放是逻辑协调，
不是原生扣款/退款回执。撤权不凭空释放未确认支出。

## 5. 实验入口与参数

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
cd host-probe
cargo run --bin protoss-defense -- <installed-map-name> --supply-defense
```

需要 Rust stable/Cargo、可访问的 rust-sc2 Git 依赖、SC2 客户端
和已安装地图。`--initial-defense` 与 `--workforce-defense`
保留。新入口沿用 workforce-defense 的四 Probe、两 Zealot
和原始建造/防御授权，新增一个任务槽 ID 8：

- 当前余量 <= 4 时考虑扩建；
- 一座额外 Pylon，预算最多 100 矿物、0 瓦斯、0 人口；
- 原始建造授权 Worker，沿用原有 4–9 基地半径；
- 新任务期限 2688 loops，未来授权截止 12096 loops；
- 第一座 Pylon 和 Gateway 任务验收后才考虑扩建。

这些是作者选择的实验参数，未经过竞技优化。若 Gateway
长期不能验收，即使人口不足也不会触发额外任务；这是刻意
限制并发建造的原型边界，可能阻碍某些开局或 MOD。
额外 Pylon 等待时可能延迟 Probe/Zealot，未实现动态优先级
修订或抢占。没有完整对局、自动扩张或第三座 Pylon。

观察日志 `supply_facts`、`l1_supply_request`、`l2_supply_queue`、
`supply_decision`、`extra_pylon`、`budget_event`、`final extra_pylon`。
对照实验可用同地图、客户端、SDK revision、对手和步长比较
workforce-defense 与 supply-defense；记录人口受阻时长、
任务接受/暂停、建造者冲突、累计资源预留、实际单位数。
两模式差异是一个 L1 策略与授权切片，不是对 SkyLyn 全架构
的因果消融实验。尚未取得对局结果。

## 6. 验证与后续

新增 17 项 Rust 测试定义（16 项建造/人口测试、1 项军事共享
预算测试），累计 177 项。覆盖无 L1 请求不建造、独立任务、
新鲜观察、重复/过期请求、未知/充足人口、当前供能、未完成
Pylon、授权范围、预算与 Actor 排他、SDK 未调用、失去建造者、
撤权与晚到证据、截止帧、与 Zealot 的共享账本。

当前环境仍缺 rustc/Cargo；Rust 编译和测试、原生 SDK 编译
BLOCKED，SC2 runtime NOT_RUN。Python 验证器测试独立运行。
本版验证证据位于 `validation/local-alpha09/`，历史报告
仅对应各自源码。C0 设计映射草案；C1 UNTESTED；
C2 BLOCKED；E1/E2 UNTESTED。

下一优先事项是取得真实 Rust 编译及原生运行证据，修正 SDK
和契约实现问题，再考虑多次人口承诺、明确战略修订/替代、
瓦斯与科技、持续军队生产及完整对局。不能用源码规模或
测试定义数量替代真实验证。
