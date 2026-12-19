# SkyLyn-SC2 Beta 1.0 · 全局自主对局评估候选版

**状态：源码集成候选，490 项 Python 回归 PASS；Rust 编译、Rust 测试、国服运行及 Medium PvP 胜率 UNTESTED。**
这不是稳定 Beta 发布，也不代表五层体系的全部冻结契约已实现。正式评估必须先通过本地原生门禁。

## 单一游戏入口

标准 SC2 1v1，己方 Protoss、对手 Protoss、默认 Medium，不选择经济、骚扰或防御场景。
每局使用同一个 Match，实际发生的敌情/资源/损失驱动任务。旧探针和固定 PvP 入口仅为历史与诊断，不计入 Beta 胜率。不得关掉战争迷雾或注入单位。

### 五层

| 层 | 本轮实现 | 尚待评估 |
|---|---|---|
| L0 | `World` 只读观察、实际成本、当前能力、科技前置、地形与扩张候选；`Knowledge` 带时间戳的敌方位置记忆；当前可见合法 tag 才可做敌方指令目标 | 客户端 patch、CN SDK 返回、能力映射实际验证 |
| L1 | `match_strategy::Director` 根据经济、兵力、威胁、积压与科技决定 Opening/Stabilize/Expand/Pressure/Assault/Recover，经济/科技/军队需求共存 | Medium 强度策略、不同地图开局、战场价值模型 |
| L2 | `match_ai::Match` 统一宏操作任务、成本/建造位置预留、每 Actor 排他任务、双圣堂合体双 claim、经济迁移与侦察/攻击/留守/骚扰分工；后续观察确认 | 未完整迁移旧 Session 的授权、epoch、handoff、fleet/graph 等契约；资源效率与团队重组质量 |
| L3 | `match_micro::local_intent` 采集、移动、战斗、撤退、支援与按兵种选择技能；危险、友军伤害、技能当前可用性门禁 | 施法质量、路径绕行、复杂多单位配合、撤退响应 |
| L4 | `NativeSink` 单一 SDK 命令边界：身份、帧、能力、成本、目标可见性、合法地图、真实 placement 查询；发出不等于主机接受 | 某些版本的技能 alias、返回结果、分组命令和时序 |

L0 与 L4 只绑定实际 SDK 提供的能力和目标；未经识别的科技不能被默认当成完成。
仅为本局合法自主 Bot FullOwnedParticipant 权限。私有 Actor 不创设全局战略、不独立分配共享资源。
工作策略可同时推进生产和战斗，但未设置场景专用策略；功能测试是合约回归，不代替实际完整对局。

## 本轮能力矩阵（源码已接入，不是实机验证）

- 经济：Nexus/Probe/Pylon/Assimilator，按基地饱和度和气矿需求派工，转移过饱和工人，探路后请求分矿，遇袭撤离与重建。目标 1–4 矿，非固定秒表。
- 科技：Gateway、CyberneticsCore、Forge、TwilightCouncil、RoboticsFacility、RoboticsBay、Stargate、FleetBeacon、TemplarArchive、DarkShrine、PhotonCannon、ShieldBattery；研究 WarpGate，转换网关，折跃 Zealot/Stalker/Adept/Sentry/HighTemplar/DarkTemplar。常规训练、折跃共享数量需求。
- 升级：地面武器、护甲、护盾；空军武器、护甲的 1–3 级；Charge、Blink、Storm、ThermalLance、AdeptSpeed、DarkBlink、ObserverSpeed、PrismSpeed、PhoenixRange、VoidRaySpeed、TempestGround（旧版本/不可用能力安全不发出命令）。
- 单位：Zealot、Stalker、Adept、Sentry、Immortal、Observer、WarpPrism、Colossus、Disruptor、Phoenix、VoidRay、Oracle、Carrier、Tempest、HighTemplar、DarkTemplar、Archon、Mothership。Archon 只由成对合体生成。不会为了覆盖率故意每局造全套单位。
- 战斗：留守、根据威胁防守、侦察、选已知敌方位置进攻、骚扰、危险撤退、远程攻击冷却下的短撤；观察者侦察、棱镜支援折跃、炮台选择可攻击目标。
- 主动技能策略已接入：Nexus Chrono Boost，Stalker Blink，Dark Templar Shadow Stride，Zealot Charge，Sentry Guardian Shield/Force Field，High Templar Storm/Feedback，Adept Shade，Void Ray Prismatic Alignment，Phoenix Graviton Beam，Oracle Beam On/Off/Revelation/Stasis Ward，Disruptor Nova（发射候选），Observer 观察/移动模式，Warp Prism 相位/运输模式，Mothership Time Warp。所有原生技能仍需要验证，版本不支持或参数不符会拒绝。
- 未完整实现：Sentry Hallucination、Disruptor Nova 小球二次操控、接送/装载卸载、Mass Recall、主动拦截机补充、Adept Shade 取消与精确转移、Shield Battery/Nexus 特殊版本技能、精准多技能同步；普通被动技能依赖 SC2 原生行为。不是每种单位的所有技能都已完善。

