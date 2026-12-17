# Alpha 14.1 · Adaptive Fleet：显式跨 Team 兵力调拨（Core 源码预览）

基线 Alpha 14.0。冻结 SkyLyn v1.0 规范不变。本轮把静态 Team
分区扩展成 **受 L1 显式批准的、有限动态额度与已登记 Actor
的原子迁移**，保留全局排他 claim、原任务历史、共享 endpoint
board、原导航准入及默认拒绝宿主边界。不是自动战略重规划、
多玩家/多生产管线、通用连续战场调度或撤销原生订单协议。

## 1. 两种显式模式

- 原 Session::enable_fleet(teams, entries, separation) 仍为固定
  Team 累计额度；原 request_handoff 继续只限同 Team。
- 新 Session::enable_adaptive_fleet(...) 先复用完全相同的授权
  和配置原子验证，再安装当前 quota ledger。TeamGrant 的
  max_members 是**初始**额度，保持不变，实时 Team quota 另存。
  初始 2–4 Team，每队 1–8，任务人数不超过初始额度，总和
  不超过现有军事 grant_capacity。Portfolio::team_quota(team)
  只在 adaptive 模式返回实时额度；team_of 返回实时成员归属。
- request_fleet_transfer(handoff::Grant) 是独立显式入口。
  from/to 是已定义任务 ID，Team 从不可变 task decision 推导；
  不是任意 Team/Actor 对的权限，也不修改任务决策。
  原 handoff grant 的 Actor、expected_epoch=1、expires 和历史
  single-use 限制适用，包括同 Team handoff 与跨 Team 合计
  每 Actor 只可有一条 grant 记录（即使取消）、总记录最多 32。
- 调入方当前 quota 必须小于 8。调出方当前 quota 必须大于 0；
  调拨后可以成为 0（因为该 Team 所有任务都已终止）。
  暂时只允许源任务所在 Team 在**上一 accepted dispatch 报告**
  中全部任务已处于 Finished/Paused/Cancelled，且当前仍全部
  terminal。帧间刚 cancel 的 task 需等下一 accepted 报告，
  不允许同帧间操作直接把取消当已观察终止。
- 每 Session 同时最多一个跨 Team grant Pending；同 accepted
  frame boundary 只签发一次，不允许取消/撤权边界立即新签发，
  下一 accepted boundary 再考虑；同 Team handoff 不占此槽。

当前 quota 是累计历史成员容量，不是实时存活数。成员撤权、死亡、
丢失或无调用都不自动补齐额度。只移动一个既有成员及一枚额度，
绝不改变原生产授权/资金、Team ID、Actor tag 或 task 决策。

## 2. 转移状态机与提交边界

    Source finished + returned effects settled
      -> external approved request (no membership/quota change)
      -> Pending (observe two new stable Idle samples at both homes)
      -> Ready (only target task; no membership/quota change)
      -> whole-group precheck + roster assignment + operation.launch
      -> single synchronous commit:
         membership[from -> to], quota[from -1, to +1],
         claim[target], lease[target, epoch 2], grant Consumed
      -> original dispatch via Fleet Permit {Team, Task, Actor, Epoch, Frame}

申请时必须符合原 h::settled：源任务 Finished、该历史成员 Released，
每个原 SDK-returned Move/Attack/Hold attempt 都有符合类别且在
finished_frame 以内的新鲜观察效果。Actor 继续有原 live grant、
非 retired、Guard 且无 claim；目标任务 Waiting，expires 不晚于
launch_deadline。后续 accepted observation 重新检查其合法性，
原 quiet window 两次 Idle/Move 可用/两 home 内/0.25 距离约束
不变。被拒绝的帧、重复帧、未知/不可用 ability 不累加 quiet。
撤权/loss、过期（frame >= expires）、取消或 target 不再 Waiting
都阻止转移；target 在同帧由其他组先启动时 Pending 记录将在
下一 accepted frame 失效，不会调入已启动组。

L2 用 Ready grant 特许一名异队 Actor 进入指定 target 的 eligible，
其他任务（包括同 target Team 的其他任务）无权选择他。原按
Task(priority,id) 排序、按 Team 独立 no-backfill、最小 tag 与
整组冻结 roster 规则不变。若组不够 size，不搬额度或加入 roster。
若未成功 launch，原 roster assignment rollback，quota、历史
membership、lease 和 grant 均不提交。申请时只允许一个跨队
Pending grant，所以预算不会被两个 transfer 候选同时承诺。

成功 launch 后才在同一同步 Session（无中间 host callback）
更新成员归属与两个额度，再执行原 claim/lease commit。源历史
operation roster/首次 consumed 不改写；目标租约 epoch 2。由于
当前 quota 与成员数量一起移动，归纳保证：

    sum(current_quota) = sum(initial_grants) <= grant_capacity
    0 <= quota(team) <= 8
    cumulative_enrolled(team) <= quota(team)

