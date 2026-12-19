# SkyLyn-SC2 Beta 1.0 RC9 · 全局协同与验收候选（源码检查点）

**当前先阅读 [RC9 开发说明](docs/BETA_1_0_RC9.md) 和 [全局路线图](docs/BETA_1_0_RC5_RC9_PLAN.md)。** 新增分域动态控制、风险绕行、真实委派反馈、侦察和攻击目标有界轮换、经济军事取向与完整对局矩阵。Python 518/518；99 项统一对局 Rust 契约未执行；原生和实机未验证。国服兼容源码及冻结架构保持。以下为历史记录。

# SkyLyn-SC2 Beta 1.0 RC8 · 战略认知、地形与侦察闭环（源码检查点）

**当前先阅读 [RC8 开发说明](docs/BETA_1_0_RC8.md) 和 [全局路线图](docs/BETA_1_0_RC5_RC9_PLAN.md)。** RC8 增加公开地图的可达路线、坡地/通道评价、分矿竞争与资源调查、迷雾约束的敌方建筑和生产情报，接入统一预算及任务归属。Python 511/511；88 项统一对局 Rust 契约尚未执行；原生与实机未验证。保留国服兼容源码。以下为历史版本信息。

# SkyLyn-SC2 Beta 1.0 RC7 · 局部交战与实体自治（源码检查点）

**当前先阅读 [RC7 开发说明](docs/BETA_1_0_RC7.md) 和 [全局路线图](docs/BETA_1_0_RC5_RC9_PLAN.md)。** 当前战场事实、冷却走砍、实体自保、集火和技能意向协调以及名册缺口反馈至经济与补员统一接入五层闭环。Python 509/509；74 项统一对局 Rust 契约尚未执行；原生和实机未验证。保留国服兼容源码。以下均为历史版本信息。

---
# SkyLyn-SC2 Beta 1.0 RC6 · 适应性构成和科技回报（源码检查点）

**当前请先阅读 [RC6 开发说明](docs/BETA_1_0_RC6.md) 和 [全局路线图](docs/BETA_1_0_RC5_RC9_PLAN.md)。** 公开规则、敌情时效、关键路径、生产缺口和战斗反馈统一接入五层闭环。Python 507/507；64 项统一对局 Rust 契约尚未执行；原生和实机未验证。保留国服兼容源码。以下均为历史版本信息。

---
# SkyLyn-SC2 Beta 1.0 RC5 · 全局智能闭环深化（源码检查点）

**当前请阅读 [RC5 开发说明](docs/BETA_1_0_RC5.md) 和 [全局路线图](docs/BETA_1_0_RC5_RC9_PLAN.md)。** 基于用户国服兼容 RC4 源码，新增经济解释、持续扩张、科技投资、资源准入、局部动作与冲突协调。Python 505/505；Rust/原生运行未验证。以下均为历史版本信息。

---
# SkyLyn-SC2 Beta 1.0 RC4 · 标准自主 PvP（可持续胜利路径源码候选）

**先读 [RC4 开发与评估说明](docs/BETA_1_0_RC4.md)。**
继续统一标准对局入口。新增稳定目标证据、终局搜索、替代干矿线、观察构成估计及恢复、主力集结/能力相关分工和候选查询轮转。
- Python 502/502 PASS；44 项统一对局 Rust 契约尚未执行。
- vendor/manifest/lock 元数据 PASS；Rust 原生编译、实机表现及 Medium 胜率未验证。
- 正式评估时通过 [8] 生成当前凭据，再由 [1] 运行标准对局。

---

# SkyLyn-SC2 Beta 1.0 RC3 · 标准自主 PvP（长局生命周期源码候选）

**先读 [RC3 开发与评估说明](docs/BETA_1_0_RC3.md)。**
统一标准对局入口保留，新增持续需求承诺、尝试与队列生命周期、角色释放、战术/战略迟滞、扩张暂缓及每帧资源缓存、阶段耗时。
- Python 500/500 PASS；36 项统一对局 Rust 契约尚未运行。
- vendor/manifest/lock 源码元数据 PASS；Rust 原生编译、实机表现和 Medium 胜率仍未验证。
- 待正式 Beta 评估时通过 [8] 生成当前凭据，再由 [1] 运行标准对局。

---

# SkyLyn-SC2 Beta 1.0 RC2 · 标准自主 PvP（复杂机制源码候选）

**先读 [RC2 开发与评估说明](docs/BETA_1_0_RC2.md)。**
统一对局 `protoss-match` 默认 Medium Protoss。新增 L2 特殊任务协调：幻象、净化新星、相位转移影像、棱镜救援、群体召回、带预算的拦截机补充及版本可用的护盾充能。仅有合法当前观察和实际能力才提交，临时实体及乘客有独立身份语义。
- Python 工具回归 498/498 PASS；统一对局 Rust 契约共 30 项，尚未执行。
- 本地 vendor/manifest/lock 元数据 PASS，Rust 原生编译和 SC2 实机仍未验证。
- [8] 通过 `tools/match_preflight.py --build` 生成当前版本凭据，再使用 [1] 统一标准对局；暂不要求逐轮实机验证。

---

