# Alpha 14.5 · Native Fleet Integration & Experimental Runtime（源码预览）

基线 Alpha 14.4，冻结 SkyLyn v1.0 规范不变。本切片首次将现有
原生 protoss-military 宿主的单任务 L4 调用适配到显式多军团
Session permit，并建立 native-shaped envelope 与 Core schema 7
的配对证据。不是新的策略优化算法，也不是已完成实机验收。

## 1. 原生试验范围

新增明确 CLI 入口：

```sh
cargo run --locked --manifest-path host-probe/Cargo.toml --bin protoss-military -- \
  "<installed-map-name>" --military-fleet-evaluation X1 Y1 X2 Y2
```

两个目标是外部指定地图坐标，不是侦察出来的敌方基地；有限正数、
f32 下不同，Session 检查与基地的距离及原 mission 限制。
原生启动器仍是旧本地 run_vs_computer 入口（VeryEasy、随机种族）。
沿用已授权的生产后备池 4，明确 Team 70/80 各 quota 2，task 10/11
各 2 成员、固定同一个 Nexus，沿用原导航/graph/分配和 L4 约束。
install 失败不启动 Session，不自动创建其他授权。

新模式调用 enable_evaluation_fleet，**无自动或预设 handoff/transfer
grant**；保留 14.2–14.4 只读战略诊断。该 pilot 测试固定初始配置
下的双队协作、调用及效果，不验证真实跨队迁移、epoch 2 或战略
策略采纳。后续需独立批准通道及相应 gate。原单队、经济及其他
已有模式仍走旧入口。未改变生产或任务目标决策逻辑。

## 2. L0 与 L4 宿主桥

combat_adapter::observe_fleet 在一份观察中合并两任务合法可见地面
敌人集合，所有 owned ready real Zealot 共享这一 Actor facts 投影。
每 task 依本队历史 roster 优先，最多采样 8 Actor 的局部端点，
按任务交错合并并去重至既有 MAX_SITES（256）。每任务独立 sampling
graph，所有图与同一 frame/Actor 观察对齐；可见性先于 pathable，
非全图查询、物理路线或碰撞证据。使用既有 SDK 方法，不推断雾区
或添加自动地图选择。宿主能力尚未真实编译验证。

NativeSink::invoke_fleet 通过新的 core `native_fleet::Gate`。
Gate 每 callback 临时创建，只持有 ready tags、task→Team 固定配置、
frame、当 callback 已分派 Actor 和 attempts。检查：

- 仅 Raid / RaidRecovery，actor 与 permit 对应、任务处于活动 phase；
- Team/Task 静态配置、frame 严格相等、Actor 在当前 ready 投影；
- epoch 仅 1 或 2、非零有效 ID，同 callback 每 Actor 最多一次
  Gate-admitted invocation，即使 SDK 前拒绝也不重试。

Gate 不签发或独立认证 permit，不读取过时的上一报告 lease 来猜测
当帧迁移。Session 仍独立检查 grant、claim、真实 Team 归属、当前
lease epoch 及共享 board。宿主按 permit.task 查对应 operation、
navigation policy，复用 current_move_edge、invoke_raid/recovery
的同帧原生 identity/visibility/ability/local geometry 检查；
无 unscoped、task-only 或 epoch-only fallback。Gate admission
并不等于 SDK returned；原生观察失败可返回 false，原 Session
按 no-call 规则处理。所有 SDK returned 仍 native_acceptance=
UNCONFIRMED。该模式的实际 Session 不产生 epoch 2；通用 Gate
支持 epoch 2 语法不等于已验证原生迁移。

## 3. 配对日志

额外发出 `SKYLYN_FLEET_NATIVE ` schema 1 控制 envelope：

- start：初始 frame、明确 no-approval mode、task/Team 映射。
- 每 accepted callback：先 `SKYLYN_EVALUATION ` schema 7 Core 事实，
  再 step envelope；独立 accepted seq 与 callback 计数；
  当前 ready tags、未关联 native action_errors 数、实际 scoped sink
  invocation 的 task/team/actor/epoch/frame/Gate admission/SDK returned。
