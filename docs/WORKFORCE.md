# Alpha 08 / SC2-P06b-1：持续经济与有限生产承诺

## 1. 目的与边界

本切片验证一个跨引擎的 SkyLyn 关键命题：L1 可以一次给出有边界的
生产承诺，L2 在后续观察中保持任务身份、部分成果和资源占用，
将新获授权的实体纳入既有经济任务，L3 继续独立选取局部目标，
L4 不取得新的战略决策权。

保留 Alpha 07 的单次 Probe 模式及所有历史测试。新增可选的
`BatchPolicy` 和 `WorkforceGrant`，不引入第二个生产账本、
新的原生命令入口或全局自动控制所有自有单位的策略。
本版不等于完整对局 Bot，不修改 SkyLyn v1.0 冻结规范。

## 2. 职责及契约

| 责任 | 具体实现 | 相关不变量 |
|---|---|---|
| L0 | 既有规则、可用能力、当前 Nexus 与合法 Probe 观察 | KNOW-03、KNOW-05、AUTH-05 |
| L1 | `Decision` + `BatchPolicy`，固定设施、数量、单次/累计预算、期限 | DEC-01、DEC-02、DEC-03 |
| L2 | `Production` 持续任务、`Session` 共享账本、未来成员授权与排他分派 | TASK-01、TASK-02、TASK-03、RES-01、RES-03、RES-04 |
| L3 | `Mining` 的每个 Worker 独立选择矿点，保留局部目标 | ACTOR-01、ACTOR-02、ACTOR-04 |
| L4 | 既有 `CommandSink`，逐次重新准入、反馈与观察 | AUTH-02、AUTH-04、EXEC-01、EFFECT-01、EFFECT-02 |

表为 C0 设计映射，不是合规证明。生产设施不虚构 L3 自治，
L2 直接向 L4 委托实际生产。未来单位的授权来自显式
`WorkforceGrant`，不是 L1 的生产决定或原生所有权本身。

## 3. L1 生产承诺

`Decision` 保持原来的固定 Nexus、单次预算和总期限。
`BatchPolicy` 是对该同一任务的显式扩展：

- `count`：累计接受的不同 ready Probe tag 数，1–16。
- `total_budget`：所有准入尝试成本的累计上限，矿物、瓦斯、人口
  三个维度独立。累计人口是逻辑预算，不是同时占用的人口。
- `attempt_timeout`：每次准入后等待证据的最大观察时间。
- `WorkforceGrant`：指定 production task、固定 producer、
  mining task 以及累计可授权新 Worker 数，允许为零。

必须在第一次观察 step 前启用，不能在运行中偷偷修改。
无自动补员目标、无失败重试、无生产设施替换、无无限支出。
原生入口的固定优先级仍是 Pylon、Probe、Gateway、Zealot；
高优先级等待可能延迟 Gateway，这不是已优化的竞技策略。

## 4. L2 生产状态与证据

```text
Waiting
  -> reserve + admit -> Running
  -> matching order observed in a later frame
  -> one new ready tag observed after that order frame
  -> fixed ready Nexus idle, no Probe order
  -> accept acquisition, reconcile hold
  -> Waiting (remaining count) / Completed (target reached)

Running -> Paused (loss / ambiguity / timeout / revoke / no SDK call)
Waiting -> Paused (deadline / budget cap / loss / revoke)
Waiting or Running or Paused -> Cancelled (explicit cancellation)
```

仅允许一个未解决的尝试。下一次准入前必须有上一笔接受证据，
共享 `budget::Ledger` 也必须允许新预留。上一笔预留的释放和
下一笔预留可以发生在同一观察帧，分别记录 `Released`、
`Reserved`，不重复消费同一银行快照。

匹配订单必须在 SDK 返回之后的独立观察帧出现，且 Nexus
ready、非 idle、报告 Probe 订单。候选 tag 必须首次出现在
严格晚于该订单证据的帧；更早或同帧的新 tag 不进入候选。
每次接受仅一个候选，仍可见且 Nexus 已空闲、没有 Probe 订单。
多候选、候选消失、超过期限均不猜测成功。候选消失后重现
不能恢复原尝试。已见 tag 不再作为后续新候选。

这比 P01 单次世界目标更严格，但仍是**观察关联**。
不证明 Probe 来自指定 Nexus，不证明 AI 导致了产出，也不证明
SC2 接受了 SDK 调用。宿主跳帧可能漏掉订单，真实成功也可能
被保守判为未确认。`Acquisition` 保存编号、世界证据、尝试、
成本，归因为 `Unconfirmed`。

