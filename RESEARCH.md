# SkyLyn 研究计划与论文方向

研究工作稿 v0.1 · 2026-12-16

本文服务于将 [设计纲领](MANIFESTO.md) 转化为可证伪的研究。
不保存对局记录、运行日志、训练数据、实验结果数据库或各实现的迭代历程。
未完成的研究以假设和计划表述，而不以结论表述。

## 1. 拟议论文

**中文题目**

天翎：面向无障碍与人机协作的规则驱动分层自主行动架构

**English title**

SkyLyn: Rule-Grounded Hierarchical Agency for Accessible and Cooperative Game AI

**摘要（拟稿，非已发表摘要）**

实时游戏中的参与能力受限于操作负担、决策延迟与多实体协作的复杂性。
本文拟研究 SkyLyn，一种以无障碍为起点、面向人机合作的分层自主行动架构。
该架构将规则解释、全局决策、任务协调、实体自治与原生执行分为五种职责，
通过有效规则及当前状态解释个体能力，并以持续任务承诺组织异构实体合作。
其中，调度层持有全局任务和资源承诺，行动实体保有局部规划权；
宿主授权和可观察效果约束执行。研究拟通过实时战略游戏的复杂协作任务、
未见 MOD 配置及不同类型游戏的迁移实验，检验该设计能否降低操作负担、
减少个体与全局计划间的冲突，并在保持公平观察及实时约束的前提下实现可复用性。
本稿提出设计与验证方法，不预设实验结果。

**Abstract (working draft)**

Participation in real-time games can be constrained by physical input demands,
decision latency, and the complexity of coordinating heterogeneous entities.
We propose SkyLyn as a research architecture for accessible, cooperative game AI,
separating rule interpretation, global decision-making, task coordination,
individual actor autonomy, and native execution. Capabilities are interpreted
from effective game rules and available observations rather than fixed
entity-specific rankings. Coordination maintains task and resource commitments,
while individual actors retain authority over local methods. Host permissions
and observed outcomes constrain execution. Planned studies examine accessibility,
modification robustness, multi-actor cooperation, and transfer across game
domains. This draft presents design principles and an evaluation program;
it does not claim completed empirical validation.

**关键词 / Keywords**

游戏无障碍；人机协作；分层自治；规则解释；多实体任务协调；跨游戏复用  
Game accessibility; mixed-initiative interaction; hierarchical autonomy;
rule-grounded capabilities; multi-actor coordination; cross-domain transfer.

## 2. 研究问题与候选贡献

- **RQ1 — 无障碍行动能力**：完整托管加可选择委托，是否能降低物理输入负担，
  同时维持玩家对目标与参与方式的控制？
- **RQ2 — 规则解释**：机制级解释相对固定单位标签和分值，
  是否能够更稳健地处理未见单位与已有机制的新组合？
- **RQ3 — 分层分权**：L2 宏观协调加 L3 个体自治，
  相对集中控制是否改善异常条件下的任务恢复、协作成功率和资源冲突？
- **RQ4 — 复杂行动组合**：原子 Task 与具有跨阶段承诺的复合计划，
  在相同任务、信息和资源限制下分别有哪些成功条件与维护成本？
- **RQ5 — 决策源解耦与迁移**：本地策略与延迟不同的高层决策源，
  是否可以复用低层能力；RTS 抽象能否在另一游戏类型成立？

候选贡献是上述机制的联合设计及其权责边界，而不是声称分层规划、
行为树、任务分配、规则推理或人机协作由 SkyLyn 首创。
理论命题、算法改进、工程贡献和用户研究结论应在论文中分开呈现。

## 3. 与既有研究的关系

以下是相关工作入口，不是完整系统综述，也不是新颖性审查。

| 方向 | 需要比较的问题 |
|---|---|
| Mixed-initiative interaction | 玩家委托、系统主动性、人工控制与辅助成本 |
| Hierarchical task planning | 复合任务、方法选择、依赖表达与计划复杂度 |
| Multi-agent / multi-robot task allocation | 异构能力匹配、任务所有权、资源冲突与局部自主 |
| General game playing | 规则描述可用性、未见机制与跨游戏迁移边界 |
| Behavior trees / GOAP / utility AI / hierarchical RL | 可作为职责内部的实现方式；比较宏观与局部的分权，而非只比较算法名称 |

