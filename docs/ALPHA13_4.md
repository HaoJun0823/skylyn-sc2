# Alpha 13.4 · 显式 Actor 任务交接与 tenure epoch（Core 源码预览）

基线 Alpha 13.3 Task Portfolio。冻结 SkyLyn v1.0 规范不变。研究问题：
在同一 Session、同一已授权生产 Team、多个既定区域任务之间，
如何区分历史成果/旧任务身份、现行控制权与新任务准入。不是增加
新的玩家授权、全局自主战略、异构兵种、独立 Team 或真正并行线程。

## 显式启用，不改变旧版的禁止复用政策

`Session::enable_portfolio_with_handoff(entries)` 安装原 2–4 任务
portfolio，附加 `handoff::Book`；老 `enable_portfolio` 仍无任何
复用权，原 schema 1/单任务 v1–v7 行为保持。新入口与旧防御/单任务
互斥。新模式仍用 `step_with_portfolio`，图快照必须覆盖全部任务
且匹配当前帧。旧 native 适配器未实现此模式。

Book 为每个曾分派 Actor 维护最新 `Lease{task,epoch}`。首次整组
分派为 epoch=1；显式交接后为 epoch=2。它是**本 Session 的任务
任期代次**，不是玩家授权代次、原生实体身份世代或密码学凭证。
原 `consumed: actor -> first_task` 历史保持不变；旧任务成员/尝试
记录不迁移。task ID 不可重启/复用，每 Actor 最多一次交接授权
（不论是否消耗），最多 32 个累计 grant，不实现链式交接、补员、
抢占、跨 Team、跨 Session 或撤权后再授予。一次性限额是探索性
选择，不是冻结规范要求。

## L1 授权与旧任务释放证据

调用 `Session::request_handoff(handoff::Grant)`，字段：
- id：独立、非零交接请求身份；
- actor：固定待交接 tag；
- from / to：既有且不同任务身份；
- expected_epoch=1；
- expires：严格大于当前帧、不晚于目标 launch_deadline；
  到该 frame 即不可提交。

请求不得自行启动命令、改变成员或提前锁住目标任务。目标必须
Waiting；source 必须 Finished、有 observed finished_frame、
该成员 Released；L2 当前已有 player grant、非 retired、无 claim、
军事 roster Guard、Book lease 对应旧任务 epoch1。源成员每个历史
attempt 必须 SDK-returned=true 且在该尝试之后、源 finished_frame
之前或该帧观察到对应效果：Move=Arrived（仅 MovedCloser 不足）、
Attack=TargetHitsDecreased、Hold=StationaryObserved。零尝试允许，
但仍须源任务真实经历已有状态机的 Finished/Released。接受
ReturnedIncomplete 的已稳定归队成员，不要求任务接敌成功。
Cancelled/Paused/Unavailable/Revoked 不属于成功释放证据。
同 ID/同 Actor 请求重发拒绝，不增加承诺；坏 request 无状态修改。

## 新鲜观察窗口与 L2 整组提交

每个 accepted frame 原生命周期观察和 claim reconcile 后：
1. 对 Pending grant 核查旧 lease、source/target phase、玩家授权、
   retired/roster/claim。丢失/撤权、目标不再 Waiting 等使 grant
   Invalidated。到期 Expired；显式 cancel_handoff 使 Cancelled。
   这些与 Consumed 均为终态，不可复活。撤权在旧任务已经 Released
   情况也作用于 grant，不授予遗留宿主动作撤回能力。
2. 使用严格晚于 issued_frame 的连续 accepted observations，
   Actor 当前 Idle、move_available=Some(true)、同时处于旧/新 home。
   连续两个合格样本且相邻位置欧氏距离 ≤0.25 才在当前帧 Ready。
   任何未知能力、非 Idle、不在 home 或位移过大都清零/重启窗口。
   错帧/缺图/非法图等拒绝帧不处理 grant，不计算 quiet 样本。
   两个样本可跨不等 game-loop 间隔，不宣称固定实际时长。
3. 原始新兵 Guard 池 + 当前 Ready 的交接 Actor 构成 pool。
   转移 Actor 只对绑定的 to 任务 eligible；没有 grant 不会复用。
   继续原 priority+task ID 的 strict priority、不 backfill、整组
   分派。即使 Actor Ready，也不能在目标还缺其他成员时提前
   换 lease/consume grant。等待其他 Actor 时每个新帧继续核查 quiet。
   严格优先级可能阻塞低优先级转移，减少利用率。
4. 整组先预核对 claim/eligibility/roster；launch 成功后在同步
   Session 事务写入 roster、claim、lease(epoch2) 并 consume grant
   （没有 SDK 调用穿插）；组内新兵 epoch1。失败回滚未提交的 roster
   并阻止后续拟分派，沿用原 InternalConflict 审计失败规则。
   不继承旧 Actor 的 L3 局部导航状态/目标/历史 attempt。旧任务
   Frozen roster 成为历史记录，与新任务同 tag 但不是有效双 claim。
   被允许转移的 Actor 若未被选中，grant 仍 Pending，下一帧若
   target 已启动则 Invalidated；不允许转移至别的任务。

