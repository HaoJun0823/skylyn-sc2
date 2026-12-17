# Alpha 13.3 · 多任务兵力承诺与独占分派（Core 源码预览）

基线 Alpha 13.2。冻结 SkyLyn v1.0 规范不变。该切片首先研究同一个
已有生产 Team 中，多个 L1 区域任务如何共享有限、已授权的 Actor，
并安全地在同一 accepted observation 内运行互相独立的 L3 planner。
并非多个线程、多个宿主玩家或多个独立生产 Team；不引入新兵种。

## L1 承诺与 L2 顺序

新建 `portfolio::Entry` 明确包含 priority、原 operation::Decision、
Grant、navigation::Policy 和 local_graph::Policy。每次 Session 最多
安装一个含 2–4 条任务的固定 portfolio；每条任务可要求 1–8 名成员
（同时不得超过原军事生产目标 count）。任务 ID 不得重复或与原
Session 的经济/建造/军事任务、Team、供应承诺冲突。每条任务仍绑定
原固定 Nexus、当前合法 home 与生产 Team。单任务 operation/defense
和 portfolio 互斥。错误条目拒绝整个安装，不留半份任务或新授权。
同内容不同任务 ID 是不同承诺。总需求允许超过生产目标，这只代表
竞争请求，不代表 L2 已预留全部单位或未来一定可满足。

每个 accepted frame：
1. 先完成原观察一致性检查（图快照 key 精确等于所有任务 ID，全部
   当前帧且各自满足 v7 局部采样约束），再更新原经济、生产、军事
   与授权观察。缺图、多图、错帧或非法格拒绝整个帧，不推进 tick。
2. 所有任务先观察生命周期、撤权、归来、截止期限与成员状态，随后
   统一 reconcile claims；保持原生产、资金与工人账本。
3. 从现有军事 roster 中取 Guard、当前已观察、已授权、非退休、
   无 claim、从未被本 portfolio 分派过的 tags。对每个 Waiting 任务
   再要求原 launch eligibility：在 home、Idle、move_available=true。
4. 按 (priority 升序, task ID 升序) 排序。整组选择当前合格的最小
   tags，一次性提交全部 roster/claim；不足则不分派任何成员，并阻塞
   本帧剩余低优先级 waiting 请求。已经运行的任务不受等待队列影响。
   这是刻意保守的 strict priority/no-backfill 规则：可能有空闲兵力、
   饥饿、整体吞吐下降，不保证最优或公平。上级等待任务截止、撤销
   后，不再阻塞下级。允许多个整组在同一帧成功启动。
5. 逐任务（同一排序）进入**原** L3 / L4 operation planner，保持
   原 graph、局部恢复、任务走廊、当前能力、反馈、组内端点预约。
   原 Session 的授权、退休、全局 Actor claim 和军事 roster 的
   Assigned(task) 都通过才可进入 sink。每个任务独立 graph tick、
   组内 Actor 轮换和任务状态。L2 不选战术端点或目标敌人。
6. 命令进入 `CommandSink::invoke_task(task, command)`。这是显式
   task-scoped 入口，默认返回 false，**不会**降级调用旧 invoke。
   旧版宿主只支持单任务，不能误执行 portfolio raid。现阶段只有
   core fixture 实现 scoped sink；普通经济/生产命令仍走原 invoke。
   true 只代表测试 sink/SDK 返回，不等于 SC2 接受或世界效果。
7. 继续原 Session reconcile，回收已结束、暂停、撤权 Actor 的当前
   claim；consumed 历史映射永久保留到本 Session 结束。即使 Actor
   回归 Guard，也不进入另一个 portfolio 请求。无自动补员、抢占、
   跨任务复用或授权代次转换。撤销单任务与召回单任务分别通过
   cancel_portfolio_task / request_portfolio_return，互不修改他组。
   如果内部整组提交失败，回滚已写 roster、拒绝后续拟分派，并
   标记 InternalConflict；独立审计对此失败，不声称事务已成功。

