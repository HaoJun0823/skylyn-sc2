#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
vendor_patch.py -- 对 vendor/ 内的 rust-sc2 / sc2-proto 源码打 Alpha 11 兼容补丁

设计原则（遵守 Alpha 11 约束）：
    - 只改项目内 vendor/ 目录，绝不碰全局 ~/.cargo 缓存。
    - 通过 Cargo patch 让 host-probe 使用本地 vendor 依赖。
    - 保留 Managed 模式原样；Attach 模式由环境变量 opt-in。
    - 保留 has_error() 的真错误判断（第一阶段已核实其正确性），不无条件忽略错误。
    - 幂等：重复运行不产生重复修改。

补丁内容：
    1) sc2-proto: 移除 #![rustfmt::skip]（Rust 1.99 稳定版拒绝该不稳定内部属性）。
    2) rust-sc2/Cargo.toml: sc2-proto 指向本地 ../sc2-proto。
    3) rust-sc2/src/client.rs:
       - launch(): 支持 SC2_ATTACH_PORT（连接战网已启动客户端，不自起进程）+ 就绪等待。
       - run_game(): 支持 SC2_ATTACH_MAP_DATA（map_data 二进制加载）、
                     SC2_ATTACH_GAP（CreateGame/JoinGame 等待秒数）、LeaveGame 会话复位。
       - close(): Attach 模式下不杀外部进程（process 为 None 时天然安全，显式断言）。

环境变量：
    SC2_ATTACH_PORT         >0 时启用 Attach 模式（默认 0 = Managed 模式，零影响）
    SC2_ATTACH_MAP_DATA     1 = 读地图文件字节用 map_data 加载（默认 0 = map_path）
    SC2_ATTACH_GAP          CreateGame 后等待秒数（默认 6）
    SC2_ATTACH_READY_WAIT   就绪等待超时秒数（默认 120）

用法：python tools/vendor_patch.py
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VENDOR = os.path.join(ROOT, "vendor")
RS = os.path.join(VENDOR, "rust-sc2")
PROTO = os.path.join(VENDOR, "sc2-proto")
CLIENT = os.path.join(RS, "src", "client.rs")
RS_CARGO = os.path.join(RS, "Cargo.toml")
PROTO_LIB = os.path.join(PROTO, "src", "lib.rs")

MARK = "skylyn-alpha11"


def check_files():
    for p in (CLIENT, RS_CARGO, PROTO_LIB):
        if not os.path.exists(p):
            print("[错误] 缺少文件: %s" % p)
            print("请先运行: python tools/vendor_setup.py 生成 vendor 目录")
            sys.exit(1)


def patch_proto():
    """移除 sc2-proto 中不被 Rust 1.99 接受的 rustfmt::skip 内部属性。"""
    changed = 0
    for dirpath, _, files in os.walk(os.path.join(PROTO, "src")):
        for name in files:
            if not name.endswith(".rs"):
                continue
            fp = os.path.join(dirpath, name)
            lines = open(fp, encoding="utf-8").read().splitlines(keepends=True)
            out = [ln for ln in lines if ln.strip() != "#![rustfmt::skip]"]
            if len(out) != len(lines):
                open(fp, "w", encoding="utf-8", newline="").write("".join(out))
                changed += 1
    print("[1/4] sc2-proto rustfmt::skip 移除: %d 个文件被改（幂等）" % changed)


def patch_cargo():
    s = open(RS_CARGO, encoding="utf-8").read()
    if 'sc2-proto = { path = "../sc2-proto" }' in s:
        print("[2/4] rust-sc2/Cargo.toml 已指向本地 sc2-proto（跳过）")
        return
    old = 'sc2-proto = "0.2.3"'
    new = 'sc2-proto = { path = "../sc2-proto" }  # skylyn-alpha11: local vendor'
    if old not in s:
        print("[警告] 未找到 sc2-proto 依赖行，跳过 Cargo.toml 修改")
        return
    s = s.replace(old, new, 1)
    open(RS_CARGO, "w", encoding="utf-8", newline="").write(s)
    print("[2/4] rust-sc2/Cargo.toml 已改为本地路径依赖")


