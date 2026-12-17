# 第一阶段：协议错误字段核实

时间：2026-12-16
方法：直接解析已保存的原始 protobuf 二进制，检查 HasField / error 值 / ListFields

## 核心结论

所谓"假错误"（error=1）**确实是 proto2 枚举默认值，不是真实协议错误**。
证据：成功响应里 `HasField("error") == False`，但 `get_error()` 返回 1。
proto2 的 optional 标量/枚举字段未设置时，getter 返回枚举第一个值（此处 MissingMap=1 / MissingParticipation=1），
`ListFields()` 里根本没有 error 字段——证明字段未在字节流中出现。

## 原始证据表

| 响应 | status | HasField("error") | get_error() | ListFields() | error_details |
|---|---|---|---|---|---|
| 成功 create (map_data) | 2 init_game | **False** | 1 (默认值) | 空 | '' |
| 成功 join | 3 in_game | **False** | 1 (默认值) | [('player_id', 1)] | '' |
| map_path create（未建局） | 2 init_game | **False** | 1 (默认值) | 空 | '' |
| 失败 join（map_path 之后） | 1 launched | **True** | 6 (LaunchError) | [('error',6),('error_details','无法验证产品授权…')] | 真实中文提示 |

## 关键纠正（推翻前一份实验报告的说法）

1. 之前写"map_path 的 CreateGame 报 MissingMap(1)"是**错误解读**：
   真相是它的 HasField("error")=False，即**根本没设置 error**，不是报 MissingMap。
   它只是 status 停在 init_game、没真正建局。get_error()=1 是默认值的假象。
2. "假错误"判断的正确方法是 `HasField("error")`，而不是看 `get_error()` 的数值。
3. 唯一真实的 error 是 map_path 之后那次 join：HasField=True, error=6，error_details 为
   "无法验证产品授权…"。这是真错误，判定依据成立。

## rust-sc2 字段存在性判断核实

检查 `~/.cargo/git/checkouts/rust-sc2-*/d583f6b/src/client.rs`：

- 187 行 `if res_create_game.has_error()`  ← 有保护
- 313 行 `if res_create_game.has_error()`  ← 有保护
- 637 行 `if res_join_game.has_error()`    ← 有保护
- 190/316/638 行的 `get_error()` / `get_error_details()` 均在上述 has_error() 分支内部

**结论：rust-sc2 已正确使用 `has_error()` 判断可选字段存在性，不会因 proto2 默认值误报。**
因此不能把 LaunchError 归咎于 rust-sc2 误判——它是真实设置的 error=6。

## 允许/禁止

- 允许：用 has_error() 为 false 来忽略"未设置的默认 error 字段"（这是 proto2 语义，正确）。
- 禁止：无条件忽略所有 error。凡 has_error()==True 的（如 error=6 LaunchError）必须如实上报。
- 本阶段没有修改任何代码，只做只读解析。