# SkyLyn-SC2 Beta 1.0 RC1 · 标准自主 PvP（集成加固源码）

**先读 [RC1 开发与评估说明](docs/BETA_1_0_RC1.md)。**
统一主线 `protoss-match` 默认对抗 Medium 神族。L0 公开地图认知和有界候选轮转、L1 战略优先级、L2 分维度资源储蓄及主战群集结、L3 技能退避及普通动作恢复、L4 真实错误日志、版本绑定构建凭据。
- Python 回归 496/496 PASS；统一对局 Rust 合约 21 项未执行。
- 当前源码元数据 PASS；Rust 原生构建和 SC2 对局 UNTESTED，胜率未知。
- 新包是 RC1 源码候选，不是实机验收完成版。保留冻结规范和 vendor。
- 快捷批处理 [8] 生成新构建凭据，再用 [1] 运行标准对局。暂不要求 Alpha 或 RC1 专项实机测试。

---

# SkyLyn-SC2 Beta 1.0 · 标准自主 PvP（评估候选源码）

**先读 [Beta 1.0 评估与运行说明](docs/BETA_1_0_EVALUATION.md)。**
统一标准对局入口 `protoss-match`，默认对中等神族，不选场景。五层分别承担世界规则、跨局内战略、排他任务与共享资源、Actor 自主、原生执行。新增完整匹配日志评估器。
- Python 回归：490/490 PASS。
- Rust：新增/更新统一对局 12 项合约测试，未运行；原生编译、SC2 实机及 Medium 胜率未验证。
- 本包是源码候选，非已验证正式 Beta。保留 legacy 历史实现，不声称全部架构契约或全部主动技能已迁移。

---

# Alpha 15.1 · Unified Autonomous Match / 统一自主对局（源码预览）

主线实机采用标准 PvP（默认 Medium），新的 `protoss-match` 不再预设
supply-defense 或人工进攻坐标。统一 Match runtime 持续产生战略
需求、维护任务与资源、分派 Actor 意图，并通过一个原生执行入口。
旧探针及旧 PvP 保留作历史/回归，不再作为主线入口。

- [本轮实现与实机操作](docs/ALPHA15_1_UNIFIED_MATCH.md)
- [V1.0 十轮开发计划](docs/V1_0_MATCH_ROADMAP.md)
- Python 工具回归 486/486 PASS；新增 Rust 合约测试 7 项尚未运行。
- **Rust 原生编译、SC2 实机与 Medium 胜率 UNTESTED**。

---

# Alpha 15.0 · Combat Target Hysteresis Patch

This working-tree patch addresses target/rally oscillation in local defense:
new targets are acquired inside the local radius, but an acquired visible
target is retained while it remains inside the delegated defense area.
See `docs/ALPHA15_0_COMBAT_HYSTERESIS.md` and
`validation/alpha15-0-combat-hysteresis/REPORT.md`.

Python regression suite: 486/486 PASS. A Rust regression test was added but
not run because Cargo/rustc are unavailable in the patch environment.
This is not an offensive strategy and does not claim a verified match win.

---

# 天翎 · SkyLyn-SC2 Alpha 14.9 Native Reproducibility Gate Preview

新增 `tools/native_readiness.py`，要求精确 Rust x.y.z toolchain、
host-probe/Cargo.lock 中固定的 rust-sc2 Git commit，以及可用的 cargo/rustc。
CI 在 native compile 前执行严格 readiness gate。当前这些固定输入尚未提供，
所以状态明确为 BLOCKED；没有猜测 SDK commit 或伪造 lock。详见
[Alpha 14.9](docs/ALPHA14_9.md)。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/native_readiness.py --out validation/native-readiness.json
python tools/validate.py --scope all
```

---

# 天翎 · SkyLyn-SC2 Alpha 14.8 Runtime Evidence Continuity Preview

基线 Alpha 14.7。收紧运行时 timing stream 完整性：相邻 callback iteration
必须连续，丢失中间计时记录会被审计为 FAIL；重复 game frame 仍允许并单独计数。
新增 2 项 Python 测试。当前无 Cargo/rustc、无真实 SC2 timing，Rust 编译与
实机运行仍未验证。详见 [Alpha 14.8](docs/ALPHA14_8.md)。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/runtime_timing.py runs/fleet-pilot-01/native_run.log --min-samples 2
python tools/validate.py --scope all
```

---

# 天翎 · SkyLyn-SC2 Alpha 14.7 Runtime Verification Preview

新增原生 on_step callback 墙钟计时：callback elapsed、相邻 callback interval、SC2 game-loop frame delta；RAII guard 在提前返回时也输出记录。独立审计统计 median/p95/max，runner 将缺失或不连续的 timing 证据标为 BLOCKED。计时不证明 SDK 接收、游戏暂停或策略效果。

