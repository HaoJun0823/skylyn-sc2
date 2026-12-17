# Alpha 14.0 · Multi-Team Fleet 与跨团队端点协调（Core 源码预览）

基线 Alpha 13.4。冻结 SkyLyn v1.0 规范不变。本轮研究如何以单一
受授权生产后备池组织多个有独立身份、成员额度、任务及当前控制
范围的作战 Team，并在共享观察条件下避免跨任务的端点重复承诺。
不是 SC2 多玩家、多进程或独立原生生产管线；所有操作仍在同一
Session、固定 Nexus 与同一既有军事生产授权之内。

## 1. Team 身份与显式额度

Session::enable_fleet(teams, entries, separation) 新增 opt-in。
fleet::TeamGrant{id,parent,priority,max_members} 明确 2–4 个
独立 combat Team ID；每支 1–8 个累计成员额度，parent 必须是原
军事生产 Team ID（作为 reserve 身份，不直接拥有战术调用）。
Team ID 不得等于 parent、其他 Team、任务、原经济/生产/建造/军事
或已存在供应承诺 ID；未来供应/第二 Gateway 的身份检查也保留
这些 ID。2–4 个原 portfolio task 均须归属已授权 Team，每 Team
至少一个任务；单任务规模不得超过 Team 额度。

总额度不得超过原 military grant_capacity（已批准累计 Zealot
获取数，且不超过原生产 count），因此 Team 不得重复承诺同一份
未来兵力授权。全部 Team/grant/task/graph/navigation 先校验，再
一次性安装；非法配置不留下部分 Fleet。原 defense/operation、
单 Team portfolio13.3、handoff13.4 与 Fleet opt-in 互斥；旧模式
不自动得到多 Team 权限。

fleet::Fleet.members 是持久 Team enrollment ledger：
- L2 只登记军事 roster 中已有真实观察、live grant、非 retired、
  无 claim、Guard 且以前未归属的后备 Actor。
- 按 Team priority 升序、Team ID 升序，补到累计 max_members；
  每次选最小 tag。登记本身不代表 Actor 已满足 home/Idle/Move
  launch，也不产生任何宿主命令。
- Team 归属与 task claim 分离；归队、任务取消/暂停、丢失或撤权
  不清除历史 membership。每 Team 累计额度不自动补齐死亡、
  不创建新 grant、不借用其他 Team 成员。故可能有后备空闲、
  先登记的非 Idle Actor 阻塞 Team、实际可用兵力低于额度。
  这是探索性的静态分区，不是最优编成或动态兵力调拨算法。
- 仍共享原一个生产预算、资金 hold 与 Military acquisition roster；
  此版没有独立 Team 资金钱包或根据 Team 需求自动增产。

## 2. Task 分派与权限

同一帧所有任务先 observe 生命周期并统一 reconcile；再登记 Team
成员，之后原 L2 全组分派。候选须符合原 guard/grant/claim/consumed
或显式 handoff Ready，并且属于目标 task.Team。每 Team 内沿用
strict priority / no backfill；同一 Team 高优先级等待阻塞该 Team
低优先级请求，但不阻塞另一 Team 的独立资源承诺。实际 command
dispatch 仍按全局 (task priority, task ID) 及原组内 tick rotation，
所有新组 claim 先提交才进入 L3。内部事务失败回滚未提交 roster，
记录 InternalConflict 并阻止后续拟提交；审计失败不伪称成功。

Fleet 默认启用 Alpha 13.4 lease 与一次显式 handoff，**只限同一
Team 内**。旧任务归队、历史效果、两帧 Idle 稳定样本、整组提交、
task epoch 1→2 等规则不变。跨 Team 转移明确拒绝；不重写 Team
membership。释放 task claim 不等于退出 Team。

fleet::Permit{team,task:handoff::Permit} 在原 Session admission
现场由已授权 Team membership、Task claim、Actor、epoch、frame
共同得出。原 roster、grants、retired、op.active、L3/graph 能力
检查继续生效。新 CommandSink::invoke_fleet(permit,command)
默认 false，不回退 invoke_epoch、invoke_task 或 invoke；旧 native
adapter 不会误执行多 Team 指令。普通经济/生产仍使用既有 invoke。
fleet_permit_is_current 仅为只读诊断，不能提交动作；Fleet
中旧 task-only permit_is_current 返回 false。Scopes 是 Session
任期与身份诊断，不是玩家授权代次或可外部重放 token。

## 3. 共享 endpoint board

在整组 claim 提交后，L2 创建有限当前帧 board，覆盖所有已登记且
当前可见的 Team Actor（包括 Guard、已释放甚至 retired 但仍可
观察者）；可观察不代表可控制。全局分离阈值由显式 separation
设为 1–3 且不大于任何任务 step（fixture 2）。保留原各 task
graph snapshot、组内 peer separation 与导航约束，取两套约束的
共同可行性。Board 只共享观察/预约，不指定路径、攻击目标或命令。

- 按 tag 读取实际 Move order 的端点为 Observed（含外部订单）。
  如果当前 Idle、存在最新 lease 对应的上次 SDK-returned Move，
  尚未 Arrived 且当前距端点 >1，保守记录 Pending。
  用当前 lease（不是旧历史 roster）查询 attempt。
