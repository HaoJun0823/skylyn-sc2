# Alpha 15.1 — Unified Autonomous Match / 统一自主对局

**Status: source preview; native compile and live SC2 match UNTESTED.**
**状态：源码预览；原生 Rust 编译与 SC2 实机未验证。**

目标（维护者要求）：从现在起主线实机测试始终使用标准对局，先击败中等
Protoss Computer，再完善神族经济、扩张、科技、生产、折跃、作战和技能。
这不是对胜率或五层完全符合性的声明。冻结 v1.0 文档保持原样。

## 1. Run / 运行

Windows 国服保留原有 vendor 和 Attach 方式。启动选项：
`-listen 127.0.0.1 -port 5000 -launch -uid s2_cn`，进入客户端主界面后，
先执行 `快速查看效果.bat` 的 [8]（编译），成功后选择 [1]（标准对局）。
地图默认 LadderTest/AutomatonLE，难度默认 medium。新的 [1] 调用
`protoss-match.exe`，不是原来的固定双狂热者 `protoss-pvp.exe`。
日志保存为 `runs/match-*.log`，请完整保留（包括失败、超时）。

命令行（在已准备好国服 Attach 环境的本地机器）：

```bat
cargo test --locked
cargo build --locked --release --manifest-path host-probe/Cargo.toml --bin protoss-match
set "SC2PATH=D:/Battle.net/StarCraft II"
set SC2_ATTACH_PORT=5000
set SC2_ATTACH_MAP_DATA=1
set SC2_ATTACH_GAP=6
host-probe\target\release\protoss-match.exe LadderTest/AutomatonLE medium
```

无场景参数、手工进攻坐标或军团模式。在旧路径编译时不要把 legacy
Git readiness 检查当成 vendor 源码已编译的证明。实际构建必须成功。
现有 Cargo manifest / lock 版本仍是 alpha.14.9，避免未经 Cargo 验证
手工改写 lock；本轮源码里程碑及日志是 Alpha 15.1。

## 2. Responsibility mapping / 权责映射

| Layer | Entry / responsibility |
|---|---|
| L0 | `protoss-match.rs::observe/catalog/offers`：当前合法可见事实、实际数据表成本、能力、位置检查与候选；`World` 为只读投影。未观察区域不当成已确认敌情。 |
| L1 | `match_ai::Director::decide`：每次接受观察前形成有观察帧的经济/建设/研究/生产目标，选择 Guard/Scout/Attack/Retreat 目标。 |
| L2 | `match_ai::Match`：持续任务 ID、待确认尝试、共享资源预留、每 Actor 排他分派、可见部分效果与阻塞报告。 |
| L3 | `local_intent`：在分配给自身的一个任务下选择采集、移动、攻击或保持，不能创建战略任务。 |
| L4 | `NativeSink::invoke`：唯一新入口的 SDK 命令提交路径；复核当帧、实际身份、能力、位置、目标和成本。Host 才决定接受与效果。 |

新入口显式采用 FullOwnedParticipant（本局合法自主 Bot 参与者）授权：
不控制敌人，不声明支持玩家逐实体撤权；不伪造用户参与的批准。
标准地图候选起点/扩张坐标是探索候选，不是已确认敌方基地。
战斗命令使用可见合法目标或明确的地图目标；不读取敌人缓存。
每个回调每个 Actor 最多一次 SDK 调用。新工作使用新 ID，待确认
资源不会被同一帧再次消耗。ObservedOrder 仅证实观察到匹配订单，
不证实单位已到场；ObservedWorld 仅表示新的相关位置/类型或
升级效果已被观察到，不能绝对证明调用的因果归属。
NoCall、Unavailable、Timeout 不视为成功。适用范围不包括外部人机接管。

**迁移说明：** 新 Match 是标准对局组合根，不调用旧 Session 的互斥
defense/operation/portfolio 构造器。旧代码与专项测试保留，不能声称
旧 Session 的全部 epoch/handoff/graph/fleet 证据已迁移到新运行时。
下一轮应该继续将成熟能力接入 Match，而不是新增场景运行时。
当前新 runtime 只保留最近 2048 条终端 macro 记录；完整跨局 evidence
需要持续保留原生输出。L0/L2/L4 还有合并与复用工作。

## 3. Source scope / 本次源码范围

- 经济：重复创建 Probe 和 Pylon 任务，观察实际 Nexus 数量，尝试
  采气设施及矿工/采气工分配，允许候选分矿。并非成熟多基地饱和管理。
- 科技：基础 Gateway/CyberneticsCore，Forge/Twilight/Robotics/Stargate
  等规则映射；L1 后续需求驱动，不是每局必须照做的固定建造顺序。
- 生产：Zealot/Stalker/Immortal/VoidRay 等候选。WarpGate research/morph,
  warp Zealot/Stalker，RoboticsBay/Colossus 和 FleetBeacon/Carrier
  决策均已有源码入口但未编译、未实机验证。
- 作战：与资源分配并行的 Guard/Scout/Attack/Retreat，包含简单
  首次侦察与可见接触，尚无成熟骚扰、敌情长期记忆、危险评估或完整技能。
- 已识别但未支持所有单位的复杂机制：合体、装载/卸载、棱镜变形、
  传送、闪现、灵能风暴/力场、法术打断等不能因为名称映射而声称可用。
- 当前资源阻塞与观察延迟处理为初步规则。地面路径、扩张位置、
  游戏规则/能力 alias 及建造耗时需真实 host 验证。
- 战略只用简化兵力/基地威胁/人口信号；不保证能赢 Medium。
- 本轮的 7 项 Rust 合约测试定义已添加，未运行。原 Python 工具回归
  486/486 PASS，旧专项验收不能证明新 runtime 或战力正确。

## 4. Round acceptance / 本轮验收

1. 本机 `cargo test --locked` 与新原生 binary 编译成功。
2. 标准 PvP 不再依赖固定 defense mode / 指定任务数量终止。
3. 首个生产周期后能够创建新的 task ID；原生观察确认实际产物。
4. 经济、建筑、军事至少能够并行执行，资源不重复预留、Actor 不冲突。
5. 记录 `SKYLYN_MATCH_CONFIG/START/STATUS/CALL/TASK/END`。未从 Host
   获得终局时必须如实记为 crash/timeout/unknown。
6. 首轮对局的主要价值是定位真实瓶颈；胜负皆保留，下一轮先修复
   无法开局、指令未受理、人口/经济停滞、任务循环中断等问题。

后续研发路线见 [V1.0 roadmap](V1_0_MATCH_ROADMAP.md)。
