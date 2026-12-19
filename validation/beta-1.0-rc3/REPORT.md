# RC3 validation record

- Base: RC2 complete source archive; normal autonomous Medium Protoss PvP path retained.
- Python tool regressions: 500/500 PASS (498 prior plus two RC3 evaluator cases), not real match evidence.
- Unified match Rust contract cases: 36 (six new), not executed; cargo and rustc unavailable.
- Preflight: source/vendor/manifest/lock metadata PASS; native compilation BLOCKED_MISSING_TOOLCHAIN.
- Frozen architecture/contract/research documents and all 96 vendored files byte-identical to RC2.
- Source delimiter checks only. No Rust type check, native execution, SC2 match, successful skill attribution or measured improvement is claimed.
- RC3 logging distinguishes observed queues, later observed upgrades, unresolved queue endings, commitment population and release reasons. Stage timing fields are unmeasured until a real host run.
- See docs/BETA_1_0_RC3.md.