- 每任务开始前接收当帧 board；原 L3 peer_free 除组内限制，还
  检查全部 board 成员的当前 pos 与 opening/此前 Returned 端点。
  端点距其他位置/预约小于 separation 则不可用，Actor 自己的
  观察或预约不构成冲突。原 L3 可选替代端点或等待；原 peer
  timeout 路径仍有效。两跳恢复只把实际执行的第一跳加入预约。
- 原 L4 准入重新调用既有 graph/peer 约束；SDK-returned Move
  追加 Returned 到原 task graph 和共享 closing；no-call 不追加。
  进入下一 task 前传递更新的同帧 board。所有 task 结束保存共同
  closing。下一 accepted frame 重建，原已观察订单不被篡改。
  保守处理旧预约，不声称真实 native 接受；无自动释放路径锁。

边界：这不是连续物理碰撞/两段交叉运动/占位足迹/障碍保证。仅对
已登记且可见 Zealot 的当前位置及端点约束；未观察或未登记单位、
敌人、友军其他兵种、动态拥堵、实际路径和建造区域仍未覆盖。
没有跨 Team 避让公平性，先 dispatch 会占据端点，可能出现饥饿、
超时或不可行保守退出；不把任务顺序解释为最优战术调度。

## 4. 独立 Fleet 诊断与 gate

trace::fleet_step_line(seq, &report) → SKYLYN_FLEET schema 3，
不是 native trace v9。原 v1–v7、schema1、schema2 保留；旧
portfolio/handoff trace 入口拒绝 Fleet 报告。新增团队 grant/parent/
capacity、members_before/after、每帧 enrollments、共同 board 的
frame/separation/actor(pos, order, Move point)/opening/closing、
call.fleet_team；另保留当前 task/claim/lease、effects 与 graph。

tools/fleet_evidence.py 在原 allocation/handoff 独立 replay
公共检查之上重新计算：
1. Team IDs/额度与固定策略、按授权 reserve 与 Team rank 复算
   累计 membership，禁止换队/重复登记或 loss 后暗中补额度；
2. per-Team eligible/blocked 与整体 claim、同 Team handoff、
   call 的 Team/Task/Epoch/Frame 对照；
3. 根据当前 enrolled observations 及历史当前 lease 的 returned
   Move/effect 重放 Observed/Pending，按命令顺序复算共享 closing，
   距离不足、no-call 虚假预约、遗漏/多余点全部拒绝。也检查
   实际 Move 第一段、Recovery lookahead 的记录 cell-edge 与
   corridor；不是完整 v7 任务/导航/世界效果 replay。
4. 探索性 gate --require-coordination 要求至少一帧两个不同 Team
   各有 SDK-returned 调用，并存在后一 Team returned Move 的
   **局部直行候选端点**与前面另一 Team 同帧 returned 端点相同，
   该候选在 step/corridor/目标单调进展、当前 sites 与 cell
   evidence 下可成立，而实际采用另一满足共同间距的 endpoint。
   这是有限的跨 Team 预约机会证据，不独立确认全候选搜索/最优、
   L3 因果归因、实际移动效果或碰撞避免。普通并行但没有这一
   机会的合成记录只通过内部一致性，gate BLOCKED。

没有签名、终止标记或宿主证据认证；输出可审计内部断言，
不能推断遗漏 observation/trace、玩家授权来源或 SDK 接收。
CI Rust fixture export→Python replay 检查通路，仍未执行。

## 5. 运行及证据

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
# 已具备 Rust/Cargo 时，从仓库根目录执行：
cargo test --offline --test military_session fleet_trace_export -- --nocapture > fleet-rust.log
python tools/fleet_evidence.py fleet-rust.log --require-coordination
```

本轮实际 229 项 Python tests PASS（新增 26），8 项冻结规范
SHA-256 一致。新增 3 Fleet 单元、1 per-Team allocator 单元及 7
Session/Rust-export 定义，共 11 项，未执行。独立合成回放：
两 Team 并行+端点替代机会 PASS，等待与无跨 Team 机会的并行
BLOCKED；共享端点冲突、错误 Team、重复 enrollment FAIL。
记录见 validation/alpha14-0-fleet。Synthetic fixture 未运行
Rust planner。实际 Rust/Cargo 不可用，core tests/demo/native
compile BLOCKED，Rust→Python bridge NOT_RUN，Fleet native adapter
NOT_IMPLEMENTED，SC2 NOT_RUN。C0 草案、C1 UNTESTED、C2 BLOCKED、
E1/E2 UNTESTED。不得视为原生竞争性能或架构主张已成立。

## 6. 下一阶段 Alpha 14.1

优先固定 SDK revision，执行真正 Rust 编译、CI bridge、旧 v7
实机回归，之后为 Team/Task/Epoch scope 实现真正 native adapter。
再研究动态 L1 重规划与 L2 显式跨 Team 资产调拨（审批/额度转移/
旧订单反馈/成员历史），不直接允许自动抢占或放开全局控制权。
对照固定 Team 分区 / 单 Team portfolio 与共享 board 开关时，保持
观察、任务、权限、CPU 预算一致，记录等待、失败、资源利用率、
真实效果证据与耗时，不用合成调用数证明竞技能力。