本版源码预览：477 项 Python 回归测试（相较 Alpha 14.6 新增 6 项 timing 测试：5 项解析器测试、1 项 Runner 集成测试）；冻结规范文件从原始 `skylyn.zip` 恢复并验证 8/8 SHA-256。当前无 Cargo/rustc，Rust host guard 未编译，真实 SC2 timing 未采集。详见 [Alpha 14.7](docs/ALPHA14_7.md)。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/runtime_timing.py runs/fleet-pilot-01/native_run.log --min-samples 2
python tools/validate.py --scope all
```

---

# 天翎 · SkyLyn-SC2 Alpha 14.6 Native Adaptive Approval Preview

新增明确的原生跨军团调拨批准通道：stable hint → 独立外部 offer →
单次精确批准 → 原 Session 事务 → epoch 2 scoped call →
随后观察到的正向终端效果。未批准不调拨，建议不自动执行。
新模式 1+1 配额，旧 2+2 固定双队入口不变；新增本地确认 helper、
日志/文件一致性及独立审计，未制造损失或伪造真实观察。

本版 **源码预览**：471 项 Python 通过（52 项新增），8 项新增
Rust 测试定义未运行；冻结规范不变。缺少 Cargo/Rust，
原生编译及真实 SC2 未执行，原生实验预检 BLOCKED。
详见 [Alpha 14.6](docs/ALPHA14_6.md) 与
[验证记录](validation/alpha14-6-native-adaptive/)。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/fleet_experiment.py --adaptive --map "<installed-map-name>" --objectives X1 Y1 X2 Y2 --sdk-revision "<verified-40-hex-commit>" --out runs/adaptive-01
```

---

## 历史：Alpha 14.5

# 天翎 · SkyLyn-SC2 Alpha 14.5 Native Fleet Integration Preview

新增原生 `protoss-military --military-fleet-evaluation X1 Y1 X2 Y2`
试验入口：同一基地两个 2 人 Team，明确任务目标，原 Session
多军团权限检查与原生逐任务 L4 检查连接；无自动调拨批准。
新增 native Gate、同帧多任务观察与独立图快照、宿主 envelope
和 schema 7 配对审计、显式 SDK revision/lock/源码/log hash
实验启动器。不是已验证原生适配器。

本版 **源码预览**：419 项 Python 通过（49 项新增），4 项新增
Rust 测试定义未运行；8 项冻结规范哈希一致。Cargo/Rust 缺失，
原生编译与真实 SC2 尚未执行；预检阻断游戏启动。
详见 [Alpha 14.5](docs/ALPHA14_5.md) 与
[实际验证记录](validation/alpha14-5-native-fleet/)。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
python tools/fleet_experiment.py --map "<installed-map-name>" --objectives X1 Y1 X2 Y2 --sdk-revision "<verified-40-hex-commit>" --out runs/fleet-pilot-01
```

---

## 历史：Alpha 14.4

# 天翎 · SkyLyn-SC2 Alpha 14.4 Strategic Evaluation Preview

新 opt-in 只读战略评估：在同一 accepted observation 及实际授权
历史下并列 raw、filtered、stable 三视图，复算建议覆盖/切换/
撤回、确认等待与删失、Team 额度槽·样本和任务缺口代理、严格
匹配 grant 生命周期及延迟。原 14.3 建议、L2–L4 权限与行为不变。
新增 schema 7 独立审计和未来实机配对实验协议提案。

本版 **Core 源码预览**：370 项 Python 测试通过（37 项新增），
7 项 Rust 测试定义未执行，8 项冻结规范哈希一致；
缺少 Rust/Cargo、native Fleet adapter 和真实 SC2 证据，
不宣称已测出真实机会成本、战略因果收益或胜率提升。
见 [Alpha 14.4](docs/ALPHA14_4.md) 与
[实际验证记录](validation/alpha14-4-evaluation/)。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
cargo test --offline --test military_session evaluation_trace_export -- --nocapture > evaluation-rust.log
python tools/evaluation_evidence.py evaluation-rust.log --require-contrast --require-lifecycle
```

---

## 历史：Alpha 14.3

# 天翎 · SkyLyn-SC2 Alpha 14.3 Feedback-Driven Strategy Preview

新增显式 opt-in L1 多报告反馈层：raw 候选与稳定发布分离，
短时挑战不替换仍然合格的建议；接触上升、候选失效、观察间隔
或批准失败触发弃权/冷却。跟踪上一稳定建议与外部 grant 的严格
匹配、消耗、epoch-2 返回、no-call 与后续观察效果。原 Session
事务、权限和原始诊断不变，无自动授权或策略学习。

本版 **Core 源码预览**：333 项 Python 测试通过（33 项新增），
11 项 Rust 测试定义未执行，8 项冻结规范哈希一致；缺少 Rust/
Cargo、原生 Fleet adapter 与真实 SC2 证据，未宣称战略优化。
详见 [Alpha 14.3](docs/ALPHA14_3.md) 与
[实际验证记录](validation/alpha14-3-feedback/)。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
cargo test --offline --test military_session feedback_trace_export -- --nocapture > feedback-rust.log
python tools/feedback_evidence.py feedback-rust.log --require-feedback
```

---

## 历史：Alpha 14.2

# 天翎 · SkyLyn-SC2 Alpha 14.2 Strategic Advisory Preview

新 opt-in L1 只读建议层：已接受 adaptive report 的任务缺口、
deadline、可见地面接触代理及当前授权/兵力账本，筛选并稳定
排序唯一跨 Team 增援 hint；目标接触过多时另发 return review。
不自动签发 grant、不抢占、不写入 quota、claim、phase 或
SC2 intent。仍需外部显式批准和原 14.1 全组事务。新增 schema 5
独立复算与 prior-hint ↔ 外部批准 ↔ epoch-2 returned 证据 gate。

本版 **Core 源码预览**：300 项 Python 测试通过（39 项新增），
9 项 Rust 测试定义未执行，8 项冻结规范哈希一致。缺少 Rust/
Cargo 及真实 SC2，Fleet native adapter 未实现；接触数不是
校准风险、胜率或完整战场信息。详见 [Alpha 14.2 设计与边界](docs/ALPHA14_2.md)
和 [实际验证记录](validation/alpha14-2-advisory/)。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
cargo test --offline --test military_session advisory_trace_export -- --nocapture > advisory-rust.log
python tools/advisory_evidence.py advisory-rust.log --require-adoption
```