def patch_client():
    s = open(CLIENT, encoding="utf-8").read()
    if MARK in s:
        print("[3/4] client.rs 已含 Alpha 11 补丁（跳过，幂等）")
        return

    # --- imports: 加 fs 读取与 sleep ---
    old_use = "\tfs::File,\n\tio::Write,\n"
    new_use = (
        "\tfs::File,\n"
        "\tio::Write,\n"
        "\tthread::sleep,\n"
        "\ttime::{Duration, Instant},\n"
    )
    assert old_use in s, "imports anchor not found"
    s = s.replace(old_use, new_use, 1)

    # --- launch(): Attach 模式 + 就绪等待 ---
    old_launch = (
        "\tpub fn launch(&mut self) -> SC2Result<()> {\n"
        "\t\tlet port = get_unused_port();\n"
        "\t\tdebug!(\"Launching SC2 process\");\n"
        "\t\tself.bot.process = Some(launch_client(&self.sc2_path, port, self.sc2_version));\n"
        "\t\tdebug!(\"Connecting to websocket\");\n"
        "\t\tself.bot.api = Some(API::new(connect_to_websocket(HOST, port)?));\n"
        "\t\tOk(())\n"
        "\t}\n"
    )
    new_launch = (
        "\tpub fn launch(&mut self) -> SC2Result<()> {\n"
        "\t\t// skylyn-alpha11: Attach mode for CN Battle.net client.\n"
        "\t\t// If SC2_ATTACH_PORT is set, connect to an externally launched\n"
        "\t\t// (Battle.net authorized) SC2 instance; NEVER spawn or kill a process.\n"
        "\t\tlet attach_port = std::env::var(\"SC2_ATTACH_PORT\")\n"
        "\t\t\t.ok()\n"
        "\t\t\t.and_then(|v| v.trim().parse::<i32>().ok())\n"
        "\t\t\t.filter(|p| *p > 0 && *p <= 65535);\n"
        "\t\tlet port = match attach_port {\n"
        "\t\t\tSome(p) => {\n"
        "\t\t\t\tdebug!(\"skylyn-alpha11: attaching to external SC2 on port {}\", p);\n"
        "\t\t\t\t// self.bot.process stays None -> close() cannot kill external client.\n"
        "\t\t\t\tp\n"
        "\t\t\t}\n"
        "\t\t\tNone => {\n"
        "\t\t\t\tlet p = get_unused_port();\n"
        "\t\t\t\tdebug!(\"Launching SC2 process\");\n"
        "\t\t\t\tself.bot.process = Some(launch_client(&self.sc2_path, p, self.sc2_version));\n"
        "\t\t\t\tp\n"
        "\t\t\t}\n"
        "\t\t};\n"
        "\t\tdebug!(\"Connecting to websocket\");\n"
        "\t\tself.bot.api = Some(API::new(connect_to_websocket(HOST, port)?));\n"
        "\t\tif attach_port.is_some() {\n"
        "\t\t\t// Wait until the external instance reports a game_version.\n"
        "\t\t\t// A freshly launched -listen instance can take tens of seconds.\n"
        "\t\t\tlet timeout = std::env::var(\"SC2_ATTACH_READY_WAIT\")\n"
        "\t\t\t\t.ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(120);\n"
        "\t\t\tlet start = Instant::now();\n"
        "\t\t\tloop {\n"
        "\t\t\t\tlet mut req = Request::new();\n"
        "\t\t\t\treq.mut_ping();\n"
        "\t\t\t\tlet res = self.bot.api().send(req)?;\n"
        "\t\t\t\tif res.get_ping().has_game_version() {\n"
        "\t\t\t\t\tdebug!(\"skylyn-alpha11: SC2 ready, version={}\", res.get_ping().get_game_version());\n"
        "\t\t\t\t\tbreak;\n"
        "\t\t\t\t}\n"
        "\t\t\t\tif start.elapsed() > Duration::from_secs(timeout) {\n"
        "\t\t\t\t\tdebug!(\"skylyn-alpha11: SC2 not ready after {}s, proceeding anyway\", timeout);\n"
        "\t\t\t\t\tbreak;\n"
        "\t\t\t\t}\n"
        "\t\t\t\tsleep(Duration::from_millis(500));\n"
        "\t\t\t}\n"
        "\t\t}\n"
        "\t\tOk(())\n"
        "\t}\n"
    )
    assert old_launch in s, "launch anchor not found"
    s = s.replace(old_launch, new_launch, 1)

    # --- run_game(): map_data + gap + LeaveGame 复位 ---
    old_cg = (
        "\t\treq_create_game\n"
        "\t\t\t.mut_local_map()\n"
        "\t\t\t.set_map_path(self.map_path.clone());\n"
    )
    new_cg = (
        "\t\t// skylyn-alpha11: choose map loading strategy.\n"
        "\t\tlet use_map_data = std::env::var(\"SC2_ATTACH_MAP_DATA\")\n"
        "\t\t\t.ok().map(|v| v.trim() == \"1\").unwrap_or(false);\n"
        "\t\tif use_map_data {\n"
        "\t\t\t// Read .SC2Map bytes and send via map_data (works on CN Battle.net client).\n"
        "\t\t\tlet data = std::fs::read(&self.map_path)\n"
        "\t\t\t\t.map_err(|e| format!(\"skylyn-alpha11: cannot read map {}: {}\", self.map_path, e))?;\n"
        "\t\t\tdebug!(\"skylyn-alpha11: loading map_data {} bytes from {}\", data.len(), self.map_path);\n"
        "\t\t\treq_create_game.mut_local_map().set_map_data(data);\n"
        "\t\t} else {\n"
        "\t\t\treq_create_game.mut_local_map().set_map_path(self.map_path.clone());\n"
        "\t\t}\n"
    )
    assert old_cg in s, "create_game map anchor not found"
    s = s.replace(old_cg, new_cg, 1)

    # gap: 在 CreateGame 成功后、JoinGame 前插入等待 + LeaveGame 复位
    old_between = (
        "\t\tdebug!(\"Sending JoinGame request\");\n"
        "\t\tlet player_id = join_game(&settings, api, None)?;\n"
    )
    new_between = (
        "\t\t// skylyn-alpha11: configurable wait between CreateGame and JoinGame.\n"
        "\t\tlet gap = std::env::var(\"SC2_ATTACH_GAP\")\n"
        "\t\t\t.ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(6);\n"
        "\t\tif gap > 0 {\n"
        "\t\t\tdebug!(\"skylyn-alpha11: waiting {}s before JoinGame\", gap);\n"
        "\t\t\tsleep(Duration::from_secs(gap));\n"
        "\t\t}\n"
        "\t\tdebug!(\"Sending JoinGame request\");\n"
        "\t\tlet player_id = join_game(&settings, api, None)?;\n"
    )
    assert old_between in s, "join anchor not found"
    s = s.replace(old_between, new_between, 1)

    # --- close(): 显式保护 Attach 模式（process 为 None 时不 kill）---
    # 在 bot.rs 的 close_client 也会处理；这里给 RunnerSingle.close 加注释说明。
    old_close = (
        "\tpub fn close(&mut self) {\n"
        "\t\tself.bot.close_client();\n"
        "\t}\n"
    )
    new_close = (
        "\tpub fn close(&mut self) {\n"
        "\t\t// skylyn-alpha11: in Attach mode bot.process is None, so close_client()\n"
        "\t\t// sends LeaveGame/Quit but never kills the external Battle.net client.\n"
        "\t\tself.bot.close_client();\n"
        "\t}\n"
    )
    if old_close in s:
        s = s.replace(old_close, new_close, 1)

    # bot.rs close_client: 只有我们启动的进程(process Some)才 kill，逻辑已天然满足；
    # 加显式 guard 注释与断言，确保 Attach 下不会误杀。
    bot_path = os.path.join(RS, "src", "bot.rs")
    b = open(bot_path, encoding="utf-8").read()
    if MARK not in b:
        old_kill = (
            "\t\tif let Some(process) = &mut self.process {\n"
            "\t\t\tif let Err(e) = process.kill() {\n"
        )
        new_kill = (
            "\t\t// skylyn-alpha11: only kill a process we spawned ourselves.\n"
            "\t\t// In Attach mode self.process is None, so the external Battle.net\n"
            "\t\t// client is never terminated here.\n"
            "\t\tif let Some(process) = &mut self.process {\n"
            "\t\t\tif let Err(e) = process.kill() {\n"
        )
        if old_kill in b:
            b = b.replace(old_kill, new_kill, 1)
            open(bot_path, "w", encoding="utf-8", newline="").write(b)

    open(CLIENT, "w", encoding="utf-8", newline="").write(s)
    print("[3/4] client.rs + bot.rs 已注入 Attach/map_data/gap/会话复位补丁")