- rejected：不生成 Core report，accepted seq 不推进，attempt_count
  必须为 0；callback 计数仍推进。
- end：callback/accepted 终止计数。不要求拒绝帧严格递增，因为它可能
  就是重复或过期观察；所有 accepted frame 必须严格递增。

独立 tools/native_fleet_evidence.py 先配对、再复算 schema 7–1 全事实，
对齐 envelope attempts 与 Core calls（同顺序、同 permit、同返回
布尔），核对 ready 包含观测 Actor、精确 pilot policy、固定 quotas、
无 handoff/transfer、无 epoch 2。Gate 错配或拒绝合法 Core call 均
判 FAIL（即使宿主安全拒绝了命令）；缺 end / 双队效果不足为
BLOCKED。通过要求两个 Team 均有 returned 与之后关联的
Move progress/arrived 或 world health reduction，并有同帧两队
returned。该门槛是较严格的试验覆盖标准，不等于一定能在所有地图
出现。StationaryObserved 不计作 progress；action_errors 仅计数，
不能关联某条命令、不能判 SDK acceptance。日志不是经过认证的
 native 数据，不能证明实际胜率、因果、物理无碰撞或 task 成功。
后台若仅生成合成 trace，审计可通过结构，但不可作为实机证据。

## 4. 启动与锁定

建议使用新 tools/fleet_experiment.py，明确传入已安装 map、两个
objective、外部核实的 40 hex SDK commit，以及新证据目录：

```sh
python tools/fleet_experiment.py --map "<installed-map-name>" \
  --objectives X1 Y1 X2 Y2 --sdk-revision "<verified-40-hex-commit>" \
  --out runs/fleet-pilot-01
```

可选 --wine，默认 1800 秒 timeout。先运行原 core tests/demo/native
compile（最多每项 600 秒）。通过后核对预检的源码 manifest、
native Cargo.lock 字节 hash 及唯一 rust-sc2 git 来源的完整 commit
是否与预先选定 SHA 一致。无锁、错误 repo、commit 歧义、版本漂移、
工具缺失或预检失败时不启动 SC2。只有游戏启动使用 --locked，
不声称前置 cargo check 也使用 --locked（原 validate.py 可能解析/
更新 lock；需使用者预先准备已核实 SDK revision）。结束再比较源码、
lock、日志 hash，运行状态与配对审计皆 PASS 才是 pilot gate PASS。
证据目录不会覆盖。无需凭据、不接入在线对战、不自动安装工具。

独立审计：
```sh
python tools/native_fleet_evidence.py runs/fleet-pilot-01/native_run.log \
  --objectives X1 Y1 X2 Y2
```

## 5. 本次验证与下一步

419 项 Python（新增 49），包括 32 项 paired envelope/serializer
测试和 17 项实验预检/锁定测试，均 PASS；4 项新增 Rust 测试定义
未执行。CI 增加 Rust Gate synthetic exporter → Python 独立夹具
配对脚本（只证明语法及字段对应，不是 Session 或 SDK 实机运行）。
历史验证记录及 8 项冻结规范保持不变。

当前环境无 Rust/Cargo；core tests/demo/native_compile 均 BLOCKED，
新 pilot 的真实预检因工具缺失阻断，未启动 SC2。NativeSink 新源码
已编写但未编译验证、不宣称 native 功能可运行。未选择实际地图、
SDK revision 或实验样本量。C0 草案、C1 UNTESTED、C2 BLOCKED、
E1/E2 UNTESTED。实机观察频率可能与 14.3 确认阈值不匹配，不能
假定原生 callback 连续，更不能自动调高阈值掩盖缺口。

下一步先在真实工具链固定 SDK、运行 core + native 编译与 pilot；
再处理实际可观测资源/损失与明确的外部调拨批准、真实 epoch 2
匹配效果；之后才执行独立策略对照，按 14.4 协议预先固定样本量
和指标。不会把 synthetic PASS 扩展为原生符合性或已完成实机。
