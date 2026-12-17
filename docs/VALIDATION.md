# Alpha 10 当前验证

见 [TRACE.md](TRACE.md) 和 `validation/local-alpha10/`。下文为历史记录，不作为 Alpha 10 编译或合规证据。

---

# Alpha 09 当前验证

见 [SUPPLY.md](SUPPLY.md) 和 `validation/local-alpha09/`。下文为历史记录，不能作为 Alpha 09 编译或合规证据。

---

# 历史记录提示

下文对应 Alpha 07。Alpha 08 当前说明及验证结果见 [WORKFORCE.md](WORKFORCE.md) 和 `validation/local-alpha08/`。旧版报告不得作为新版编译或合规证据。

---

# Alpha 07 / SC2-P06a：运行验证与执行可靠性

## 1. 本版边界

P06a 先完成验证工具、资源账本审计和战斗退出后的观察。
不新增种族、完整对局战略、扩张或自动恢复政策，不改变冻结的
SkyLyn v1.0 研究规范。所有新增 Rust 测试仍需实际执行。
本版的 Python 验证工具可以独立运行，不依赖 SC2。

## 2. 修订的契约映射

| 责任 | 实现 | 对应不变量 |
|---|---|---|
| L2 资源预留及释放 | `budget::Event`, `StepReport::budget_events` | RES-01、RES-04、EFFECT-01 |
| L2 固定设施身份 | `Session::reconcile_budget` | RES-03、RES-04、EFFECT-02 |
| L2 成员上限及暂停 | `Defense::settle_members` | TASK-02、TASK-03、RES-01、RES-03 |
| L0 合法观察 / L2 退出记录 | `ResidualObservation` | AUTH-04、AUTH-05、KNOW-03、RES-04 |
| L4 原生指令关联 | 独立的 0.125 点位容差 | EXEC-01、EXEC-03、EFFECT-02 |

此表是 C0 映射增量，不是合规证明。

### 资源账本

`Reserved` 记录逻辑预留的 task、cost 和 admitted_frame。
`Released` 记录相同预留及原因：`NoSdkCall`（未调用 SDK，包括
准入失败）或 `ObservedReconciliation{evidence_frame}`（后续观察
满足已有保守释放条件）。每次成功的 Session step 返回当帧事件，
之后清空事件缓冲。原生防御适配器逐项打印预算事件，不受周期
状态日志的采样频率限制。事件不是宿主扣款、退款或接受回执。

修复 Probe 预留的释放条件：当前 Nexus 必须是原固定设施、
ready、idle、没有观察到 Probe 生产指令，且其 tag 未被退休。
另一个空闲 Nexus 或退休 tag 重现不能释放该预留。原有
Probe 世界目标仍是观察到一个新 Probe，不是固定设施的因果产出。
未确认支出可能长期保留；没有自动退款、重试、原生动作错误
关联或跨任务释放。建造及 Zealot 既有保守释放规则保持不变。

### 战斗任务退出

`Member.residual` 保存退出后的最近一次合法 tag 观察：

- `MatchesLastCall`：与最后一次 SDK 返回的动作相符，来源未确认。
- `IdleObserved`：该帧观察到空闲，不证明宿主取消或未来不会执行。
- `OtherOrder`：其他或不能关联的指令，不覆盖它。
- `NotObserved`：未观察到该 tag，不证明死亡或旧指令已经终止。

撤权、取消、暂停、成员丢失后，继续读取宿主已经提供的合法
自有单位观察；不主动查询隐藏状态，不发 Stop，不重新授权，
不将后续伤害计入已退出任务。基地丢失或到期的当帧也记录
退出观察。历史尝试及原先最后观察到的指令保留。
tag 重现不证明实体身份连续性。这里只保存最新退出样本，
周期及最终日志不是逐帧完整回放。

另将移动指令关联容差与抵达容差分开：抵达仍为 1.0 地图单位，
指令关联容差暂设为 0.125。后者是工程选择，需实机确认 SDK
坐标精度；相同指令仍可能来自玩家，不能证明 AI 因果。
当累计战斗成员额度已用尽且没有活跃成员时，即使军事生产
尚未结束，也暂停防御任务，不让它虚假等待未来可用成员。

