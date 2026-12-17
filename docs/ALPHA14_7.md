# Alpha 14.7 · Runtime Verification Preview

基线 Alpha 14.6。保留原冻结 SkyLyn v1.0 规范与批准/调拨语义。本切片新增
原生 `on_step` 回调墙钟计时记录，用于测量 callback 执行耗时、相邻 callback
间隔和 SC2 game-loop frame 增量。记录由 RAII guard 输出，即使 callback
提前返回也会生成；外部批准同步等待的时间会包含在 callback elapsed 中。

## 1. Timing record

每个 `ProtossMilitary::on_step` 输出一条 `SKYLYN_RUNTIME_TIMING` JSON 行：

- `iteration`：宿主 callback iteration；
- `frame`：当前 SC2 observation game loop；
- `callback_elapsed_us`：本次 callback 从进入到退出的墙钟微秒数；
- `callback_interval_us`：本次 callback 开始与上次 callback 开始之间的墙钟微秒数；
- `frame_delta`：相邻 callback 的 game-loop frame 差值。

首条记录的 interval/frame delta 必须为 null。iteration 必须递增，game
frame 不得倒退。计时不暂停游戏，不证明 SDK 已接受动作，也不将墙钟间隔
解释为游戏内时间。

## 2. Independent audit

```sh
python tools/runtime_timing.py runs/fleet-pilot-01/native_run.log \
  --min-samples 2 --out runs/fleet-pilot-01/runtime-timing.json
```

`fleet_experiment.py` 自动生成 `runtime-timing.json` 并将其作为 pilot 完整性
门槛：缺少至少两个样本、字段错误、iteration 不递增或 game frame 倒退时，
结果为 BLOCKED/FAIL。报告包含 callback elapsed 与 interval 的 median、p95、max，
以及 frame delta 分布。统计为描述性数据，不推断策略优劣或 callback 频率
是否满足所有 SC2 场景。

## 3. Validation

Python 合成审计验证 schema、顺序、缺样本和 frame 回退。新增 6 项 Python 测试（5 项解析器测试、1 项 Runner 集成测试）。Rust host-probe 计时 guard 尚未编译；真实 SC2 callback timing 尚未采集。
当前环境无 Cargo/rustc，原生编译与游戏运行保持 BLOCKED。必须在具备固定
SDK revision、地图和 SC2 客户端的机器上运行 pilot，再依据真实 callback
间隔评估 14.6 的确认窗口与批准等待参数；不应先行调整稳定策略参数。

## 4. Frozen specification recovery

Alpha 14.6 工程包带有 `docs/spec-hashes.json`，但未包含其列出的 8 份冻结
规范文件。本版从用户提供的 `skylyn.zip` 原样恢复这些文件，并逐一验证
SHA-256 与 manifest 一致。文件内容未修改；后续版本必须继续保留它们。
