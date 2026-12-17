# Alpha 12.7 Combined Defense Preview

**Scope:** source and regression tooling continuation of Alpha 12.6 loss-evidence-v3.
This is not an accepted Alpha 12.6 build, a competitive match bot, or Alpha 13.

## 实现变化

| 责任 | 本轮实际变化 | 不越权的边界 |
|---|---|---|
| L0 Interpretation | 共用 native combat adapter，过滤合法可见目标、可用能力及候选点；记录 Gateway order/idle 与 ready Zealot | 不分派成员、不创建战略 |
| L1 Decision | 独立可选的 military-defense 场景：固定 Nexus、防御半径 14、最多 4 名成员、截止 16000 loops | 不自动扩大战略、不新增进攻任务 |
| L2 Coordination | 累计 Gateway 注册集合；当前已接受观察核验；同一 Session 共享矿物/气体/人口；将已取得且已授权的 Zealot 交给防御任务 | 不因死亡或撤权补充第三座设施、不把名册当 Actor |
| L3 Actor | 复用既有每名 Zealot 独立选择 rally、目标、接近点、攻击与停止的规则 | 只服务当前活动任务，不共享他者能力 |
| L4 Execution | 两个宿主使用同一 native combat adapter，所有调用仍由 Session dispatch；逐步记录调用与观察效果 | SDK 返回不等于原生接受，效果不能宣称因果 |

## 修复依据

1. Alpha 12.6 用当前 bound 集合长度判断最多两座 Gateway。撤权或缺失
   会移除集合成员，错误开放第三座设施；若旧 attempt 保持隔离 hold，
   甚至可能破坏并发上限。enrolled_gateways 记录累计注册，
   bound_gateways 只表示当前仍在有效范围内的设施。
2. authorize_additional_gateway 原先仅比较 frame 和调用者提供的
   Gateway 状态。现在与 Session 保存的最新已接受 Gateway 快照比较。
   相同帧的未观察标签或篡改位置/能力不能获得授权。
3. 老版 trace_audit 错把生产 Attempt 身份限制为 military 模式。
   但真实 protoss-defense 也经相同 Session 生产 Zealot。所以 v3+
   全模式 Zealot 都必须携带 Attempt；v1/v2 旧非军事日志仍保留回放。
4. 老并行 Rust 夹具在 primary Gateway 尚未绑定时提交 additional
   授权，与冻结约束矛盾；夹具现在先接受 ready primary 观察再授权。
   旧 loss 正例在 peer 已 idle 后才出现 tag，也仍处于 lost 候选窗口；
   不满足独立证据。正例改为真实顺序可表达的交叠、错开窗口，
   保留同帧 loss/peer completion 必须隔离的负例。未修改规则来迎合测试。

## 新宿主模式（仅本地 SC2 API）

    python tools/experiment.py --map "YourInstalledMap" --mode military-defense
    cargo run --manifest-path host-probe/Cargo.toml --bin protoss-military -- "YourInstalledMap" --military-defense

实际地图名、SC2 客户端及 Rust/Cargo/rust-sc2 依赖需自行准备。
初始化仍是一个 Probe 尝试、一座初始 Pylon、第二座 Gateway 承诺、
一次额外 Pylon 策略、至多四次 Zealot 生产尝试。新防御任务 ID 9，
独立授权；生产任务 ID 5、Team ID 6、第二 Gateway ID 7、额外 Pylon
ID 8 均不变。旧三种 military mode 仍仅生产与 Guard，未注入战斗。
旧 single-Gateway defense 也使用提取的共享适配器。

## Trace schema v4

v4 保留 v3 事件、快照和累计 loss 记录，每帧附加：

- observed_gateways：合法观察中的 Gateway tag、idle、zealot_order；
  observed_zealots：当前 ready Zealot tag（不等于授权）；
  enrolled_gateways 与 bound_gateways：累计和当前集合。
- 每个军队 Attempt：evidence_limit、order_frame、
  completed_frame、累计 candidates、accepted
  （tag/frame/attribution）。必须有先前观察 order，
  再在界限内观察 idle 转换及唯一候选，结算证据与 hold 释放相符。
- calls[].action：combat 时 move/attack/hold，其余 null；
  combat_effects：task、actor、admitted_frame、action、
  effect 和 UNCONFIRMED attribution，效果发生于 step.frame。
- 审计独立重放当前观察、累计槽位、候选单射、同一 tag 不重复取得、
  lost 仍可能产生候选时禁止 peer 伪结算、战斗效果对应上一已返回
  combat call 且 Actor 仍被观察到。这里是对日志内部一致性的重放，
  并非签名日志或重新运行原生游戏。
- v4 loss 额外要求 peer 在 loss 前已交叠，拥有独立待结算身份及保留
  lost hold。后续不相干的新尝试不能替代 peer。
- combined-defense 通过条件：预检/进程/完整审计通过，
  某个确实返回过的重叠 Attempt 对均独立结算，且这同一对
  所取得的两个不同 Actor 后来都有 Move（MovedCloser/Arrived）
  或 Attack（TargetHitsDecreased）的观察效果。Hold 及仅 SDK 返回
  不算推进。若没有这些场景，实验为 BLOCKED，不虚报成功。

## 证据与限制

- Python 83 项实际执行通过，包含新 v4 正负合成夹具和组合实验门。
- Rust 核心与原生 SDK 尚未编译；本机未找到 rustc/Cargo，SC2 未启动。
  Rust 测试定义不等于已通过。参照 validation/alpha12-7 的原始日志。
- 未验证 SDK 版本、地图放置、路径、动态障碍或真实战斗。
- 该规则对并行生产严格保守：同一观察中两个厂完成但无法唯一归属
  时保留隔离，不臆造原生归因；若真实 loss 的两个窗口重叠，peer
  也可能无法结算，属于已知证据能力限制。未把 tag 缺失当物理死亡。
- Trace v4 仍不记录全部原生观察、完整路径、动作错误关联或玩家
  输入；目标失去可见性不等于击杀，命令边界不保证物理围栏。
- 未新增主动远征、敌方基地目标、跨区域召回、种族通用策略或胜率评价。
  本次把已有的防御 Actor 接入 Alpha 12.6 并行组合，不提前声明 Alpha 13。

## 后续验收顺序

1. Rust stable/Cargo 环境：core tests/demo、native bin compile，
   固定 Cargo.lock 与 SDK revision，保存原始证据。
2. 用同一地图、预算与规则分别跑 military-parallel、military-no-call、
   military-loss、military-defense。保留 BLOCKED 及失败日志。
3. Alpha 13：新增 L1 明确主动目标和撤回条件；L2 管理进攻任务的成员
   交接、暂停/撤销与部分成果；L3 只规划局部行动；L4 核验真实规则，
   同时扩展 trace 和实际实验。研究规范版本继续冻结。
4. E1 在相同规则/观察/目标/预算下做 Actor 自治与非自治对照；
   E2 仅在已有充分证据后比较领域迁移成本，不声称跨领域通用性。