## 3. 自动验证

需要 Python 3.11+、Rust stable/Cargo；原生编译还需要能获取
rust-sc2 Git 依赖及其传递依赖。无需 Python 第三方包。
从解压后的 `skylyn-sc2/` 根目录执行：

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
```

Windows 若 `python` 不可用，使用 `py -3`。
`--scope core` 只运行核心检查（默认），`--scope native` 只运行
原生编译，`--scope all` 运行三项：

1. `cargo test --offline`
2. `cargo run --offline`（核心移动契约演示，不是 SC2 对局）
3. `cargo check --manifest-path host-probe/Cargo.toml --bins`

`--out runs/my-check` 指定新目录；不覆盖既有目录。
`--timeout 600` 是每条 Cargo 检查的超时秒数，可按网络和机器调整。
工具记录实际命令、退出码、原始 stdout/stderr 合并日志、日志哈希、
源码哈希、工具版本和存在的 Cargo.lock 副本。若 native lock 中
解析到 rust-sc2，记录其 source（通常含实际 Git revision）。
Cargo 可能生成或更新 lock；这不是自动固定 SDK revision。
运行超时只代表检查未完成，需检查可能残留的子进程。

退出码 0 = 所选检查均返回 0 且源码清单未变；
1 = 至少一个检查返回非零；2 = 阻塞（缺工具、超时、无法启动、
源码变化或无法写入报告）。`PASS` 仅指所选命令退出状态，
不表示全部 C1 契约或 C2 实机合规。网络或依赖解析错误也可能
表现为 Cargo 非零退出，需查看原始日志定位。

两个 GitHub Actions 工作流分别运行 core/native 检查，
并在成功或失败后尽量上传验证目录。当前未连接远端仓库，
未实际触发这些工作流。

## 4. P01–P05 实机验收清单（尚未运行）

首先确认本机 SC2 客户端、地图和 rust-sc2 运行环境。完成核心
测试与原生编译后，使用标准本地对局，禁止调试生成单位或隐藏
观察。记录客户端版本、地图、对手、实际 SDK revision、源码
哈希、命令和完整日志。以下是实验判据，不是已取得的结果。

| 场景 | 入口 | 必须检查的证据 |
|---|---|---|
| P01 | `protoss-slice` | 固定 Nexus、调用、后续订单/新 Probe、未确认归因 |
| P02 | `protoss-economy` | 两个独立采矿成员、合法矿点、持续采矿、撤权无新指令 |
| P03 | `protoss-construction` | 预算互斥、Probe 交接、Pylon 开始/完成、灵能和人口 |
| P04 | `protoss-military` | Pylon/Gateway 依赖、两次 Zealot 获取、显式未来授权 |
| P05 | `protoss-defense` | 个体集结、局部接敌、可见目标、指令关联、退出残留观察 |

各旧入口的参数见对应版本文档及其 `main`。本版 P05：

```sh
cd host-probe
cargo run --bin protoss-defense -- <installed-map-name> --initial-defense
```

Wine 环境按原有 `--features wine_sc2` 参数运行。
退出游戏后保存日志和 replay（若宿主生成）。原生编译成功不
等于运行成功；自然对局未出现某个故障条件时，该条件仍是
UNTESTED。现有撤权等故障注入主要在 Rust mock/集成测试中，
尚无交互式原生撤权测试入口。不能用模拟证据代替实机证据。

## 5. 当前证据和开放问题

`validation/local-alpha07/` 是本次作者环境实际运行的验证报告。
Python 验证器测试执行成功；其中的模拟子进程测试只验证报告
逻辑，另有真实 Python 子进程日志测试。Rust 工具链不存在，
核心测试、演示和原生编译均 BLOCKED，SC2 runtime NOT_RUN。
135 项 Rust 测试定义包含本版新增 10 项；均未执行。
C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。

已知缺口：未固定 SDK commit，尚无 native acceptance/错误的
精确关联、通用未确认支出回收、完整物理范围约束、在途指令
终止验证、完整对局策略及跨种族适配。仍需编译纠错和实机日志。
P06b 在获得上述证据后再推进长期经济、持续生产和战略调整。
