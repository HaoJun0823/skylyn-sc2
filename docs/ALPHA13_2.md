# Alpha 13.2 · 局部通行边与 Actor 端点协调（源码预览）

直接基线 Alpha 13.1 Local Navigation Recovery Preview。继续维持冻结
SkyLyn v1.0 规范、固定 L1 区域任务、L2 独占 Actor claim 与原统一命令
准入；旧 military-raid 和 military-raid-recovery 无新的图约束，
旧防御/生产模式保持原先行为和 trace 版本。

## 研究问题

上版最多两跳前瞻只验证两个端点和距离，不能推断之间的通行性；
同伴惩罚只影响评分，不能保证同帧选择不同端点。新切片试验：
让 L0 提供有限当前格证据、L1 授权协作间距、L2 维护任务内端点
预约、L3 仍自主选择局部动作，并由 L4 复核同一约束。

| 层/边界 | 实现 |
|---|---|
| L0 | 可见且原生静态 pathable、经占位启发式筛选的局部单位网格断言；无全局地图或隐蔽查询 |
| L1 | `local_graph::Policy` 将最小端点间隔绑定任务与 Team，必须搭配原 navigation 授权 |
| L2 | 同帧图快照、固定成员实际观察和有限端点预约；按已接受帧计数轮换 Actor 准入顺序 |
| L3 | 既有个体评分和两跳前瞻增加通行边与端点冲突约束；独自找替代端点或等待 |
| L4 | 原 Session 检查 claim、授权、观察帧、候选点和预约，native adapter 发命令前重新检查当前格与端点 |

## 当前图证据，不是已认证路径

`local_graph::Snapshot` 包含 frame、最多 2048 个当前 L0 格坐标。
Session 在任何状态修改前要求 graph 模式存在严格匹配当前帧的
合法快照；旧模式拒绝额外 graph。每个格必须在至少一名当前
已观察且在任务走廊内的 Zealot 的局部窗口（中心每轴距离
不超过 2×step+3）之内。空快照合法，但不能据此准入 Move。

Native adapter 对至多八名当前真实 Zealot（已分派成员优先），
依近环顺序在半径 ceil(2×step)+1 的格窗口采样，设置硬上限、
去重；格中心先检查当前可见，再检查静态 pathable 及已观察结构/
矿物的占位启发式。不是宿主路径查询。图边不预先构造完整邻接矩阵，
只检查 L3 当前考察的步长以内两点。

**Closed-cell supercover**：以直线段和闭合单位正方形的交集定义
所有经过或碰到的格；即使只是碰到边界或角，也需要对应格有 L0
断言。任一中间格缺失即拒绝此边。步长仍不大于 6；编号限制
0..4095 是保守实现防护，不表示地图实际尺寸。

- 普通 Move 的当前位置 → 端点须通行边证据。
- NoRoute/Stalled 恢复的当前位置 → via 与 via → lookahead 都需
  通行边证据；仅执行第一跳，下一帧重新计算。
- NoRoute 在 v7 指缺少符合原单调目标规则的**有证据直行边**，
  而不只是缺少端点。存在直行边但被同伴占位时优先等待/改选，
  不以缺路名义额外消耗恢复次数。原 Stalled 时限、关联订单保护、
  腿段恢复额度和累计失败记录继续有效。
- Native L4 在调用原 Move/Recovery adapter 前，用最新当前 Actor
  位置重新枚举实际候选两段的全部格并检查，不能凭旧图跳过。
  仍使用原来的一个 SDK method call，不发送第二跳。

限制：格是可见的静态通行断言，不是连续碰撞、单位足迹或边缘安全
证明；格中心占位检查不能替代完整足迹查询，native 寻路可能绕行。
保守闭格规则可能排除可行边，特别是地图边缘、窄道及缺失观察。
不宣称取得真实任意两点路径、最优路线或穿不过障碍的保证。
局部采样成本、SDK 边界行为、实际地图格坐标语义仍需实机验证。

## 同伴端点预约

- 每帧在 L2 冻结成员后构造 opening。固定成员若当前观察为 Move，
  记录其实际订单端点（Observed，含外部订单，仅为避让信息）。
  若当前 Idle 而最近一次 Move 已返回且未观察到达且距端点 >1，
  则保留 Pending，避免把未知的残余动作当作已取消。
- 逐 Actor 循环中，L3 可读取 opening 及当前帧先前 SDK 已返回 Move
  的端点（Returned）。核心准入重新检查该点与其他固定成员当前
  已观察位置、以及其他成员预约点的距离。小于授权间隔（默认 2）
  即拒绝；同一 Actor 自己的点不是冲突。