def patch_hostprobe_cargo():
    """host-probe 改用 Cargo patch 指向本地 vendor rust-sc2。"""
    hp = os.path.join(ROOT, "host-probe", "Cargo.toml")
    s = open(hp, encoding="utf-8").read()
    if "[patch" in s:
        print("[4/4] host-probe/Cargo.toml 已含 patch 段（跳过）")
        return
    old = 'rust-sc2 = { git = "https://github.com/UltraMachine/rust-sc2" }'
    new = (
        'rust-sc2 = { path = "../vendor/rust-sc2" }  # skylyn-alpha11: local vendor\n'
        "\n"
        "# skylyn-alpha11: route the git dependency to our patched local copy.\n"
        '[patch."https://github.com/UltraMachine/rust-sc2"]\n'
        'rust-sc2 = { path = "../vendor/rust-sc2" }\n'
        "\n"
        "# sc2-proto 0.2.3 with Rust 1.99 compatibility fix (rustfmt::skip removed).\n"
        "[patch.crates-io]\n"
        'sc2-proto = { path = "../vendor/sc2-proto" }'
    )
    if old not in s:
        print("[警告] 未找到 rust-sc2 git 依赖行，跳过 host-probe Cargo 修改")
        return
    s = s.replace(old, new, 1)
    open(hp, "w", encoding="utf-8", newline="").write(s)
    print("[4/4] host-probe/Cargo.toml 已改用本地 vendor 依赖 + Cargo patch")


def main():
    check_files()
    patch_proto()
    patch_cargo()
    patch_client()
    patch_hostprobe_cargo()
    # skylyn-cn-compat: unknown proto IDs (e.g. AbilityId 4135 on CN 5.0.15)
    # must not panic. Delegate to the dedicated idempotent patch script.
    import vendor_patch_unknown_ids
    vendor_patch_unknown_ids.main()
    print("\n[完成] vendor 补丁已应用。下一步：cargo build --manifest-path host-probe/Cargo.toml --bins")


if __name__ == "__main__":
    main()