初始可核对文献：

1. Horvitz, E. (1999). *Principles of Mixed-Initiative User Interfaces*. CHI.
   [作者机构研究页面](https://www.microsoft.com/en-us/research/publication/principles-mixed-initiative-user-interfaces/)。
2. Erol, K., Hendler, J., & Nau, D. S. (1994). *HTN Planning: Complexity and Expressivity*. AAAI.
   [会议出版页面](https://aaai.org/papers/01123-aaai94-173-htn-planning-complexity-and-expressivity/)。
3. Genesereth, M., Love, N., & Pell, B. (2005). *General Game Playing: Overview of the AAAI Competition*. AI Magazine.
   [AAAI 期刊书目](https://ocs.aaai.org/Magazine/bibliography.php)。
4. Gerkey, B. P., & Matarić, M. J. (2004). *A Formal Analysis and Taxonomy of Task Allocation in Multi-Robot Systems*. The International Journal of Robotics Research, 23(9), 939–954.
   [DOI: 10.1177/0278364904045564](https://doi.org/10.1177/0278364904045564)。

正式投稿前应进一步检索游戏无障碍、辅助控制、层级智能体与开放规则环境研究，
查阅正文并形成差异分析；不以初始书目证明原创性，也不直接引用未核验的结论。

## 4. 假设与可证伪实验

所有实验使用完整可运行的系统。消融研究只替换一个职责的实现或限制相应能力，
不要求某一层独立玩游戏。具体样本、版本、阈值和统计方法由领域实现的实验协议确定，
并在观察最终结果前记录。

| 假设 | 对照与压力条件 | 关键评价 |
|---|---|---|
| H1：可选择委托降低操作负担 | 手动、部分托管、完全托管；相同游戏目标 | 操作次数、操作密度、任务完成、主观负担、参与感、控制感 |
| H2：规则解释提高 MOD 适应性 | 固定标签/评分与规则解释；未见类型、规则修改、动态状态 | 能力判断准确性、未知识别、错误命令、适配工作量 |
| H3：个体自治改善恢复 | 集中式候选/路线分配与 L3 自主；障碍、失效、延迟、资源丢失 | 完成率、恢复时间、任务冲突、行动频率及资源等待 |
| H4：持续承诺改善复合任务 | 无持续资源保护的任务组合与有承诺的复合计划 | 完整结果成功率、资产保护、阶段等待、终止后资源释放 |
| H5：高层与低层的延迟解耦有效 | 本地策略与有可控延迟的决策源；保持同一低层机制 | 决策到行动延迟分布、帧预算违规、过期指令、任务效果 |
| H6：框架能够迁移 | RTS 与至少一个非 RTS 领域；比较迁移前后契约和领域代码 | 必须修改的通用契约、领域特化量、新增机制解释工作与行为正确性 |

H1 若只通过自动胜率而未检验真实玩家，不足以成立。
H2 若需要为每个未见单位补写身份特例，或把不理解的机制归入默认已知，
则不能声称实现了规则驱动泛化。H3、H4 若需要牺牲授权或个体能力真实性
才能获得优势，不能据此支持架构主张。H5 不是要求孤立 L3 在系统停止后仍继续运行。
H6 若只能迁移名称或文件结构、必须重写全部关键职责，则仅说明概念可描述，
而非通用实现已得到验证。

## 5. 基准情景与反例

### A. 异构能力隔离

同一协作目标由飞行实体与地面实体承担，环境含不可越过的地形。
检查是否错误使用能力并集；再加入真实运输条件，检验协调层是否能够
在不改变个体能力定义的前提下组织可行合作。
增加一类需要状态切换的混合能力实体，区分潜在能力与当前可用能力。

### B. 复合目标：取得、转换与运回

以 RA2 占领敌方建造场并回收 MCV 为实例。
围绕清障、运输、掩护、占领、身份转换、返回建立事件与效果定义。
逐项注入工程师迟到、掩护丢失、目标出售或摧毁、通路失效、权限撤销等条件，
比较完成、重规划、终止和资源释放是否符合约束。
任何中间阶段的成功不等于整体成功。
完整领域复现方案、地图、seed、replay 和结果放在领域仓库。

### C. 可选择委托与高层延迟

改变委托范围、操作资源与高层决策延迟。在完整系统中测量自主行动的实时性，
明确区分意图产生、调度、提交、实际执行和效果观察的时间。
测试过期目标及授权失效后是否停止产生未经许可的命令。

### D. 非 RTS 的迁移

Minecraft 的单角色采集、移动和建设可用于检验物品、身体、资源、工作台及地形语义。
Counter-Strike 或 Left 4 Dead 2 的授权离线/私人合作环境可用于检验
高频操作、队友分工、营救或任务目标。它们是候选实验环境，不是现有完成成果。
不得使用未获允许的在线自动化、隐藏状态或反作弊绕过。

## 6. 实验原则与评价

- 对比版本应控制相同游戏规则、MOD、地图、信息权限、目标、初始条件和计算预算；
  随机过程记录 seed，避免只展示最佳对局。
- 区分功能正确性、任务成功率、游戏成绩、实时性能和维护成本。
  报告失败、未知、取消、拒绝和超时，不把未确认结果当成功。
- 报告中位数、尾部延迟和适当的不确定性；不同场景不能不加说明地混为一个得分。
  样本量与统计检验须依据实际研究问题及方差事先设计。
- 授权越界、错误能力合并、重复不可逆提交和终止任务重获资源等，
  属于必须单独报告的正确性问题。没有检测到违规不等于数学证明不存在违规。
- 人体参与研究需要知情同意、隐私保护和适用的伦理审批。
  无障碍评价应尊重不同玩家的实际需求；不能以模拟残障或普通玩家的胜率
  替代行动不便玩家的实际体验。

建议记录最小的可复现实验元数据：领域仓库与提交、主纲领版本、
宿主版本、规则/MOD 哈希、场景、seed、委托范围、策略配置、评价方法、
replay 或原始结果的位置。无需额外设计自然语言解释代理。
若 replay 无法说明某项内部时间或状态证据，可由该实现记录必要的结构化测量。

数据与历史记录均由实际实现仓库维护。主仓库论文只引用可核验的版本和结果，
不复制整个实验数据集。跨域比较的必要结论可以进入论文，
但不是维护一个汇总全部开发过程的中央资料库。

## 7. 研究推进与论文结构

第一步验证完整 RA2 实现的功能迁移和权责边界；
第二步在保持相同条件下进行 MOD、复杂合作与延迟压力实验；
第三步开展真实的第二领域迁移，并修订被反例推翻的抽象；
无障碍研究在具备伦理与用户条件后开展。
这些是研究依赖关系，不是已经完成的开发进度，也不承诺特定时间或结果。

拟议论文结构：引言与无障碍动机；问题定义及相关工作；五层权责与能力模型；
持续任务承诺和个体自主性；实验方法；真实结果与失败案例；
跨领域有效性；局限、伦理和结论。未取得数据之前，不填写虚构结果。

## 8. 已知局限

SkyLyn 依赖宿主暴露真实且合法的观察与操作接口。
规则未提供或机制未知时，不能凭解释器名字解决问题；
复杂协作可能仍需要领域专门知识，且不保证找到最优计划。
分层自治可能引入协调等待、局部目标冲突或计算开销，
因此需要用对照实验验证其收益，而不是从设计优雅性推导性能。

研究现阶段尚无完整跨游戏验证、无障碍用户实验或已发表的原创性结论。
应允许反例导致架构修改；只要仍遵守用户的研究宗旨和合法边界，
不必为了保持五层外观而拒绝有证据的改进。

---

引用方式与许可见 [CITATION.md](CITATION.md) 及 [LICENSE](LICENSE)。