- Native no-call 不新增预约；已经可见的旧订单或 pending 在本帧
  不隐式删除。下一 accepted frame 重建全部预约，不长期维护分布式
  锁，不把预约当作物理占位或证明宿主接受。
- Rotation：tick 从首个 accepted frame 开始，拒绝帧不递增；
  固定 roster 按 tag 排序，再旋转 (tick−1) mod roster.len()。
  只轮换准入顺序，目标端点依然由每个 Actor 选择。
- 对有效 Actor 仅有同伴冲突导致候选受阻时，记录 PeerConflict；
  同相位连续等待达到原 feedback_timeout 后 PeerTimeout 并暂停
  该成员，L2 沿用原成员异常回撤机制。不是强制等待其他 Actor 的
  路径完成或自动抢占，轮换也不保证无饥饿。

该策略限定于固定任务内成员：非成员移动单位、敌人移动、互相交叉
的运动线段、实际物理碰撞和全局拥堵没有被解决；预约不是资源
花费 hold，不扩展单位授权或原始任务 claim。

## Trace v7 独立回放与实验 gate

`military-raid-coordination` 专用 v7。旧 v4/v5/v6 发射器不变，
Python 独立审计兼容 v1–v7。

v7 在 v6 的 operation/navigation 证据之上新增 graph：
policy、accepted tick、frame、tiles、actors（全部当前就绪 Zealot
位置）、opening 与 closing（预约来源与端点）。
blocks 增加 peer_conflict/peer_timeout。

独立 replay：

1. 检查不可变任务/Team/间距、图 frame、格数量、坐标与窗口、当前
   观测 Actor tags/成员位置。
2. 重放当前订单与此前返回 Move/世界效果，重建 opening。
3. 按轮换顺序依次计算每条 Move 的闭格 supercover，核查所有格与
   两跳 edge、同伴位置/预约间距。对 NoRoute 检查是否仍有支持的
   单调直行边。仅 SDK-returned Move 加入 closing；严格比较原记录。
4. 校验 PeerConflict 至少有可观察的局部边端点冲突，并核查连续
   PeerTimeout 窗口。不独立证明 L3 全搜索最优或所有备选均失败。
5. 观察已返回、通过图检查的 Move 后续位置效果，分开记录协调
   机会与任务成功。机会包括先前同阶段让行后的 Move，或当前有
   其他被同伴占用的有证据直行端点而 Actor 采用另一个合法端点。
   只有相应 Move 的后续观察进展计入 graph_coordination_progress_actors。
   没有因果归因。

实验 gate：完整原 Alpha 13 的双 Actor 到达、接敌、返航与往返 Move
观察；两名成员均有 v7 图约束 Move 观察效果，至少一名具有上述
协调机会后的观察效果。无协调机会但完成 raid 不足以验收该切片。
v6 恢复覆盖仍是独立实验，不强制 v7 必须同时产生绕障恢复。
无自动故障注入。

```bash
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
python tools/experiment.py --map "YourInstalledMap" --mode military-raid-coordination --objective 80 80
```

80 80 为示例坐标，不是探测到的敌人位置；应替换成所安装地图与
固定 Nexus 适配的目标。当前探索性值：2 Zealot，step 4、间距 2，
每成员去/返程最多 3 次恢复，最大单步目标距离增加 2，原 feedback
224 game loops。尚未进行实机选择与性能调参。

## 验证与下一步

| 验证 | 当前状态 |
|---|---|
| Python 审计与实验脚本测试 | 148 项通过（新增 23） |
| 新增 Rust 测试定义 | 7 项，未运行 |
| Cargo core tests/demo/native check | BLOCKED：工具链不可用 |
| Native SC2 实验 | NOT_RUN |
| 冻结规范 SHA-256 | 8 项一致 |
| 规范与研究结论 | C0 草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED |

证据在 validation/alpha13-2-coordination。合成日志来自测试构造，
不运行 Rust planner、不是 SC2 世界记录。真实实现编译/SDK/实机
未验证，不把测试通过解释为架构主张成立或竞技水平提高。

优先下一步：固定 SDK revision、真实编译和 SC2 验收，测量每帧
采样与规划开销；然后在合法边证据基础上设计多任务的 L1/L2 兵力
承诺、独占权移交及任务间预算，不让 Team 代替个体发命令。
E1 对照在相同观察/任务/计算预算下逐项消融 cell-edge、peer
reservation、轮换，记录真实完成率、停滞、冲突、失败退出及用时。
