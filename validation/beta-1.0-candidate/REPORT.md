# Beta 1.0 candidate source validation

- Python utility regression suite: 490 tests PASS (see python-tests.log), includes 4 synthetic evaluation-parser tests. These are not SC2 match tests.
- Static checks: delimiters and current vendored SDK identifier spellings, TOML package lock identity (see static-checks.log); these are not compiler/type checks.
- 12 unified-match Rust contract tests in tests/match_ai.rs, not run. All other Rust tests not run.
- Original repository vendor compatibility retained; no claimed SDK build or actual game result.
- Cargo/rustc and native SC2 not available here. No live matches performed. Medium win rate unknown.
- This candidate is not an evaluated stable Beta. See docs/BETA_1_0_EVALUATION.md for limitations and standard full-match evaluation protocol.
