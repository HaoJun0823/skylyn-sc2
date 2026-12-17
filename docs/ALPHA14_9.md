# Alpha 14.9 · Native Reproducibility Gate

基线 Alpha 14.8。新增 `tools/native_readiness.py`，在尝试原生编译前
验证三个可复现性前提：`rust-toolchain.toml` 必须指定精确 Rust
`x.y.z` 版本；`host-probe/Cargo.lock` 必须存在且含唯一的
`rust-sc2` Git 依赖 40 位 commit；本机 `cargo` 与 `rustc` 必须可执行。
审计还核对锁文件中的 SDK 仓库 URL。该工具只检查本地元数据，不下载
依赖、不生成锁文件、不编译、不启动 SC2。

当前仓库仍没有精确工具链文件和 `host-probe/Cargo.lock`，且执行环境
缺少 Cargo/rustc，因此 readiness 明确为 BLOCKED。没有猜测 SDK commit
或伪造 lock。CI native workflow 增加 `--require-ready`，缺少固定输入时
在编译前失败，避免把浮动 Git master 当成可复现构建。

## 操作步骤

1. 在拥有 Rust 环境的受控机器上选定并记录实际验证过的 Rust 版本，
   写入 `rust-toolchain.toml` 的 `channel = "x.y.z"`。
2. 执行一次受控 `cargo generate-lockfile --manifest-path host-probe/Cargo.toml`，
   检查锁文件中的 `rust-sc2` 来源与 commit，并审核依赖变更。
3. 提交 `host-probe/Cargo.lock`，此后只用 `cargo --locked` 构建。
4. 运行 `python tools/native_readiness.py --require-ready`，再运行
   `python tools/validate.py --scope all`。
5. 只有原生编译成功后，才执行固定 SDK revision、地图和客户端的 SC2 pilot。

## 当前验证

- Python 回归：485 项通过。
- 冻结规范：8/8 SHA-256 一致。
- Native readiness：BLOCKED（缺少工具链文件、Cargo.lock、Cargo/rustc）。
- Rust 编译：未运行；SC2 实机：未运行。

本版是可复现性门禁，不是已编译或已实机运行的发布版。