实现文件：`src/portfolio.rs`（固定承诺、纯分派函数及证据类型）、
`src/session.rs`（统一 claim、图输入/生命周期、共享准入）。
`Session::enable_portfolio(entries)` 与
`Session::step_with_portfolio(o, co, mo, fo, graphs, sink)` 是核心
库入口，**未添加 native CLI 实验模式**，不能把旧 SC2 单任务实验
改名为多任务运行。

## 证据与验收边界

`trace::portfolio_step_line(seq, &report)` 返回独立前缀
`SKYLYN_PORTFOLIO` schema 1 JSONL。原 v1–v7 trace 及其 Python
审计器不变；旧 Rust step_line 函数显式拒绝 portfolio 报告，防止
伪造单任务验收。每个 accepted frame 记录：
- roster 候选输入（tag, state, 当前 grant/retired/claim, pos, idle,
  move_available）、初始 pool、分派前后累计 consumed。
- 每任务的 priority, phase_before, decision、冻结成员、navigation、
  graph、allocation 请求的 eligible/available/selected 与阻塞原因。
- 所有组提交后/命令前的 portfolio claims、命令的现场 witness、
  帧结束的 claims_after。旧生产/预算 trace 不包含于独立格式。
- SDK-returned / no-call 分开，不合并为真实接受；按已接受帧计数
  seq 从 1 连续递增。不含完整性签名或终止记录。

`tools/portfolio_evidence.py` 从记录候选字段重新计算 pool、
launch eligibility、排序、整组选取与阻塞规则，逐帧重建 consumed、
核查 immutable policy 与成员集合、旧 claim 的延续、前后 claim、
单帧每 Actor 至多一个 command witness、graph key/frame/tick 和
task dispatch 顺序。错误记录拒绝。加 `--require-parallel` 要求至少
一帧两个不同任务各有一个 SDK-returned 调用；仅有等待或只有单组
调用报告 BLOCKED。这是核心分派证据门，不是任务完成、真实接受、
有效对局或性能门。候选字段来自实现断言，独立脚本不鉴别 SC2
宿主来源，也不重放完整 v7 geometry/订单/世界效果、生产证据。
未证明没有漏记输入或末尾截断；应保留完整 CI stdout。
同一 roster 跨组端点、交叉路线、跨任务动态冲突并未协调；v7
预约只对任务内固定成员生效。无多 Team 创建，未覆盖交接代次。

## 运行和研究复现

```sh
python -m unittest discover -s tools -p 'test_*.py' -v
python tools/validate.py --scope all
# 在已配备 Rust 工具链的环境，从仓库根执行：
cargo test --offline --test military_session portfolio_trace_export -- --nocapture > portfolio-rust.log
python tools/portfolio_evidence.py portfolio-rust.log --require-parallel
```

CI core workflow 增加以上 Rust 生成证据 → Python replay 的桥接。
当前尚无 Rust/Cargo，桥接没有运行，不能断言 Rust 输出与 Python
检查器已互操作。合成 Python fixture 不执行 Rust，不是 SC2。

本轮实际：172 项 Python tests PASS（新增 24）；3 项纯 allocator
Rust test、6 项 Session/bridge Rust test 定义未执行。8 项冻结规范
SHA-256 一致。合成日志：两任务同帧调用 PASS；只等待 BLOCKED；
重复分派及释放后复用均 FAIL。详见 `validation/alpha13-3-portfolio/`。
Core tests/demo、native compile BLOCKED；SC2 portfolio NOT_RUN
（且 native adapter 尚未实现 task-scoped dispatch）。C0 草案，
C1 UNTESTED，C2 BLOCKED，E1/E2 UNTESTED。

## 下一步：Alpha 13.4

先获取固定 SDK revision 和真实编译证据，闭合旧 v7 实机回归，随后
研究 explicit handoff：L1 明确接收任务与权限，L2 对旧 task quit/
取消、在途订单与新鲜可观测 idle 设立 transfer candidate，验证
授权代次和 claim 的原子交换，新的 L3 从观察重建意图；旧意图
即使被缓存也不能跨 task/epoch 入 L4。之后才设计 native adapter
task ID→固定授权的无歧义分派和跨组预约。比较 strict no-backfill 与
显式 L1 允许的 backfill，在同一资源/观察/目标下记录利用率、等待、
截至期限失败及并行执行证据，不将吞吐解释为竞技强度。