`BatchProgress` 分开报告目标、累计接受数、当前观察到的已接受
ready tag 数、累计准入次数、累计准入成本。当前 tag 观察不是
已证明的存活/身份连续性。撤权、损失、取消、超时保留历史；
未解决的尝试保留其预算预留，晚到新 tag 记为 `late_seen`，
不恢复任务、不自动退款。明确未调用 SDK 释放逻辑预留，
但累计准入成本仍保守计入 L1 上限。

当前资源不足是等待；已知规则成本超出单次或累计预算时，
本模式暂停未完成承诺，不自行减少目标或换设施。
预算未知、能力未知或暂不可用继续报告阻塞，等待后续观察
或期限。原有 P01 单次模式的验收语义保持不变，另加强
idle 与 Probe order 同时存在时的准入拒绝。

## 5. 新 Worker 加入既有经济任务

`Session::observe_workforce` 仅在当帧新增接受证据时处理一次。
检查累计授权额度、退休 tag、已有 grant/claim、当前合法
Worker 观察、固定基地、局部半径和经济任务仍 Running。
通过后同步写入 Mining 成员、grant、claim；不在这些更新
之间调用 SDK。原始 `Decision.workers` 仍是固定初始集合，
动态成员由 L2 的 roster 管理。新成员只获得采矿权限，
不进入 `build_grants`，不允许其建造或战斗。
既有非空闲原生订单不覆盖；后续采矿仍走原有 L3/L4。

`WorkerEvent` 记录 Granted、LimitReached、IdentityConflict
或 MiningRejected，逐帧报告并保存到 Session 历史。
累计新授权数不因撤权、丢失而补充；`active_new_workers`
仅统计当前持有有效 mining claim 且成员 Active 的新 Worker。
已暂停/取消的采矿任务不自动复活；未获授权的单位不受控。
生产撤权不会隐式撤销独立的已授权采矿成员。
当前还没有单独撤销未来授权策略的 UI；可取消生产、取消
采矿或撤销已知 tag。原生交互式部分托管仍未验证。

## 6. 运行方法

在项目根目录，Python 3.11+：

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
```

需要 Rust stable/Cargo 和可访问的 SDK Git 依赖。
编译成功后，SC2 客户端及地图准备好，在 `host-probe/`：

```sh
cargo run --bin protoss-defense -- <installed-map-name> --workforce-defense
```

原来的 `--initial-defense` 仍运行单次 Probe 实验。
新入口明确授权最多 4 次顺序 Probe 准入、累计 200 矿物、
0 瓦斯、4 逻辑人口，最多 4 个接受的新 Probe 进入采矿。
固定 Nexus；总期限 8064 game loops，每次尝试 1120 loops。
其他 Pylon/Gateway/Zealot/防御策略保持 Alpha 07。
这些是暂定实验参数，并非用户确认的正式策略或最优开局。

记录完整日志、客户端/SDK 版本、地图、对手及 replay（若有）。
`workforce_progress`、`workforce_event`、`budget_event` 和
`final workforce` 是本版新增观察入口。不能把 SDK 返回、
匹配订单或采矿收入增长直接作为 AI 因果证明。

## 7. 证据与验收

本版新增 25 项 Rust 测试定义（23 项 workforce 集成测试，
2 项与建造共享账本/授权隔离测试），累计 160 项。
覆盖持续计数、单次/累计预算、同帧释放/预留、暂时资源不足、
部分成果保留、撤权/取消/丢失、候选歧义、旧 tag、晚到结果、
无 SDK 调用、采矿授权额度、局部范围、原生订单保护、
新 Worker 不获得建造权限、非法/过期观察等。
它们是待执行的回归测试，不是已通过的 C1 结果。

`validation/local-alpha08/` 是本版验证器的实际运行证据；
`validation/local-alpha07/` 是旧版历史证据，其源码哈希
对应 Alpha 07，不应拿来证明 Alpha 08。

当前作者环境无 rustc/Cargo，尝试访问 Rust 官方分发站点
亦遇到 DNS 解析失败。Rust 核心测试、演示、SDK 编译仍
BLOCKED，SC2 runtime NOT_RUN。Python 验证器 8 项测试
已执行通过。C0 映射草案；C1 UNTESTED；C2 BLOCKED；
E1/E2 UNTESTED。不能根据测试定义数量推断通过率。

## 8. 后续工作

优先实际编译纠错、固定 rust-sc2 revision、运行 P01–P06b-1
并核查真实订单和生产/资源观察。下一切片计划引入 L1 的
有限战略更新、人口约束与第二个 Pylon 的显式建造承诺，
再推进瓦斯、持续军事生产、扩张和完整对局。当前没有实现
通用生产队列、人口自动扩容、策略重新规划、跨种族适配、
原生在途指令终止、通用未确认支出回收或 E1/E2 对照结果。
