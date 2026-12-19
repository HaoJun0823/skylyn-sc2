# 对局记录归档 / Match Archive

本目录保存 SC2 实机对局日志，按**版本**分目录。日志是 `runs/` 原件的逐字节副本，
未做任何修改；`log_sha256` 可用于核对完整性。版本从日志头部的
`SKYLYN_MATCH_CONFIG version=...` 读取，不依赖文件名。

重新生成：`python tools/organize_match_archive.py`（幂等，不改动 `runs/` 原件）。
分析对局：`python tools/evaluate_match.py data/matches/<版本>/*.log ...`。

## beta-1.0-rc4

共 5 局：Victory 1 / Defeat 1 / 其它 3。

注：本组前两局 `EXIT_101` 是 AbilityId 4135 导致的 Rust panic（已在后续修复），第三局 `EXIT_3221225786` 是手动中断 (Ctrl+C)；只有后两局是完整对局。

| 日志 | 版本 | 难度 | 结果 | 结束帧 | 开始时间 | log_sha256(前12) |
|---|---|---|---|---|---|---|
| match-20261219-102956-772a394e4a46.log | beta-1.0-rc4 | [Medium](beta-1.0-rc4/match-20261219-102956-772a394e4a46.log) | EXIT_101 | 6536 | 2026-12-19T10:29:56.508125 | `bc391f98905f` |
| match-20261219-103103-8dc466a3af2e.log | beta-1.0-rc4 | [Medium](beta-1.0-rc4/match-20261219-103103-8dc466a3af2e.log) | EXIT_101 | 1816 | 2026-12-19T10:31:03.984347 | `6b4e039b65c3` |
| match-20261219-103516-271a1d72f0b8.log | beta-1.0-rc4 | [Medium](beta-1.0-rc4/match-20261219-103516-271a1d72f0b8.log) | INTERRUPTED | 0 | 2026-12-19T10:35:16.599792 | `aacb4970bef1` |
| match-20261219-103531-9e41500a4875.log | beta-1.0-rc4 | [Medium](beta-1.0-rc4/match-20261219-103531-9e41500a4875.log) | Victory | 14512 | 2026-12-19T10:35:31.620033 | `3f3c0b40c4dc` |
| match-20261219-103725-7469cb5d4ab2.log | beta-1.0-rc4 | [Harder](beta-1.0-rc4/match-20261219-103725-7469cb5d4ab2.log) | Defeat | 17640 | 2026-12-19T10:37:25.857529 | `309299b2c3b5` |

源码指纹（source_sha256）：`07b930ba578189135b6b69b16b44e24d424a6dad023c954a5f651555586f6387`, `704df838265e9acaf32f43cbf4300357add6356d839e112653ae385e3043511e`

## beta-1.0-rc9

共 5 局：Victory 3 / Defeat 2 / 其它 0。

本组 5 局均正常打完 (exit_code=0)，难度覆盖 Hard / Harder / VeryHard。

| 日志 | 版本 | 难度 | 结果 | 结束帧 | 开始时间 | log_sha256(前12) |
|---|---|---|---|---|---|---|
| match-20261219-161918-ea96fdcfe416.log | beta-1.0-rc9 | [Harder](beta-1.0-rc9/match-20261219-161918-ea96fdcfe416.log) | Defeat | 21224 | 2026-12-19T16:19:18.196935 | `239c669296dc` |
| match-20261219-162115-6dc2cdf40230.log | beta-1.0-rc9 | [Hard](beta-1.0-rc9/match-20261219-162115-6dc2cdf40230.log) | Victory | 19160 | 2026-12-19T16:21:15.515570 | `932db209be92` |
| match-20261219-162319-c9e443046a18.log | beta-1.0-rc9 | [Harder](beta-1.0-rc9/match-20261219-162319-c9e443046a18.log) | Defeat | 33368 | 2026-12-19T16:23:19.550020 | `a64d74468def` |
| match-20261219-162613-3db0269924a7.log | beta-1.0-rc9 | [Harder](beta-1.0-rc9/match-20261219-162613-3db0269924a7.log) | Victory | 39064 | 2026-12-19T16:26:13.441367 | `28f2e96a621d` |
| match-20261219-163004-e249e6b8b644.log | beta-1.0-rc9 | [VeryHard](beta-1.0-rc9/match-20261219-163004-e249e6b8b644.log) | Victory | 48448 | 2026-12-19T16:30:04.269285 | `8984b6fa7a44` |

源码指纹（source_sha256）：`40dc0158396f3f19df01ece62bdd8b76666b6d1a712c2a0434f7d890d5380480`

## legacy-trace

共 1 局：Victory 0 / Defeat 0 / 其它 1。

早期 protoss-pvp 探针日志，旧版 trace 格式，没有标准对局元数据。

| 日志 | 版本 | 难度 | 结果 | 结束帧 | 开始时间 | log_sha256(前12) |
|---|---|---|---|---|---|---|
| pvp-20261217-134228.log | unknown | n/a | INCOMPLETE | 1 | n/a | `e6d68fd6c1fe` |