未迁移的 Actor 不变；今后 reserve enrollment 按当前 quota，
但依旧排序 Team 初始 priority/id，故不是每帧全局最优重编组。
已经完成或失败的任务不能重启；已移入成员的任期不再申请第三次
分派。Committed transfer 后 SDK no-call 仍释放 task claim，
但不撤销已消费批准/额度/成员/lease。不能把逻辑提交误称为原生
调用成功，也不能自动回拨或重试。

## 3. 指令与共享观察

仍使用原 fleet::Permit 与 invoke_fleet；移动后旧 Team、旧 Task、
旧 epoch 和旧 frame 均不匹配。新 Team 没有获得其他 Actor 权限；
保留实际 grants/retired/claim/roster/op.active/L3/L4 验证。原
invoke_fleet 默认 false，不回退旧 sink，故现有 SC2 NativeSink
还不能执行 adaptive fleet 指令。

当帧共享 endpoint board 在全部 task 组分派之后创建，同一
Actor tag 迁移不改变可观察集合。旧任务已经 settled、当前
Quiet Idle，无 unresolved Move 要迁入新 task。新任务重新独立
生成命令；原任务 graph/snapshot 和全局 endpoint separation
准入继续生效。两次 Idle 和观察效果不证明原生订单队列排空，
endpoint board 也不证明全路径碰撞避免或原生因果归属。

## 4. 审计与研究对照

trace::adaptive_step_line → SKYLYN_ADAPTIVE schema 4（核心独立
诊断，不是 native v8/v9）。原 v1–v7、schema1–3 保留，固定
fleet/handoff/portfolio 入口拒绝 adaptive 报告。新增 rebalance:
quotas_before/after（含 0），transfers 每个为
[actor, from_team, to_team, handoff_grant_id]；fleet.teams 仍为
不可变初始 grant，members_before 是 L2 开始前，members_after
是全组提交后。既有 handoffs、leases、claims、combat_effects、
board 和 calls 保留。

tools/adaptive_evidence.py 在独立 replay 既有任务、权限、观察
与端点规则之上重新构建当前 quota、enrollment、Ready 候选、
donor 上一报告 terminal、grant slot 及 whole-group 事务。拒绝
额度伪造、早期转移、历史 roster 篡改、错误 Team/epoch、重复
事件、缺失事件、超额目标、取消/过期/撤权后消费。验证每帧
前后 quota 守恒与累计成员约束。 --require-rebalance 必须有
跨 Team 事务和对应 actor/target epoch-2 SDK-returned call；
只有同队 handoff 或没有实际 returned、或只等待时，研究 gate
BLOCKED。验证的是记录内部一致性，不是签名/终止标记/原生
授权来源、真实接受或遗漏 observation 审计。原 v7 仍负责其
独立单任务实机证据范围。

合成匹配对照：同样的 5 个候选观察帧和任务决策，固定模式无
跨队授权，在第 11 帧目标仍等待；adaptive 在第 9 帧后的外部
授权、两新鲜 Idle 之后，第 11 帧目标 launch，额度 1+1 -> 0+2。
这是策略能力的构造性例子，不是实际 Rust 或 SC2 运行、不代表
资源利用率统计优势或战术优化因果证明。

## 5. 验证与复现

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
# 已具备 Rust/Cargo 后：
cargo test --offline --test military_session adaptive_trace_export -- --nocapture > adaptive-rust.log
python tools/adaptive_evidence.py adaptive-rust.log --require-rebalance
```

本轮实际 261 项 Python tests PASS（新增 32），8 项冻结规范
SHA-256 一致；新增 2 Fleet 单元与 8 Session/fixture Rust 测试
定义，未执行。真实 Rust/Cargo 不存在，Core tests/demo/native
compile BLOCKED；CI Rust→Python bridge NOT_RUN，Fleet native
adapter NOT_IMPLEMENTED，SC2 NOT_RUN。证据存
validation/alpha14-1-adaptive；历史验证记录原样保留。
C0 草案、C1 UNTESTED、C2 BLOCKED、E1/E2 UNTESTED。

## 6. 下一阶段建议

优先在真实 Rust/Cargo 与锁定 SDK revision 下完成 core 编译、
fixture bridge、旧 v7 实机回归、再开发真正 scope-safe native
adapter。架构研究下一步可引入只读 L1 建议层：根据 deadline、
可用成员缺口、观测风险/收益估算和迁移等待成本生成有界建议，
与本版显式批准协议分离，绝不隐式授权。之后以匹配地图/种族/
观察、固定随机种子、真实 CPU 预算及重复实验比较固定 Fleet、
人工批准 adaptive 与建议驱动 adaptive。不得用合成调用数
替代真实效果/绩效。