---

## 历史：Alpha 14.1

# 天翎 · SkyLyn-SC2 Alpha 14.1 Adaptive Fleet Preview

新 opt-in adaptive fleet：显式跨 Team quota+Actor 迁移。仅已观察
全部任务 terminal 的 donor Team 能申请转出，经既有 settled、
两新鲜 Idle、整组 launch 后，在同一同步 Session 提交成员归属、
额度 ±1、独占 claim、epoch 2 与消耗 grant。无新增玩家授权，
未提交/失败申请不移额度；已提交的 no-call 不自动回滚授权。
原固定 Fleet、同队 handoff 与共享 endpoint board 保留。

本版 **Core 源码预览**：261 项 Python 测试通过（32 项新增），
10 项 Rust 测试定义未执行，8 项冻结规范哈希一致。真实 Rust/
Cargo 与 SC2 不可用，Fleet native 入口仍未实现，自动战略/风险
优化仍未实现。详见 [Alpha 14.1 设计与边界](docs/ALPHA14_1.md)
和 [实际验证记录](validation/alpha14-1-adaptive/)。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
cargo test --offline --test military_session adaptive_trace_export -- --nocapture > adaptive-rust.log
python tools/adaptive_evidence.py adaptive-rust.log --require-rebalance
```

---

## 历史：Alpha 14.0

# 天翎 · SkyLyn-SC2 Alpha 14.0 Multi-Team Fleet Preview

显式创建 2–4 支有固定累计额度的 combat Team，复用一个原军事
生产后备池与全局 Session claim；Team enrollment 与 task tenure
分别管理。每队独立 strict-priority 整组分派，允许原队内单次
handoff，禁止跨队隐式调动。共享当帧端点预约进入每个 Actor 的
原局部决策及准入；新指令显式携带 Team/Task/Epoch，旧宿主默认拒绝。

本版 **Core 源码预览**：229 项 Python 测试通过（26 项新增），
11 项 Rust 测试定义未执行；8 项冻结规范哈希一致。缺少 Rust/Cargo
与实际 SC2 环境，Fleet native 入口尚未实现。端点预约不是连续
碰撞/SDK 接收证明。参见 [Alpha 14.0 设计与边界](docs/ALPHA14_0.md)
及 [实际验证记录](validation/alpha14-0-fleet/)。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
cargo test --offline --test military_session fleet_trace_export -- --nocapture > fleet-rust.log
python tools/fleet_evidence.py fleet-rust.log --require-coordination
```

---

## 历史：Alpha 13.4

# 天翎 · SkyLyn-SC2 Alpha 13.4 Explicit Actor Handoff Preview

新增显式任务交接：旧任务观察归队、历史动作效果、连续两个新鲜
Idle 样本、整组承诺、当前任务 tenure epoch 和独占 claim。原始
历史成员与首次分派记录保留；新 task 独立生成决策。仅对显式开启
handoff 的 Core portfolio 有效；旧 13.3 禁止复用政策及 native 模式
保持。新 epoch sink 默认拒绝，不回退到旧适配器。

203 项 Python 测试实际通过（31 项新增），10 项 Rust 测试定义未
执行；冻结规范 8 项哈希一致。当前 Rust/Cargo 与 SC2 不可用。
两次 Idle 不是原生订单排空保证；一次性任务任期不是玩家授权代次。
详见 [Alpha 13.4 设计/边界](docs/ALPHA13_4.md) 和
[实际验证记录](validation/alpha13-4-handoff/)。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
cargo test --offline --test military_session handoff_trace_export -- --nocapture > handoff-rust.log
python tools/handoff_evidence.py handoff-rust.log --require-transfer
```

---

## 历史：Alpha 13.3

# 天翎 · SkyLyn-SC2 Alpha 13.3 Task Portfolio Preview

在 Alpha 13.2 局部导航与组内协调基础上，新增同一军事 Team 中 2–4
个独立区域任务的显式 L1 承诺、L2 严格优先级整组分派，复用唯一
Session claim 与原 L3/L4 图约束。已结束 Actor 暂不跨任务自动复用；
旧版 native 入口默认拒绝 task-scoped raid，避免错误范围执行。

本版是 **Core 源码预览**，未实现 portfolio native CLI。172 项 Python
测试实际通过（24 项新增）；9 项新增 Rust 测试定义未运行；真实
Rust/Cargo/SC2 不可用。独立 allocation schema 1 记录并行承诺与调用
见证，不是完整 v7/native 实机证明。旧模式、trace 与冻结规范保留。

详见 [Alpha 13.3 设计与运行](docs/ALPHA13_3.md) ·
[实际验证记录](validation/alpha13-3-portfolio/)。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
cargo test --offline --test military_session portfolio_trace_export -- --nocapture > portfolio-rust.log
python tools/portfolio_evidence.py portfolio-rust.log --require-parallel
```

