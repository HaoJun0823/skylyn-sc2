# Alpha 13 · SC2 主动区域任务源码预览

直接基线：Alpha 12.7 Combined Defense Preview。SkyLyn v1.0 原始八份
冻结文档 SHA-256 保持不变，未修改规范，也未新增架构层。

## 研究问题

当 L1 由本地防御改为明确的主动区域任务时，是否仍可保持 Actor 主体性、
持续任务、单一执行准入、可撤销的授权与审计分离？
本版仅构建支持实验的实现切片，不预设架构性能优于其他方案。

| 层/边界 | 本轮变化 | 不承担的职责 |
|---|---|---|
| L0 | 当前真实 Zealot、合法可见敌人、可见可通行候选端点、任务空间约束 | 不推断隐藏敌人或宿主路线 |
| L1 | 固定家园、任务区域、人数、截止时间、接敌和返航条件，独立任务授权 | 不对每个 Actor 下达动作 |
| L2 | 等待、一次性小队冻结、阶段推进、授权/claim、召回与任务退出 | 不统一计算移动路径或目标 |
| L3 | 个体基于当前位置、自身武器与订单选择局部端点；同伴只影响评分 | 不变更任务目标与成员 |
| L4 | Session 同帧准入后调用 native adapter；复核身份、当前能力、范围、时限与合法目标 | 不另行授权、不自行改变阶段 |

```mermaid
flowchart TD
    W[Waiting] -->|完整授权队伍| A[Advancing]
    A -->|全部成员观察到达| E[Engaging]
    E -->|匹配 Attack 的健康下降观察| R[Returning]
    A -->|召回 / 时限 / 成员异常| R
    E -->|召回 / 无接敌证据 / 时限| R
    R -->|观察可交还的成员已到家| F[Finished]
    W -->|等待超期或基地不可用| P[Paused]
    A -->|无有效成员或基地不可用| P
    E -->|无有效成员或基地不可用| P
    R -->|返航超期或基地不可用| P
```

任何非终态可显式取消（Cancelled）。**召回不等于撤权**：
召回预授权剩余成员撤回；撤权或取消立即停止该实体的新准入，
不暗中发出 Stop，不承诺已经提交的原生动作被撤销。

## 任务契约

- `Operation::Decision` 固定 ID、Team、Nexus、home/objective、半径、胶囊形
  走廊、步长、人数、三段期限、无接敌超时与反馈限制。授权
  `Grant` 必须完全匹配任务、Team、人数。与 Defense 暂互斥。
- L2 只从已获得身份且已授权、无其他 claim、空闲并有移动能力的
  Guard 一次冻结全组；失败回滚分派。成员丢失、撤权或无法继续时，
  不补员，不将队伍身份当作命令主体。当前 native 模式固定两名。
- 在 Advancing/Returning 阶段，候选点必须在合法走廊内、局部步长内、
  朝阶段目标改善至少 0.25 游戏单位，且当前可见/静态可通行；
  Engaging 可在目标区域内向可见合法敌人靠近。
- 仅使用对地、可见、可选中且自身武器适用的目标型 Attack；
  同一目标在范围内才攻击。撤回阶段禁止新的 Attack。
- 共享 Alpha 06/12.7 已有订单关联、最小间隔、未反馈抑制、未知能力、
  no-call 与有限 attempts 机制；外部/不相关订单不抢占。
- 接敌成功证据：全员曾观察到达目标后，原 Attack 已返回且后续观察
  显示特定仍可见目标的生命/护盾合计下降，关联仍为 UNCONFIRMED。
  目标消失、SDK 返回或 Hold 不能满足条件。
- 完成：仅因 Contact 回撤且全组均观察到家、空闲或关联 Hold，
  才为 Completed；没有接敌、成员损失、召回为 ReturnedIncomplete。
  回撤超期、基地不可用或全组失去有效成员为 Paused。
  不宣称击杀、因果伤害、占领、获胜或路线安全。

## 实验与验收

```bash
python tools/experiment.py --map "YourInstalledMap" --mode military-raid --objective 80 80
# 仅在已准备 Rust/Cargo、SC2、地图且依赖可解析时实际启动
cargo run --manifest-path host-probe/Cargo.toml --bin protoss-military -- YourInstalledMap --military-raid 80 80
```

坐标必须替换成当前地图适合的操作者指定区域；80 80 并不是探测
得到的敌方基地。固定参数：两名成员，home 半径 14 / objective 半径 6，
局部步长 4 / 走廊 16 / 局部交战半径 8；launch/raid/return 截止
为启动 frame + 9500/14500/20000，接敌等待 896 game loops。
这些为探索性初值，尚未实机调参，不是冻结规范要求。

Trace v5 独立回放检查 v4 的预算、准入、获得身份与效果证据，并检查
不可变任务、固定成员、阶段与时间、局部 Move 端点和当前距离、
Contact 对应已返回 Attack、观察安全归队。实验还要求两名原成员
均有推进和回撤 Move 观察效果，且日志目标与请求吻合。
独立生产并行验收仍由原 military-parallel/defense 模式负责；
该任务验收不强制成员必须出自同一个并行 attempt 对。

本版验证表：

| 验证 | 状态 |
|---|---|
| Python 工具与合成日志测试 | 102 项实际通过 |
| Rust 新增 5 项测试定义 | UNTESTED |
| 核心编译、测试、native SDK 编译 | BLOCKED（Cargo/rustc 不可用） |
| SC2 原生对局与完整任务 | NOT_RUN |
| C0/C1/C2、E1/E2 | 映射草案 / UNTESTED / BLOCKED；E1/E2 UNTESTED |

限制：v5 重放不是可信宿主数据签名，不能从 trace 独立还原敌人生命
或敌人可见性原始数据，只校验已记录的 effect 与相应 Attack；
路径候选为局部可见端点而非完整路径，可能卡在障碍/未探索区域，
native 寻路也可能经过边界外。没有全局寻路、动态目标战略、双任务
协同、异构兵种、战争迷雾记忆或持续自适应撤退。本版不是完整竞技 Bot。

下一步：固定 SDK revision 并在可用环境编译、跑通旧 defense 与新 raid
实机证据；再增加可见区域中的路线失败恢复和任务间兵力分配，
最后预注册 E1 对照方案，记录计算预算、完成率、失效率和残余动作。