## 本地评估门禁

1. 解压到独立目录（不要在旧 exe 所在目录覆盖后直接运行）。
2. 运行 `cargo test --locked`；确认所有 Rust 测试通过。
3. 运行 `cargo build --locked --release --manifest-path host-probe/Cargo.toml --bin protoss-match`。
4. `host-probe\target\release\protoss-match.exe --version` 应输出 `skylyn-sc2 beta-1.0-candidate`。编译失败时停，不使用旧版 exe。
5. 国服客户端启动参数沿用原有 Attach：`-listen 127.0.0.1 -port 5000 -launch -uid s2_cn`，界面准备后，快速查看效果.bat [8] 测试/编译、[1] 标准对局，默认 LadderTest/AutomatonLE Medium。按实际安装路径改 SC2PATH。
6. 收集每个完整日志及失败/中止日志，不能删除失败重跑。用不同官方安装地图至少 10 局中等神族（建议 3 地图、10–20 局），保持游戏版本、机器人源码、难度一致；先保证打完，再比较胜率。
7. 每局应存在 CONFIG、START、FACT、END；`SKYLYN_MATCH_END result=Victory` 是胜利证据，不能以发出进攻、杀敌或测试通过代替胜利。
8. 分析（PowerShell）：`python tools/evaluate_match.py (Get-ChildItem runs/match-*.log | ForEach-Object FullName) --out runs/beta-evaluation.json`。也可直接传入每个文件路径。
9. 记录编译版本、地图、游戏版本、胜负、异常、首矿/折跃门/升级/兵种首次观察、峰值矿/气/人口/兵力、技能状态证据、路径和任务异常。评估工具从日志输出上述事实中的可观察部分；客户端版本、种子、replay 需另记。

### 推荐版本验收

第一门槛：原生编译与 core 测试通过；至少 10 次连续完整标准 Medium PvP 执行并保留全部日志。提议正式 Beta 1.0 目标为至少 7/10 胜，且没有崩溃/永久卡死，不是只赢 1 局。目标不是保证胜率。有些局在早期获胜，不强制完成后期科技；跨完整对局自然观察到各能力或标记未覆盖。若 10 局不足覆盖高级科技，可继续标准对局，不改成自定义场景。

## 证据和限制

- `SKYLYN_MATCH_CALL`: SDK 本地返回，不是 SC2 确认。
- `SKYLYN_MATCH_TASK`: ObservedOrder 只是生产/研究订单；ObservedWorld 是观察到相关新世界状态，不保证因果归属。NoCall/Unavailable/Timeout 都不是成功。
- `SKYLYN_MATCH_SKILL`: OrderObserved/StateChanged 是局部证据，Unconfirmed/ActorUnavailable 不算成功。
- `SKYLYN_MATCH_FACT`: 约每 192 game loops 采样一次；数量是峰值和首次采样，不是精确发生时刻。供给阻塞及 native error 都是采样计数，不是持续时间或精确错误总量。callback_us 不包括 SDK flush/游戏推进。
- `tools/evaluate_match.py` 胜率分母包括传入的无效/未结束日志。它不能检测未提供的运行；请保留全部。
- 本机无 Rust/cargo 与 SC2 客户端，不可验证运行，也无可执行产物。Python 测试和 Rust 词法/SDK 名称检查绝非编译。
- Cargo 版本改为 1.0.0-beta.1，锁文件仅改当前两个本地 package 的版本字段；未更改依赖或 vendor，尚未验证 `--locked` 编译。
