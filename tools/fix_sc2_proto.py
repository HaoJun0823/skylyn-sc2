#!/usr/bin/env python3
"""让 host-probe 在本机工具链 / 国服客户端下可用。

做三件事，均幂等（可重复运行）：

1) 移除 sc2-proto 0.2.3 源码中的 `#![rustfmt::skip]` crate 级内部属性。
   Rust 1.99 稳定版把这种未注册的自定义内部属性判为不稳定特性（E0658），
   导致编译失败。该属性只是格式化提示，删除不影响运行语义。

2) 给 rust-sc2 的 `RunnerSingle::launch` 注入“连接模式”开关：
   设置环境变量 SC2_ATTACH_PORT 后，bot 不再自己启动 `-listen` 进程，
   而是连接由战网带 `-listen` 参数启动的已授权 SC2 实例。

3) 给连接模式加“就绪等待”：连上后循环 Ping，直到实例的 game_version
   非空才返回。全新 -listen 实例前几十秒 version 为空，抢跑 CreateGame
   会报 MissingMap；等待后即可正常开局。

用法：python tools/fix_sc2_proto.py
"""
import glob
import os
import sys

RSFMT = "#![rustfmt::skip]"

# ---- 补丁 2：连接模式 ----
ATTACH_MARK = "SC2_ATTACH_PORT"
ATTACH_OLD = (
    "\tpub fn launch(&mut self) -> SC2Result<()> {\n"
    "\t\tlet port = get_unused_port();\n"
    "\t\tdebug!(\"Launching SC2 process\");\n"
    "\t\tself.bot.process = Some(launch_client(&self.sc2_path, port, self.sc2_version));\n"
    "\t\tdebug!(\"Connecting to websocket\");\n"
)
ATTACH_NEW = (
    "\tpub fn launch(&mut self) -> SC2Result<()> {\n"
    "\t\t// skylyn-sc2 patch: attach mode for CN Battle.net.\n"
    "\t\t// SC2_ATTACH_PORT set -> connect to an already-authorized SC2 instance\n"
    "\t\t// launched by Battle.net with `-listen 127.0.0.1 -port <port>`, instead\n"
    "\t\t// of spawning our own `-listen` process (which lacks the CN auth token).\n"
    "\t\tlet attach_port = std::env::var(\"SC2_ATTACH_PORT\")\n"
    "\t\t\t.ok()\n"
    "\t\t\t.and_then(|s| s.trim().parse::<i32>().ok())\n"
    "\t\t\t.filter(|p| *p > 0 && *p <= 65535);\n"
    "\t\tlet port = attach_port.unwrap_or_else(get_unused_port);\n"
    "\t\tmatch attach_port {\n"
    "\t\t\tSome(_) => debug!(\"Attaching to existing SC2 on port {}\", port),\n"
    "\t\t\tNone => {\n"
    "\t\t\t\tdebug!(\"Launching SC2 process\");\n"
    "\t\t\t\tself.bot.process = Some(launch_client(&self.sc2_path, port, self.sc2_version));\n"
    "\t\t\t}\n"
    "\t\t}\n"
    "\t\tdebug!(\"Connecting to websocket\");\n"
)

# ---- 补丁 3：就绪等待 ----
READY_MARK = "Attach mode: waiting for SC2 instance"
USE_OLD = "\tprocess::{Child, Command},\n};"
USE_NEW = (
    "\tprocess::{Child, Command},\n"
    "\tthread::sleep,\n"
    "\ttime::{Duration, Instant},\n"
    "};"
)
READY_OLD = (
    "\t\tdebug!(\"Connecting to websocket\");\n"
    "\t\tself.bot.api = Some(API::new(connect_to_websocket(HOST, port)?));\n"
    "\t\tOk(())\n"
    "\t}\n"
    "\n"
    "\t/// Runs requested game.\n"
    "\tpub fn run_game(&mut self) -> SC2Result<()> {"
)
READY_NEW = (
    "\t\tdebug!(\"Connecting to websocket\");\n"
    "\t\tself.bot.api = Some(API::new(connect_to_websocket(HOST, port)?));\n"
    "\n"
    "\t\t// skylyn-sc2 patch: when attaching to an externally launched instance,\n"
    "\t\t// it may still be initializing (status=launched, empty game_version).\n"
    "\t\t// Sending CreateGame too early yields MissingMap. Poll Ping until the\n"
    "\t\t// instance reports a real game_version (up to 120s), then proceed.\n"
    "\t\tif attach_port.is_some() {\n"
    "\t\t\tdebug!(\"Attach mode: waiting for SC2 instance to become ready\");\n"
    "\t\t\tlet api = self.bot.api();\n"
    "\t\t\tlet deadline = Instant::now() + Duration::from_secs(120);\n"
    "\t\t\tloop {\n"
    "\t\t\t\tlet mut req = Request::new();\n"
    "\t\t\t\treq.mut_ping();\n"
    "\t\t\t\tlet res = api.send(req)?;\n"
    "\t\t\t\tlet ping = res.get_ping();\n"
    "\t\t\t\tif ping.has_game_version() {\n"
    "\t\t\t\t\tdebug!(\"Attach mode: SC2 ready (version {})\", ping.get_game_version());\n"
    "\t\t\t\t\tbreak;\n"
    "\t\t\t\t}\n"
    "\t\t\t\tif Instant::now() >= deadline {\n"
    "\t\t\t\t\tdebug!(\"Attach mode: SC2 not ready after 120s, proceeding anyway\");\n"
    "\t\t\t\t\tbreak;\n"
    "\t\t\t\t}\n"
    "\t\t\t\tsleep(Duration::from_millis(500));\n"
    "\t\t\t}\n"
    "\t\t}\n"
    "\t\tOk(())\n"
    "\t}\n"
    "\n"
    "\t/// Runs requested game.\n"
    "\tpub fn run_game(&mut self) -> SC2Result<()> {"
)


