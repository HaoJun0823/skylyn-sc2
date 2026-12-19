# rust-sc2 vendor 本地兼容补丁（致上游）

> 本文记录对 `vendor/rust-sc2`（源自 UltraMachine/rust-sc2）的本地修改。
> 修改**仅在项目内 vendor 副本**进行，未改动上游仓库，也未改动 SkyLyn 的
> L0–L4 规范。所有改动都以行内注释 `skylyn-cn-compat` 标记，方便 grep 审阅。
> 记录人：hy3，日期 2026-12-19。

## 1. 背景：一次被误认为"提前获胜"的崩溃

在国服 Battle.net 客户端（`game_version 5.0.15.98370`）上跑标准的
Protoss vs Protoss（Medium，地图 `LadderTest/AutomatonLE`）时，两局对局都在
看似正常进行中突然结束。用户观察到"还没打完就获胜/结束了"。查实机日志后
确认：**那不是胜负判定，而是 bot 进程 panic 崩溃（`exit_code=101`）**。

证据（保留在 `runs/`）：

| 日志 | 最后帧 | 结局 |
|---|---|---|
| `match-20261219-102956-*.log` | 6536 | `panicked ... There's no AbilityId with value 4135` |
| `match-20261219-103103-*.log` | 1816 | 同上 |

两局里没有任何 `victory/defeat/game_result` 记录；唯一的 `result=` 是一句
`CantBuildLocationInvalid`，与胜负无关。客户端画面弹出结束，是因为受控进程
崩溃断线，被 SC2 判为异常终局——不是 bot 打赢或打输。

## 2. 根因

上游 rust-sc2 从 protobuf 解析枚举 ID 时，模式是：

```rust
AbilityId::from_u32(id).unwrap_or_else(|| panic!("There's no `AbilityId` with value {}", id))
```

这些枚举表（`src/ids/ability_id.rs` 等）是从某个特定版本 SC2 的 `Abilities.dat`
生成的**静态表**。国服客户端会下发表里没有的 ID：

- 崩溃值 **4135** 落在 `DummyAbil`（暴雪内部/编辑器占位能力）区间
  （枚举里 4130–4140 整段缺失；0..4434 范围内共有约 2837 个空洞，属正常现象）。
- `from_u32(4135)` 返回 `None`，`unwrap_or_else` 执行 `panic!`，**整个进程退出**。

这不是配置错误，是上游解析策略的健壮性缺陷：把"游戏下发了未知枚举值"
这种正常情况当作不可恢复错误。只要是枚举表落后于客户端版本，或客户端有
内部/新增能力，就会触发。

## 3. 本补丁做了什么

把 vendor 内全部 **11 处** `unwrap_or_else(|| panic!(...))` 改为兜底到该枚举
真实的 `= 0` 成员（null 哨兵值），未知 ID 不再杀死进程：

| 类型 | 兜底值 |
|---|---|
| `AbilityId` | `AbilityId::NullNull` |
| `UnitTypeId` | `UnitTypeId::NotAUnit` |
| `BuffId` | `BuffId::Null` |
| `UpgradeId` | `UpgradeId::Null` |
| `EffectId` | `EffectId::Null` |
| `Visibility` | `Visibility::Hidden` |

涉及文件：`src/unit.rs`(4)、`src/action.rs`(3)、`src/game_state.rs`(3)、
`src/pixel_map.rs`(1)。

**为什么只兜底到 null、不改游戏逻辑**：这些 ID 只用于"这个订单/单位/buff
是什么"的识别。未知 ID 兜底成 null 后，对应的订单/效果被忽略（等价于 bot
不认识它），对局继续。对 bot 而言，"忽略一个未知能力"严格优于"整个进程死亡"。
SkyLyn 的 L0–L4 授权链路和 `src/` 业务代码一行未改。

## 4. 可复现与幂等

补丁脚本：`tools/vendor_patch_unknown_ids.py`

- 幂等：重复运行不再改动（检测 `skylyn-cn-compat` 标记）。
- 在**任意 vendor 刷新/重新 vendoring 之后重跑一次**即可重新应用。
- 运行：`python tools/vendor_patch_unknown_ids.py`
- 脚本会校验"无残留 panic-on-id 站点"。

验证（本机 rustc/cargo 1.99.1）：
- `cargo test`（根 crate）：全绿
- `cargo build --release --bins`（host-probe）：`Finished`，含 `protoss-match.exe`

## 5. 给上游的建议（根治方向）

本补丁是止血，不是根治。上游可考虑：

1. **改用非 panic 的解析策略**：为这些 ID 类型引入 `Unknown(u32)` 变体，或让
   `FromProto` 返回 `Result`/Option，由调用方决定是否跳过。永久消除"未知值即崩溃"。
2. **跟进生成表版本**：当前枚举表滞后于客户端；新版本 SC2（尤其国服 5.0.15）
   有新增和内部能力。定期从目标客户端的 `Abilities.dat` 重新生成。
3. **加回归测试**：至少覆盖"收到一个表里没有的 ID 不应 panic"。

## 6. 影响范围小结

- 改动：仅 `vendor/rust-sc2/src/*.rs` 共 11 处 + 本补丁脚本/文档。
- 未改：SkyLyn 核心库、`src/` 业务逻辑、L0–L4 规范、官方验证数据。
- 效果：对局不再因未知 ID 崩溃；实机胜率仍需重新跑对局验证（本补丁不等于
  "已能获胜"，只是"能完整打完"）。
