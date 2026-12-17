# 来源与依赖

## 规范

本次使用用户提供的 `skylyn.zip` 中：
`skylyn/MANIFESTO.md`、`skylyn/ARCHITECTURE.md`、
`skylyn/CONTRACTS.md`、`skylyn/INVARIANTS.md`、
`skylyn/CONFORMANCE.md`、`skylyn/RESEARCH.md`、
`skylyn/docs/PROJECTS.md`、`skylyn/docs/DECISIONS.md`。
规范原文不随本实现重复分发，不修改。哈希见 `spec-hashes.json`。

## 宿主接口

- https://github.com/UltraMachine/rust-sc2 — 公开 README（Git 依赖、
  #[bot]、Player、on_start、on_step、on_end、run_vs_computer）。
- https://docs.rs/rust-sc2/latest/rust_sc2/ — 已发布 1.1.2 API 文档。
- https://docs.rs/rust-sc2/latest/src/rust_sc2/game_data.rs.html —
  GameData、UnitTypeData 的公开字段。

本次仅核对公开说明及已发布 API 文档，未完整取得 Git master 源码，
未核实当前 commit 或编译。探针依赖 Git 版本，须在首次构建后固定 revision。
未复制 VERA20K 或第三方 Bot 实现代码。后续复用前核查许可证并记录来源。


## Alpha 03 source inspection
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/unit.rs
  (visible/neutral/mineral checks, available abilities, orders, command buffer)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/game_state.rs
  (observation game loop, available ability query, score)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/score.rs
  (reported cumulative mineral collection statistic)

API shapes inspected; Git revision remains unpinned and compilation untested.


## Alpha 04 source inspection
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/bot.rs
  (worker-specific placement query, visibility)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/unit.rs
  (build progress, ability and cargo checks)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/game_state.rs
  (power source tag, supply cap, own-player ability queries)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/game_data.rs
  (cost, food provided)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/geometry.rs
  (Point2)
Public API inspected, not compiled against a pinned Git revision.


## Alpha 05 source inspection
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/unit.rs
  (powered state, construction progress, abilities, orders and commands)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/game_state.rs
  (power sources, action errors and player observation)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/bot.rs
  (owned unit groups, visibility, resource preparation and placement queries)
Public API shape inspected; not compiled against a pinned Git revision.


## Alpha 06 source inspection
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/unit.rs
  (current visibility, alliance, orders, can_attack_unit, in_range, command)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/bot.rs
  (current enemy group, is_visible, is_pathable)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/ids/ability_id.rs
  (Move/Attack/Hold aliases)
Public API shape inspected; not compiled against a pinned Git revision.