---

## 历史：Alpha 13.2

# 天翎 · SkyLyn-SC2 Alpha 13.2 Local Graph & Coordination Preview

在 Alpha 13.1 个体有限恢复基础上，新增当前可见静态网格边证据、
固定任务成员端点预约、轮换准入与等待超时。L3 仍自主选择局部动作，
两跳前瞻只执行第一跳，经原 Session 和 native adapter 复核。
Trace v7 检查闭格通行边、预约开闭、协调机会及其观察效果。
旧 v4/v5/v6 模式均保留，冻结 SkyLyn v1.0 未变。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
python tools/experiment.py --map "YourInstalledMap" --mode military-raid-coordination --objective 80 80
```

坐标仅是示例；必须用实际地图适合的操作者指定区域替换。
148 项 Python 测试通过，新增 7 项 Rust 测试定义未执行。
当前 Rust/Cargo 不可用，SC2 未启动；格断言并非真实路由、单位足迹
或碰撞保证。详见 [Alpha 13.2 设计/证据/边界](docs/ALPHA13_2.md) 和
[验证记录](validation/alpha13-2-coordination/)。

---

## 历史：Alpha 13.1

# 天翎 · SkyLyn-SC2 Alpha 13.1 Local Navigation Recovery Preview

在 Alpha 13 固定区域任务基础上新增独立的有界局部导航恢复授权：
当前没有直行端点时进行两跳前瞻，确认已返回 Move 长期无观测进展时
选择有限替代端点。仍由各 Actor 自身决定，L2 保留固定成员与 claims，
L4 仅执行经复核的第一跳 Move。Trace v6 记录授权、当前端点、
恢复与失败原因，旧模式依然保留 v4/v5。冻结 SkyLyn v1.0 未变。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
python tools/experiment.py --map "YourInstalledMap" --mode military-raid-recovery --objective 80 80
```

示例坐标不是已发现的敌人位置；实际地图目标由操作者指定。
125 项 Python 脚本测试已通过，5 项新增 Rust 测试定义尚未执行。
Rust/Cargo 不可用，SC2 未启动，不是实机验收或正式合规结果。
详见 [任务设计、触发与失败边界](docs/ALPHA13_1.md) 和
[验证记录](validation/alpha13-1-navigation/)。

---

## 历史：Alpha 13

# 天翎 · SkyLyn-SC2 Alpha 13 Active Raid Preview

在 Alpha 12.7 的并行生产与基地防御基础上，新增主动区域任务：
**固定目标 → 冻结成员 → 独立局部推进 → 观察接敌 → 撤回 → 释放任务**。
原始 SkyLyn v1.0 冻结规范不变。源码预览，不是正式实机验收。

- L1：操作者显式提供目标坐标、任务授权、固定成员数、任务期限和回撤条件。
- L2：从已获取且授权的 Guard 中一次分派完整小队；不补员、不换目标。
- L3：每个 Zealot 独立从当前可见端点选择局部 Move、可攻击可见目标的 Attack 或 Hold。
- L4：沿用 Session 唯一准入与 native adapter 当前事实复核；撤回阶段不发 Attack。
- Trace v5：审计固定成员、阶段、目标、端点、接敌与返航证据。旧模式仍输出 v4，历史 v1–v4 可读。

