# SkyLyn-SC2 V1.0 / 第一版完整神族 AI

Status: proposed implementation plan, not completed research evidence.
状态：开发计划，尚未通过实机验收；禁止把编写的代码、通过的契约测试和真实胜率混为一谈。

## Goal / 主线目标

从标准神族开局自主运行至 SC2 Host 判定胜负；首个里程碑击败 Medium
神族 Computer。建议在至少三张地图累计 30 场标准 PvP 达到至少 80%
胜率后进入 V1.0 发布评审（此门槛是建议，不是冻结规范）。所有失败、
崩溃、超时必须计入总分母。还要独立验证核心不变量，胜率不能抵消越权。

首轮起只使用同一套 standard-match AI 作为主线实机验收；
地图、种族、难度、种子、速度属于环境配置，不选择经济、防御、进攻模式。
契约/单元/探针测试保留作为辅助，不作为 AI 主线版本目标。

## Roadmap / 预计 10 轮开发 + 3–5 轮实机修正

| 轮 | Version | Work / 工作 | Integrated acceptance / 标准对局验收 |
|---|---|---|---|
| 1 | 15.1 | Unified match, continuous L1 and L2 ledger / 统一对局与持续决策 | 循环任务、预算和 Actor 排他、基本作战；首次标准对局 |
| 2 | 15.2 | Economy / 持续采矿、瓦斯、探机、多基地与重建 | 分矿真实开出；探机饱和转移、资源不足可恢复 |
| 3 | 15.3 | Tech graph / 科技依赖、研究、升级优先级 | 实际研究完成，战局改变时切换科技路径 |
| 4 | 15.4 | Production / 并行设施、折跃门、灵能、折跃单位 | 多设施生产，升级转换与折跃真实观察 |
| 5 | 15.5 | Army roster / 基础、机械台、星门、高级科技 | 随对局需要生产追猎、狂热、不朽、巨像、航母等 |
| 6 | 15.6 | Intelligence / 侦察、地图知识、敌情记忆 | 不依赖人工坐标，观察与历史推断可分辨 |
| 7 | 15.7 | Strategy / 进攻、防御、骚扰、撤退、重分配 | 自主选择并改变任务，非启动模式切换 |
| 8 | 15.8 | Skills / 主动技能、组合机制与局部微操 | 技能在正常对局中按条件使用；逐项记录 |
| 9 | 15.9 | Integration / 多任务协调、性能、稳定性 | 五层持续闭环、遗留能力迁移、资源恢复 |
| 10 | Beta 1.0 | Full-match acceptance / 综合验收 | Medium PvP 真实胜局及失败复盘，确认能力覆盖 |
| 11–15 | Beta → V1.0 | Live fixes / 实机策略优化与回归 | 固定版本、地图/种子/敌方/运行速度、完整样本；建议 80% 胜率 |

轮数为规划预算，不是承诺；真实对局往返决定调试轮数。实际测试机器
须提供 Rust 及本地 SC2。种子尚未从 current runner 显式固定，应在
正式多场实验前解决，不能当作已实现可复现配对。

## V1 capability matrix / 首版能力清单

| Domain | Expected coverage / 验收能力 |
|---|---|
| 经济 | 矿物/瓦斯分配、补人口、连续探机、开分矿、饱和转移、被打后重建 |
| 建设与科技 | 完整有效的神族科技前置、灵能、升级与研究、按战略选产能、光炮/电池等 |
| 生产 | Gateway/Warp Gate、Robotics Facility/Stargate、单位选择、折跃点、人口/冷却/队列 |
| 地图 | 各可见候选、侦察敌方与分矿、地图探索、历史记忆标明时效 |
| 作战 | 探索、骚扰、正面进攻、防守、撤退、补员、动态 Team / Task 交接 |
| 技能 | Nexus (Chrono), Stalker (Blink), Zealot (Charge/自动机制), Sentry (Force Field/Guardian Shield/Hallucination), Adept (shade), High Templar (Storm/Feedback), Dark Templar (known upgrade-enabled skills), Archon merge, Observer/Prism mode and cargo, Immortal barrier (host passive), Colossus (thermal lance), Disruptor (Purification Nova), Phoenix (Graviton Beam), Oracle (Pulsar Beam/Revelation/Stasis), Void Ray (Prismatic Alignment), Carrier (interceptor mechanism), Tempest (rule-supported abilities), Mothership (rule-supported effects). 实际可用性按当前 Host 规则与授权检查，不可假设补丁版本所有技能均存在。 |
| 正确性 | 不重复承诺、不重复资源消费、不跨 Actor 越权、不伪造敌情与效果、不因失败任务停止思考 |
| 可评估性 | 胜负、失败分母、经济/生产/军力、已确认研究、观察与命令状态、任务失败原因、帧耗时 |

每轮必须明确哪些能力仅有 L0 绑定、哪些进入 L1 决策、哪些真正具有
L2→L3→L4 合法执行、哪些在本版本真实对局得到证据。