## L3/L4 任期见证

原 operation 导航、恢复、图边、组内端点预约及能力检查保持。
在任务分派后，Session 唯一 claim 对所有任务继续有效。新
`handoff::Permit{actor,task,epoch,frame}` 从当前 Book 和 claim
生成，并在准入与 sink 边界再次对照当前 tenure。原 grants、
retired、roster Assigned(task)、op.active 和帧等检查仍必须通过。
`Session::permit_is_current` 仅为只读诊断；无外部提交 Permit 的
接口，不是持有 token 就能合法调用宿主。Permit 不绑定任意 action，
实际 command 必须来自当帧 L3 propose / L4 admit，原 sink 保持同步。
新 mode 调 `CommandSink::invoke_epoch(permit, command)`，默认
false，不回退旧 invoke_task/invoke。旧的原生/单任务适配器会拒绝
epoch 命令，而不是错用 task scope。SDK-returned 不代表接收/效果。
撤权后历史 lease 保留，但 claim/grant 已无；过期帧、错误任务、
旧/错误 epoch、无当前 claim 都不能满足诊断或新准入条件。

当前**没有真实宿主订单队列 drain / SDK 关联回执 / 玩家重授权
能力**。观察到两次 Idle 和效果只能建立保守静止证据，不是原生
不存在在途指令的证明；相同人工订单、实体身份连续性、宿主延迟
依然是开放问题。任何后续 native 适配需对此另建原生验收机制。
旧任务样本可记录 Actor 此后的 order，但不表示旧 task 拥有它。
不解决跨 task 运动路径、端点冲突或物理碰撞。

## 独立交接证据

`trace::handoff_step_line(seq, report)` 独立
`SKYLYN_HANDOFF` schema 2 JSONL（不是 native trace v8）。
schema 1 portfolio_step_line 对新报告返回 None，避免把允许交接的
trace 混为禁止复用的旧模式。保留原 v1–v7 与 schema 1 入口。
记录原候选、pool、固定任务、图/导航、priority、allocation、
consumed/claims，另加 leases_before/after、累计 handoffs（grant、
issued/ended frame、status、quiet 位置及 count）、调用时
task_epoch、combat_effects。旧历史 roster 不剪除；新的 block 仅
归属命令前当前 claim 的任务。无签名或终止标记。

`tools/handoff_evidence.py` 复用原 allocation replay 的共同检查，
独立重算新状态机：根据前一帧已见 task/候选/调用及旧 attempt
world-effect 历史核查授权签发，终态不可变、目标固定、过期、
撤权和 quiet 连续性；当前可用池、整组分派后消费 grant、首次
consumed 不变、lease 从 1 到 2、claim 和 call epoch 一致。
逐步重建每个动作对应此前 returned call 及合法效果类别，拒绝
重复/过迟效果。无因果证明，候选与效果仍是实现记录断言；不能
证明 trace 未删漏、真实原生身份、物理路线、真实订单已排空。
`--require-transfer` 至少一笔已提交转移并有 epoch2 SDK-returned
调用；只有授权/quiet、过期、或新 epoch no-call 则 BLOCKED。它是
核心交接证据门，不是 SC2 真实接受、任务完成或性能门。

## 验证与复现

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
# 配备 Rust/Cargo 后，从工程根执行真实 core fixture：
cargo test --offline --test military_session handoff_trace_export -- --nocapture > handoff-rust.log
python tools/handoff_evidence.py handoff-rust.log --require-transfer
```

CI core workflow 增加独立 Rust fixture 输出→Python replay 步骤；
旧 schema1 fixture bridge 保留。本轮实际运行 203 项 Python tests
PASS（新增 31），8 项冻结规范 SHA-256 一致。新增 4 Book 单元及
6 Session/Rust-export 测试定义，共 10 项，未执行。合成日志：
完整交接与新 epoch 调用 PASS；仅单次 quiet 与 expiry BLOCKED；
旧 epoch、缺失源效果、busy Actor 强行转移 FAIL。
`validation/alpha13-4-handoff/` 保存测试和故障输入/报告。
当前环境无 Rust/Cargo，core tests/demo/native compile BLOCKED，
Rust→Python bridge NOT_RUN，native handoff adapter NOT_IMPLEMENTED，
SC2 NOT_RUN。Synthetic Python tests 不是 Rust 执行，也不是游戏回放。
C0 草案；C1 UNTESTED；C2 BLOCKED；E1/E2 UNTESTED。

## 下一阶段

优先固定 rust-sc2 revision、完成编译及真实 v7 回归，研究
task/epoch scoped native adapter 与宿主订单反馈。不直接扩大权限。
Alpha 14.0 在实际证明基础上设计多 Team、跨任务端点协调、共同
预算与动态 L1 重规划；对照 strict/allow-backfill、静态分派/显式
交接，保留阻塞、空闲、归队、撤权与真实资源开销证据。