快速测试（Python 3.11+）：

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
python tools/experiment.py --map "YourInstalledMap" --mode military-raid --objective 80 80
```

示例 80 80 仅为坐标占位，必须替换为所选地图上合适的目标位置
（距当前 Nexus 大于 22 且不超过 160 游戏坐标单位）。不查询隐藏敌人，
不假定目标为敌方基地。当前环境没有 Rust/Cargo，native SDK 未编译、
SC2 未启动；Python 合成证据不代替实机。见
[本轮任务设计与验收](docs/ALPHA13.md)、
[实际验证记录](validation/alpha13-raid/)。

---

## 历史：Alpha 12.7

# 天翎 · SkyLyn-SC2 Alpha 12.7 Combined Defense Preview

本轮以 Alpha 12.6 loss-evidence-v3 为直接基线，保持 SkyLyn v1.0
冻结规范不变，补全并行生产与个体防御的原生组合入口；修正设施授权
与观察证据边界。**这是源码预览，不是 Alpha 12.6 实机验收或 Alpha 13。**

- 新增 military-defense：两座 Gateway、原共享预算、最多四次
  Zealot 尝试，只有取得单独防御授权的 Actor 才能执行 Move/Attack/Hold。
- Gateway 的两个累计授权名额不会因死亡、撤权而恢复；新增设施须
  与 Session 最新已验收观察一致，不能凭调用方自报的同帧状态授权。
- Trace v4 增加观察、生产候选图、获得单位身份和战斗效果证据；
  v1/v2/v3 历史日志依然可审计。
- 新实验要求同一并行 Attempt 对独立结算，且两名对应 Actor 都有
  后续 Move/Attack 观察效果；单纯 SDK 返回或 Hold 不算推进。

快速验证：

    python -m unittest discover -s tools -p 'test_*.py' -v
    python tools/validate.py --scope all
    python tools/experiment.py --map "YourInstalledMap" --mode military-defense

本次真实 Python 测试与 Rust/SC2 阻塞记录见
[validation/alpha12-7/](validation/alpha12-7/)。
Rust/Cargo 在当前环境缺失；Rust 测试和 native SDK 编译未运行，
SC2 未启动。详见 [本轮实现与下一步](docs/ALPHA12_7.md)。

---

# 历史：Alpha 12.6 Parallel Execution Preview

本次源码接通最多两个已授权 Gateway 的同帧 Zealot 准入，为每个
attempt 在 Session 共享预算账本中单独保留资源，并按观察证据独立
结算或隔离失败项。Trace 已扩展到 v3，仍可回放历史 v1/v2 日志。
主 Gateway 必须先完成绑定，才可授权唯一的额外 Gateway；运行时拒绝
第三座设施，审计器拒绝两个以上的并发 Attempt hold。军事 Attempt
身份按任务从 1 连续递增，跳号、倒序、复用及军事模式的 v1 Trace
均会被审计拒绝。
v3 另外记录本帧丢失的已绑定 Gateway 和累计 Attempt 状态，可审计
`GatewayLost` 隔离、保留 hold 以及同伴 Attempt 的独立结算；它仍不
把观察缺失解释为设施确被物理摧毁。

验证状态：Python 工具与 trace 审计测试可在本地运行；当前环境没有
Cargo，因此 Rust 编译/测试及 SC2 实机对局尚未验证。版本边界和限制见
[Session 准入与并行结算](docs/ALPHA12_6_SESSION_ADMISSION.md)。

```sh
python tools/experiment.py --map "YourInstalledMap" --mode military-parallel
python tools/experiment.py --map "YourInstalledMap" --mode military-no-call
python tools/experiment.py --map "YourInstalledMap" --mode military-loss
```

`military-no-call` deliberately returns `false` before the first native Zealot
SDK call, then requires the released Gateway to admit a later distinct Attempt
and still complete a settled parallel pair. It is deterministic L4 fault
coverage, not evidence of a destroyed Gateway or native acceptance.

`military-loss` injects no disappearance or SDK failure. It remains BLOCKED
unless the live SC2 observation loses a bound Gateway during a returned,
unresolved Attempt, the Attempt is quarantined with its hold retained, and a
peer Attempt reconciles independently.

---

# 天翎 · SkyLyn-SC2 Alpha 10 历史说明

SC2-P07a：准入时刻见证、版本化运行 trace、独立账本审计、
显式本地实验入口。保留 Alpha 09 神族策略和三种实验模式，
不增加原生命令路径。原始 SkyLyn 规范未修改。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/experiment.py --map "YourInstalledMap" --mode supply-defense
```

地图名称须替换为实际已安装地图；需要 Python 3.11+、
Rust/Cargo、SC2 客户端和 rust-sc2 依赖。
[运行证据、实验步骤与限制](docs/TRACE.md)。

35 项 Python 测试实际通过；180 项 Rust 测试定义未执行。
当前真实前置检查 BLOCKED，SC2 未启动。
`validation/local-alpha10/` 包含本版证据。C0 映射草案；
C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。
Trace PASS 只表示记录的内部检查通过，不是合规认证。

---

## Alpha 09 历史记录（以下对应上一版）

# 天翎 · SkyLyn-SC2 Alpha 09

SC2-P06b-2：独立 L1 人口策略、基于已验证帧的战略请求、
L2 新承诺与未来建造授权、额外一座 Pylon 的共享预算及 Actor
生命周期。原始 SkyLyn 规范未修改。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
```

原生实验（需先完成编译及准备 SC2 客户端/地图）：

```sh
cd host-probe
cargo run --bin protoss-defense -- <installed-map-name> --supply-defense
```

保留 `--initial-defense` 和 `--workforce-defense`。
[本版设计、授权、验收与限制](docs/SUPPLY.md)。

177 项 Rust 测试定义（新增 17 项，未执行）；
8 项 Python 验证器测试实际执行通过。真实阻塞报告见
`validation/local-alpha09/`。C0 映射草案；C1 UNTESTED；
C2 BLOCKED；E1/E2 UNTESTED。仍非完整对局 Bot。

---

## Alpha 08 历史记录（以下对应上一版）

# 天翎 · SkyLyn-SC2 Alpha 08

SC2-P06b-1：有限持续 Probe 生产、累计预算、部分成果保留、
显式未来采矿授权、既有经济任务动态成员。沿用同一 Session、
共享预算账本和原生命令入口。冻结规范未修改。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
```

原生实验（编译成功并准备好 SC2 客户端和地图后）：

