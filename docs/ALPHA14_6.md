# Alpha 14.6 · Native Adaptive Execution & Explicit Approval（源码预览）

基线 Alpha 14.5，冻结 SkyLyn v1.0 规范不变。本切片连接既有 L1
稳定建议、外部明确批准、L2 跨 Team 调拨事务、L4 scoped native
调用和后续观察证据。不增加自动批准、独立 authority 或学习算法。

## 1. 两种原生实验模式

旧 `--military-fleet-evaluation` 保持初始 quota 2+2、无批准的
双队固定 pilot。新 `--military-fleet-adaptive X1 Y1 X2 Y2 RUN INBOX WAIT_MS`
使用同一 Nexus、Team 70/80、task 10/11，初始 quota 与 task
成员目标改为 1+1、已授权后备生产目标 2。目标坐标仍由外部指定。
选择 1+1 是为了尝试缺员下的转移，不主动损失单位、不限制合法
acquisition、不虚构观察；真实实验中可能根本没有稳定建议，
此时 gate BLOCKED 是有效的未覆盖结果。两种配置不是公平 A/B
对照，不计算因果收益。旧其他入口不变。

## 2. 从建议到单次外部批准

仅在 accepted callback 的 Core evaluation 与 native step 已发布后，
bridge 才从稳定 feedback.hint 建立 offer；未稳定 raw hint 不可批准。
协议为至多 512 字节 ASCII、严格数字、32 位小写十六进制 run：

```text
SKYLYN_APPROVAL_V1 RUN FRAME 90 ACTOR FROM TO FROM_TEAM TO_TEAM EPOCH EXPIRES MIN_NEW_SAMPLES
```

一次 offer 严格绑定 run、frame、固定 grant ID 90、actor、源/目标
task、源/目标 Team、源 epoch 1、建议有效期、最小新观察数。每
次运行最多四个 offer，每 accepted callback 最多一个，一旦 grant
签发就不再开放。文件 offer-FRAME.txt 只能新建；操作方从另一
终端读取具体建议，主动用确认串 RUN:FRAME:ACTOR 创建
approval-FRAME.txt。helper 使用同目录临时文件、原子 hard-link
发布且不覆盖；需要本地文件系统支持 hard-link。宿主轮询 25ms，
等待预算 100–30000ms，runner 默认 10000ms；不在等待循环执行
SDK 调用或 Session step。同步 callback 等待可能拖延游戏或导致
宿主超时，不宣称游戏被暂停，也不把墙钟时间当作游戏 frame。
只读、缺失、超时、不可读、格式错误、错 run/frame/字段、Session
拒绝等均不会自动得到授权。晚到文件不重新启用旧窗口。

使用私人、可信、本地目录；run token 区分会话而非身份认证。
文件协议无签名、无权限证明、无敌对文件系统竞争保证，不适于
开放网络或不受信任的共享目录；一致性哈希不等于真实人工授权。

Session::request_published_fleet_transfer 复核当前 Session accepted
frame、evaluation 已开启、当前实际 feedback::State::published()
与提交报告完全一致、request 精确匹配，再委托原
request_fleet_transfer。报告副本的伪造/陈旧 hint 不产生 grant。
原 L2 quota/member/claim/epoch 原子事务、quiet/new fresh Idle
窗口、原 L3 决策、L4 复核保留；批准不是执行指令，也不替代
全量约束。原 feedback 确认与 expiry 阈值未改，真实 callback
频率可能不满足现有 frame 条件，需实测，不能假定连续。

## 3. 本地运行与操作

先准备可用 Rust/Cargo、SC2、本地已安装地图与外部核实的 SDK
40 hex commit。runner 仍运行原 Core test/demo/native compile，
核对源码、lock 和唯一 SDK revision，失败不启动游戏。明确选用
adaptive，另开终端观察 runner 打印的 run ID 与 approval-inbox：

```sh
python tools/fleet_experiment.py --adaptive --map "<installed-map-name>" \
  --objectives X1 Y1 X2 Y2 --sdk-revision "<verified-40-hex-commit>" \
  --out runs/adaptive-01 --approval-wait-ms 10000
```

仅当出现 offer-FRAME.txt 且确实愿意批准该 actor/目标时，替换
以下 FRAME、RUN、ACTOR 为文件中的实际值，执行：

```sh
cat runs/adaptive-01/approval-inbox/offer-FRAME.txt
python tools/fleet_approval.py \
  --offer runs/adaptive-01/approval-inbox/offer-FRAME.txt \
  --confirm RUN:FRAME:ACTOR
```

没有自动确认模式；不批准则不执行该调拨。一个运行目录不可复用。
实验结束 runner 比对文件内容与 envelope、记录原始字节哈希及
源码/lock/log 哈希。独立日志审计可运行：

```sh
python tools/native_fleet_evidence.py runs/adaptive-01/native_run.log \
  --adaptive-run RUN --objectives X1 Y1 X2 Y2
```

独立审计校验日志内部一致性，只有 runner 额外核对真实文件。
原 no-approval CLI 保持兼容。

## 4. 新证据门槛

schema 1 envelope 新增 adaptive_external_approval start(run)、
offer(request) 与 approval(frame,status,received)，按同一已配对
accepted step 的边界严格排序。每个后续 accepted Core report
中的 grant 必须与唯一已签发 request 精确一致；无批准 grant、
重复 offer/approval、篡改或缺少应出现的 grant、伪造 epoch
或配对不一致均 FAIL。签发后没有更多报告则 BLOCKED。
审计基础仍是 schema 7→1 的独立重放及双源调用一致性。

Adaptive PASS 要求批准已签发且被后续 Core 观察、对应严格匹配
的 grant 消耗与迁移、同一 actor/目标 Team/Task 的 epoch 2 原生
scoped call returned，并在更晚的观察中对应同一调用的 arrived
或 target_hits_decreased。仅 SDK returned、MovedCloser、
StationaryObserved、no-call、cancelled、缺 end、未签发批准，
均不足 PASS。原 donor 任务可能 terminal，因此新门槛不要求
迁移后仍有同帧两队调用。原固定模式的双队 gate 不变。
returned/effect 都不是已经证明 native acceptance、因果、task
成功、物理无碰撞或竞技性能。

## 5. 本次验证与后续

471 项 Python 测试通过（新增 52：46 项 approval/配对审计、
6 项 runner 文件证据），8 项新增 Rust 测试定义未运行。
增加 CI synthetic Rust approval text/JSON exporter → Python
独立 fixture 检查；当前尚未运行真正 Rust exporter。
真实本地预检因缺少 Cargo/Rust 阻断，未启动任何 SC2 实验。
源码尚未编译，未验证 SDK 集成、原生调拨、实际时间预算、
真实损失或策略收益；C0 草案、C1 UNTESTED、C2 BLOCKED、
E1/E2 UNTESTED。

下一步优先解锁 Rust/Cargo 与真实 SDK revision，完成原生编译、
原固定 pilot 回归和 adapter callback 观测频率测量，再跑人工
批准 pilot；由真实证据决定是否需要新确认窗口策略。之后按
ALPHA14_4 和 STRATEGY_EVALUATION_PROTOCOL 预注册公平实验。
不要人为伪造损失以触发 grant，不把 synthetic PASS 当作实机。