def fix_sc2_proto() -> int:
    home = os.path.expanduser("~")
    pattern = os.path.join(
        home, ".cargo", "registry", "src", "*",
        "sc2-proto-0.2.3", "src", "*.rs",
    )
    files = sorted(glob.glob(pattern))
    if not files:
        print("[1/3] 未找到 sc2-proto-0.2.3 源码缓存，跳过（可能未拉取依赖）。")
        return 0
    changed = 0
    for path in files:
        with open(path, "r", encoding="utf-8") as fh:
            lines = fh.readlines()
        kept = [ln for ln in lines if ln.strip() != RSFMT]
        if len(kept) != len(lines):
            with open(path, "w", encoding="utf-8") as fh:
                fh.writelines(kept)
            print(f"  [1/3] 已移除格式化标记: {os.path.basename(path)}")
            changed += 1
    print(f"[1/3] sc2-proto 兼容修复完成（本次处理 {changed} 个文件）。")
    return 0


def find_client_rs() -> str | None:
    home = os.path.expanduser("~")
    pats = [
        os.path.join(home, ".cargo", "git", "checkouts", "rust-sc2-*", "*",
                     "src", "client.rs"),
        os.path.join(home, ".cargo", "registry", "src", "*",
                     "rust-sc2-*", "src", "client.rs"),
    ]
    for pat in pats:
        hits = sorted(glob.glob(pat))
        if hits:
            return hits[-1]
    return None


def patch_attach() -> int:
    path = find_client_rs()
    if not path:
        print("[2/3] 未找到 rust-sc2 的 client.rs，跳过连接模式补丁。")
        return 0
    with open(path, "r", encoding="utf-8") as fh:
        src = fh.read()
    if ATTACH_MARK in src:
        print("[2/3] 连接模式补丁已存在，无需重复安装。")
        return 0
    if ATTACH_OLD not in src:
        print("[2/3] 警告：未找到预期的 launch() 代码结构，连接模式补丁未安装。")
        print(f"      文件: {path}")
        return 1
    src = src.replace(ATTACH_OLD, ATTACH_NEW, 1)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(src)
    print(f"[2/3] 连接模式补丁已安装: {path}")
    return 0


def patch_ready() -> int:
    path = find_client_rs()
    if not path:
        print("[3/3] 未找到 rust-sc2 的 client.rs，跳过就绪等待补丁。")
        return 0
    with open(path, "r", encoding="utf-8") as fh:
        src = fh.read()
    if READY_MARK in src:
        print("[3/3] 就绪等待补丁已存在，无需重复安装。")
        return 0
    if USE_OLD not in src or READY_OLD not in src:
        print("[3/3] 警告：未找到预期的代码结构，就绪等待补丁未安装。")
        print(f"      文件: {path}")
        return 1
    src = src.replace(USE_OLD, USE_NEW, 1)
    src = src.replace(READY_OLD, READY_NEW, 1)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(src)
    print(f"[3/3] 就绪等待补丁已安装: {path}")
    return 0


def main() -> int:
    fix_sc2_proto()
    rc1 = patch_attach()
    rc2 = patch_ready()
    print("完成。若刚安装补丁，请重新编译（bat 菜单 [4] 会自动执行 cargo build）。")
    print("注意：重编前需强制重编 rust-sc2（bat 菜单 [4] 已包含 cargo clean -p rust-sc2）。")
    return rc1 or rc2


if __name__ == "__main__":
    sys.exit(main())