```sh
cd host-probe
cargo run --bin protoss-defense -- <installed-map-name> --workforce-defense
```

`--initial-defense` 保留单次 Probe 模式。
[本版设计、授权、验收与已知限制](docs/WORKFORCE.md)。

160 项 Rust 测试定义（新增 25 项，尚未执行）；
8 项 Python 验证器测试已执行通过。真实阻塞报告在
`validation/local-alpha08/`。Alpha 07 的报告仅作历史记录。
C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。
仍非完整对局 Bot，未完成 Rust 编译及 SC2 实机验证。

---

## Alpha 07 历史记录（以下对应上一版）

# 天翎 · SkyLyn-SC2 Alpha 07

SC2-P06a：运行验证工具、资源账本审计、战斗任务退出观察。
保留 Alpha 01–06 的实验入口和测试。冻结规范未修改。
本版不是完整对局 Bot，Rust 尚未编译。

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
```

需要 Python 3.11+、Rust stable/Cargo，原生编译需获取 Git 依赖。
运行结果写入 `runs/validation-*/report.json` 及原始日志。
本次真实阻塞报告位于 `validation/local-alpha07/`。
[详细变更、验证方法与实机验收清单](docs/VALIDATION.md)。

135 项 Rust 测试定义（未执行）；8 项 Python 验证器测试（已执行通过）。
C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。

---

## Alpha 06 历史记录（以下对应上一版）

# 天翎 · SkyLyn-SC2 Alpha 06

SC2-P05：独立狂热者 Actor 的集结、局部接敌、目标选择和基地防御。
继续使用同一 Session、共享授权与排他任务分派，保留 Alpha 01–05 实验。
这是源码初稿，尚未编译或实机运行。

- `src/combat.rs`：L0 战斗观察、L2 防御任务与成员记录、L3 局部意图、L4 准入。
- `src/session.rs`：独立战斗授权、Team 分派、撤权与统一原生命令入口。
- `host-probe/src/bin/protoss-defense.rs`：本地神族防御实验适配初稿。
- `tests/combat_session.rs`：21 项新增集成测试定义；`src/combat.rs` 内另有 7 项单元测试定义。
- [本版设计、限制、运行与验收说明](docs/COMBAT.md)。

```sh
cargo test --offline
cargo run --offline
cargo check --manifest-path host-probe/Cargo.toml --bins
cd host-probe
cargo run --bin protoss-defense -- <installed-map-name> --initial-defense
```

防御任务不等于生产授权；Team 不是超级 Actor。范围限制是命令准入约束，
不是物理围栏；撤权不会保证原生在途命令立即终止。观察效果不等于 AI 因果归因。
C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。

---

## Alpha 05 历史记录（以下内容对应上一版）

# 天翎 · SkyLyn-SC2 Alpha 05

SC2-P04：有灵能约束的传送门建造、狂热者连续获取任务、新单位显式授权与 Team 名册。
同一 Session 共享资源账本、排他任务分派和原生命令准入。保留 Alpha 01–04 实验。
这是源码初稿，尚未编译或实机运行。

- `src/construction.rs`：Pylon / Gateway 共用建造生命周期。
- `src/military.rs`：数量任务、尝试历史、未来单位授权政策、Team 名册。
- `src/session.rs`：统一任务依赖、预算、授权与分派。
- `host-probe/src/bin/protoss-military.rs`：原生 SC2 适配初稿。
- `tests/military_session.rs`：25 项新增集成测试定义。
- [本版设计、限制、运行与验收说明](docs/MILITARY.md)。

```sh
cargo test --offline
cargo run --offline
cd host-probe
cargo check --bins
cargo run --bin protoss-military -- <installed-map-name> --initial-military
```

默认实验目标为一个水晶塔、一个传送门、一次探机获取、两次狂热者获取。
新探机不自动授权；狂热者仅在显式未来授权范围内进入被动 Guard 名册。
数量验收与 AI 因果归因分离。C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。

---

## Alpha 04 历史记录（以下内容对应上一版）

# 天翎 · SkyLyn-SC2 Alpha 04

SC2-P03：水晶塔建造、共享资源账本与 Actor 任务交接。
在同一 Session 中组织持续采矿、一次探机生产及一次水晶塔建造。
保留 Alpha 01–03 的历史实验。尚未编译或实机运行。

- `src/construction.rs`：建造决策、局部选址、状态及世界证据。
- `src/budget.rs`：跨任务矿物、气体、人口的保守占用账本。
- `src/session.rs`：统一授权、排他分派、优先级和命令准入。
- `host-probe/src/bin/protoss-construction.rs`：原生 SC2 适配初稿。
- `tests/construction_session.rs`：建造、资金竞争、任务交接与故障注入测试。
- [本版设计、限制、运行与验收说明](docs/CONSTRUCTION.md)。

```sh
cargo test --offline
cargo run --offline
cd host-probe
cargo check --bins
cargo run --bin protoss-construction -- <installed-map-name> --initial-construction
```

默认水晶塔优先，保留至少一名采矿成员。仅授权初始探机与一个 Nexus。
SDK 调用、建造开始、完工、灵能与人口验收分别记录。
C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。

---

## Alpha 03 历史记录（以下内容对应上一版）

# 天翎 · SkyLyn-SC2 Alpha 03

神族经济系统初稿。新增 SC2-P02：探机持续采矿与一次探机生产承诺
在同一 Session 中并行组织。不是完整可对战 Bot，尚未编译或实机运行。

- `src/economy.rs`：L0 矿区查询、L3 局部目标、L2 成员状态与 L4 准入。
- `src/session.rs`：共享观察、授权范围、排他任务分派与同步命令边界。
- `host-probe/src/bin/protoss-economy.rs`：真实 SC2 适配初稿。
- `tests/economy_session.rs`：经济与生产并行、故障注入测试定义。
- [本版开发、限制与运行说明](docs/ECONOMY.md)。

```sh
cargo test --offline
cargo run --offline
cd host-probe
cargo check --bins
cargo run --bin protoss-economy -- <installed-map-name> --initial-economy
```

只授权初始探机和一个 Nexus；不自动接管新单位。SDK 调用、观察到的
订单和玩家全局矿物收入不等同于 AI 成功归因。冻结规范未修改。
C0 映射草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。

---

## Alpha 02 历史记录（以下内容对应上一版）

# 天翎 · SkyLyn-SC2 Alpha 02

神族优先。新增 SC2-P01 原生生产切片：一次明确授权的 Probe 训练尝试，独立记录 SDK 调用与观察到的新单位。尚未编译或实机运行。

详见 [神族开发与运行说明](docs/PROTOSS.md)。原 Alpha 01 移动 mock 和只读探针保留。

## 本版运行

```sh
cargo test --offline
cargo run --offline
cd host-probe
cargo check --bin protoss-slice
cargo run --bin protoss-slice -- <installed-map-name> --train-probe
```

本版不是完整 Bot，不能据此宣称 C1/C2 或 SkyLyn 有效性已通过验证。

---

## Alpha 01 历史记录（以下内容对应上一版）

# 天翎 · SkyLyn-SC2

*Independent minds, shared purpose. — 各自思考，共同行动。*

Alpha 01 / 0.1.0-alpha.1 · 独立领域实现的首个契约原型（未编译验证）

## 定位

第二个 RTS 引擎验证领域。依据 SkyLyn Architecture v1.0 独立实现，
不复制 VERA20K 代码，不改变冻结规范。胜率不替代权责正确性。
仅使用合法离线、自定义、私人或明确授权的 Bot 环境。

本包不是可对战的完整 Bot。它包含两个明确分开的工作面：

- 根 crate：无外部依赖的 Rust 确定性 mock。以异构移动为最小任务切片，
  实现 L0–L4 的部分契约和故障注入测试。
- `host-probe/`：rust-sc2 只读宿主探针。启动本地电脑对战，打印规则数量和
  合法己方状态；不发送任何单位命令。尚未与根 crate 接通。

## 运行

在安装 Rust stable 的机器上，解压后进入本目录：

```sh
cargo test --offline
cargo run --offline
```

根 crate 不需要 SC2，也不需要下载 Rust 库。测试输出应保留原样，
不得将测试存在等同于通过。CI 配置随包提供，但尚未运行。

安装 SC2 客户端及地图后，运行只读探针：

```sh
cd host-probe
cargo build
cargo run -- <installed-map-name>
```

将 `<installed-map-name>` 替换为实际已安装的地图名。按 rust-sc2 的
平台说明设置 SC2PATH（如有需要）；Wine 环境使用 `--features wine_sc2`。
探针不会主动打完对局，可手动结束。它只验证连接与观察，不验证智能。
首次成功构建后保存 Cargo.lock、rust-sc2 的实际 commit、Rust 版本及 SC2 build；
将 Git 依赖固定到该 commit 再开展正式实验。

## 目录

```text
src/
  model.rs       观察、规则、授权代次
  l0.rs          只读机制解释与空间候选
  l1.rs          明确的固定参与者及抵达目标
  l2.rs          持续任务账本、排他分派、暂停、取消、效果验收
  l3.rs          每个 Actor 独立搜索自己的局部路径
  l4.rs          唯一 mock 准入、提交、拒绝与回执
  mock.rs        有界离散宿主与故障注入
  lib.rs         组合根、观察更新、委托与运行入口
  main.rs        最小演示
tests/contracts.rs
host-probe/      独立构建的只读 rust-sc2 探针
docs/
```

## 证据状态

交付环境没有 rustc、cargo 或 SC2 客户端；未运行 Rust 测试或真实对局。
仅完成源码生成、人工逻辑检查和打包检查。详见 `docs/CONFORMANCE.md`。
不能声称通过 C0/C1/C2，也不能声称证实 SkyLyn 的有效性。

## 项目管理

本目录是拟议的独立实现仓库，不是研究主仓库的新 Rust workspace。
待维护者确认许可、建立 Git 仓库并提交后，再按主仓库的
`docs/PROJECTS.md` 添加 `projects/skylyn-sc2` 子模块。此包没有修改原上传文件，
没有创建远端仓库或 gitlink。代码许可由维护者决定，尚未擅自指定。

## Alpha 11 preview
See [CN host baseline](docs/CN_HOST.md). Rust host integration is pending.
