#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
sc2_native_probe.py -- 原生 Protobuf 协议分阶段兼容性实验

目的
----
抛开 rust-sc2 / python-sc2 / burnysc2 的所有高层封装，只用：
    websocket-client + s2clientprotocol（暴雪官方 .proto 生成的原生类）
直接与国服 SC2 客户端对话，逐阶段定位兼容性问题。

约束（严格遵守）
----------------
1. 连接的是【战网已启动、带 -listen 参数】的客户端，不自己起进程。
2. 不使用任何 SDK 的对局封装，所有 Request 都是原生 protobuf 手工构造。
3. 分阶段：Ping / AvailableMaps / CreateGame / JoinGame / Observation / Step。
4. 每个阶段前后都抓客户端进程 PID + 端口快照，写入日志；
   加 --pause 可在每阶段前真正暂停（人工观察客户端窗口）。
5. CreateGame 分别测试 map_path（路径）和 map_data（二进制）两种加载方式。
6. 所有原始 Request/Response 的二进制字节、可读文本、错误详情全部落盘。
7. 只读：不杀死客户端、不修改游戏文件、不绕过产品授权。
8. 客观记录，不预设"国服不支持"的结论。

用法
----
    python sc2_native_probe.py --flow ping
    python sc2_native_probe.py --flow maps
    python sc2_native_probe.py --flow create_path
    python sc2_native_probe.py --flow create_data
    python sc2_native_probe.py --flow create_path --pause        # 每阶段前暂停
    python sc2_native_probe.py --flow create_path --settle 20    # 连上后先等20秒

输出目录
--------
    <项目根>/probe_out/<时间戳>/<flow>/
        stage_NN_<name>/request.bin  request.txt  response.bin  response.txt  meta.json
        summary.json  client_logs/...

作者备注（给 Java 背景的读者）
------------------------------
SC2 API 是一个 WebSocket 上的"请求-响应"协议：
    - 每个 Request 是一个 protobuf 消息，序列化成 bytes 发送（send_binary）。
    - 每个 Response 也是 protobuf 消息，从 bytes 反序列化（ParseFromString）。
    - Request.id 是递增序号，用于把响应和请求对上（类似 RPC 的 call id）。
    - CreateGame -> JoinGame -> Observation -> Step 是【有状态序列】：
      先创建对局，再加入对局，之后才能观察/推进。它们必须共用一条连接。
"""

import argparse
import base64
import datetime
import json
import os
import socket
import struct
import subprocess
import sys
import time

try:
    import websocket
    from google.protobuf import text_format
    from s2clientprotocol import common_pb2
    from s2clientprotocol import sc2api_pb2 as sc
except ImportError as exc:
    print("[依赖缺失] %s" % exc)
    print("请用带依赖的解释器运行，例如：C:\\Python314\\python.exe")
    sys.exit(2)


# ---------------------------------------------------------------------------
# 常量：从 proto 描述符动态生成枚举名映射，避免硬编码漂移
# ---------------------------------------------------------------------------
HOST = "127.0.0.1"
WS_PATH = "/sc2api"
SC2_PROC = "SC2_x64.exe"

STATUS_NAMES = {v.number: v.name for v in sc.Status.DESCRIPTOR.values}

CREATE_ERR_NAMES = {
    v.number: v.name
    for v in sc.ResponseCreateGame.DESCRIPTOR.fields_by_name["error"].enum_type.values
}
JOIN_ERR_NAMES = {
    v.number: v.name
    for v in sc.ResponseJoinGame.DESCRIPTOR.fields_by_name["error"].enum_type.values
}

DEFAULT_MAP = r"D:\Battle.net\StarCraft II\Maps\Campaign\swarm\zchar01.SC2Map"


# ---------------------------------------------------------------------------
# 客户端进程快照：只读地抓 PID 和端口，绝不 terminate/kill
# ---------------------------------------------------------------------------
def snapshot(port):
    """返回客户端当前状态字典：SC2 进程 PID 列表、目标端口是否 LISTENING。"""
    result = {
        "time": datetime.datetime.now().isoformat(timespec="seconds"),
        "sc2_pids": [],
        "port_listening": False,
        "port_pids": [],
    }
    # 1) SC2 进程 PID（tasklist 只读）
    try:
        out = subprocess.run(
            ["tasklist", "/FI", "IMAGENAME eq %s" % SC2_PROC, "/FO", "CSV", "/NH"],
            capture_output=True, text=True, encoding="utf-8", errors="ignore", timeout=8,
        ).stdout
        for line in out.splitlines():
            parts = [p.strip('"') for p in line.split('","')]
            if len(parts) >= 2 and parts[0] == SC2_PROC:
                result["sc2_pids"].append(int(parts[1]))
    except Exception as exc:
        result["sc2_pid_error"] = repr(exc)

    # 2) 目标端口 LISTENING 与归属 PID（netstat 只读）
    try:
        out = subprocess.run(
            ["netstat", "-ano"],
            capture_output=True, text=True, encoding="utf-8", errors="ignore", timeout=8,
        ).stdout
        token = ":%d " % port
        for line in out.splitlines():
            up = line.upper()
            if token in line and "LISTENING" in up:
                result["port_listening"] = True
                pid = line.split()[-1]
                if pid.isdigit():
                    result["port_pids"].append(int(pid))
    except Exception as exc:
        result["port_error"] = repr(exc)
    return result


def snapshot_line(snap):
    pids = snap.get("sc2_pids", [])
    return "SC2进程PID=%s  端口LISTENING=%s  端口PID=%s" % (
        pids or "无",
        snap.get("port_listening"),
        snap.get("port_pids", []),
    )


def pids_changed(before, after):
    """判断客户端是否在阶段中退出/重启。"""
    b = set(before.get("sc2_pids", []))
    a = set(after.get("sc2_pids", []))
    if not b and a:
        return "进程从无到有（新启动）"
    if b and not a:
        return "进程消失（已退出）"
    if b and a and b != a:
        return "PID变化（重启）：%s -> %s" % (sorted(b), sorted(a))
    if before.get("port_listening") and not after.get("port_listening"):
        return "监听端口关闭"
    return None


# ---------------------------------------------------------------------------
# 请求构造器：全部是原生 protobuf，不含任何 SDK 逻辑
# ---------------------------------------------------------------------------
def req_ping(req):
    req.ping.SetInParent()


def req_maps(req):
    req.available_maps.SetInParent()


def req_create(req, mode, map_path, map_bytes):
    cg = req.create_game
    lm = cg.local_map
    if mode == "path":
        lm.map_path = map_path
    else:
        lm.map_data = map_bytes
    cg.realtime = False  # 关闭实时，便于 Step 阶段手动推进一帧
    # 玩家1 = 人类参与者（bot 占位），玩家2 = 电脑对手
    p1 = cg.player_setup.add()
    p1.type = sc.PlayerType.Value("Participant")
    p1.race = common_pb2.Race.Value("Protoss")
    p2 = cg.player_setup.add()
    p2.type = sc.PlayerType.Value("Computer")
    p2.race = common_pb2.Race.Value("Zerg")
    p2.difficulty = sc.Difficulty.Value("Medium")


def req_join(req):
    jg = req.join_game
    jg.race = common_pb2.Race.Value("Protoss")
    jg.options.raw = True          # 用原始 API，不请求 feature layer 图像
    jg.player_name = "native-probe"


def req_observation(req):
    req.observation.SetInParent()


def req_step(req):
    req.step.count = 1


# ---------------------------------------------------------------------------
# 单阶段执行：保存原始字节 + 可读文本 + 错误详情 + 前后进程快照
# ---------------------------------------------------------------------------
class Session:
    def __init__(self, out_dir, port, ws):
        self.out_dir = out_dir
        self.port = port
        self.ws = ws
        self.req_id = 0
        self.stages = []

    def call(self, name, builder):
        rec = {
            "stage": name,
            "seq": self.req_id,
            "time": datetime.datetime.now().isoformat(timespec="seconds"),
        }
        stage_dir = os.path.join(self.out_dir, "%02d_%s" % (self.req_id, name))
        os.makedirs(stage_dir, exist_ok=True)
        rec["dir"] = stage_dir

        before = snapshot(self.port)
        rec["client_before"] = before
        print("\n=== 阶段 %d: %s ===" % (self.req_id, name))
        print("  [请求前] " + snapshot_line(before))
        if before.get("port_listening") is False:
            print("  [警告] 目标端口未监听，客户端可能已退出或未就绪")

        self.req_id += 1
        req = sc.Request()
        req.id = self.req_id
        builder(req)
        req_bytes = req.SerializeToString()
        with open(os.path.join(stage_dir, "request.bin"), "wb") as f:
            f.write(req_bytes)
        with open(os.path.join(stage_dir, "request.txt"), "w", encoding="utf-8") as f:
            f.write("# Request.id=%d\n" % req.id)
            f.write(text_format.MessageToString(req))
        rec["request_hex"] = base64.b16encode(req_bytes).decode("ascii")
        rec["request_size"] = len(req_bytes)

        try:
            self.ws.send_binary(req_bytes)
            rec["sent"] = True
            raw = self.ws.recv()
            if isinstance(raw, str):
                raw = raw.encode("utf-8", "ignore")
            with open(os.path.join(stage_dir, "response.bin"), "wb") as f:
                f.write(raw)
            res = sc.Response()
            res.ParseFromString(raw)
            with open(os.path.join(stage_dir, "response.txt"), "w", encoding="utf-8") as f:
                f.write(text_format.MessageToString(res))
            rec["response_hex"] = base64.b16encode(raw).decode("ascii")
            rec["response_size"] = len(raw)
            rec["status"] = res.status
            rec["status_name"] = STATUS_NAMES.get(res.status, "?")
            # 逐字段提取错误详情
            if res.HasField("ping"):
                rec["ping"] = {
                    "game_version": res.ping.game_version,
                    "data_version": res.ping.data_version,
                    "base_build": res.ping.base_build,
                }
            if res.HasField("create_game"):
                cg = res.create_game
                rec["create_game"] = {
                    "error": cg.error,
                    "error_name": CREATE_ERR_NAMES.get(cg.error, "?"),
                    "error_details": cg.error_details,
                }
            if res.HasField("join_game"):
                jg = res.join_game
                rec["join_game"] = {
                    "player_id": jg.player_id,
                    "error": jg.error,
                    "error_name": JOIN_ERR_NAMES.get(jg.error, "?"),
                    "error_details": jg.error_details,
                }
            if res.HasField("available_maps"):
                am = res.available_maps
                rec["available_maps"] = {
                    "local_map_paths": list(am.local_map_paths),
                    "battlenet_map_names": list(am.battlenet_map_names),
                }
            if res.HasField("observation"):
                ob = res.observation
                obs = ob.observation
                rec["observation"] = {
                    "has_observation": ob.HasField("observation"),
                    "game_loop": getattr(obs, "game_loop", None),
                    "player_id": obs.player_common.player_id if obs.HasField("player_common") else None,
                    "minerals": obs.player_common.minerals if obs.HasField("player_common") else None,
                    "vespene": obs.player_common.vespene if obs.HasField("player_common") else None,
                    "unit_count": len(obs.raw_data.units) if obs.HasField("raw_data") else 0,
                    "has_player_result": len(ob.player_result) > 0,
                }
            if res.HasField("step"):
                rec["step"] = {"ok": True}
            print("  [响应] status=%s(%d)" % (rec["status_name"], rec["status"]))
            for key in ("ping", "create_game", "join_game", "available_maps", "observation"):
                if key in rec:
                    print("  [%s] %s" % (key, json.dumps(rec[key], ensure_ascii=False)[:300]))
        except Exception as exc:
            rec["error"] = repr(exc)
            print("  [异常] %s" % exc)

        after = snapshot(self.port)
        rec["client_after"] = after
        change = pids_changed(before, after)
        rec["client_change"] = change
        print("  [请求后] " + snapshot_line(after))
        if change:
            print("  [!!] 客户端状态变化: %s" % change)

        with open(os.path.join(stage_dir, "meta.json"), "w", encoding="utf-8") as f:
            json.dump(rec, f, ensure_ascii=False, indent=2)
        self.stages.append(rec)
        return rec


# ---------------------------------------------------------------------------
# 客户端日志搜索：只读地查找近期日志文件并复制（找不到则如实记录）
# ---------------------------------------------------------------------------
def collect_client_logs(out_dir):
    report = {"found": [], "searched": []}
    candidates = [
        os.path.expandvars(r"%USERPROFILE%\Documents\StarCraft II\Logs"),
        os.path.expandvars(r"%LOCALAPPDATA%\Blizzard Entertainment\StarCraft II\Logs"),
        r"D:\Battle.net\StarCraft II\Logs",
        os.path.expandvars(r"%USERPROFILE%\Documents\StarCraft II"),
        os.path.expandvars(r"%LOCALAPPDATA%\Blizzard Entertainment\StarCraft II"),
    ]
    for root in candidates:
        report["searched"].append(root)
        if not os.path.isdir(root):
            continue
        try:
            for dirpath, _, files in os.walk(root):
                for name in files:
                    if not name.lower().endswith((".log", ".txt")):
                        continue
                    full = os.path.join(dirpath, name)
                    try:
                        age = time.time() - os.path.getmtime(full)
                        if age > 3 * 86400:  # 只要近3天的
                            continue
                    except OSError:
                        continue
                    report["found"].append(full)
        except OSError:
            pass
    log_dir = os.path.join(out_dir, "client_logs")
    os.makedirs(log_dir, exist_ok=True)
    copied = []
    for full in report["found"][:20]:
        try:
            dst = os.path.join(log_dir, os.path.basename(full))
            with open(full, "rb") as src, open(dst, "wb") as out:
                out.write(src.read())
            copied.append(dst)
        except OSError:
            pass
    report["copied"] = copied
    if not copied:
        report["note"] = "未在候选路径找到近期客户端日志文件（国服客户端可能不写标准日志）"
    with open(os.path.join(out_dir, "client_logs_report.json"), "w", encoding="utf-8") as f:
        json.dump(report, f, ensure_ascii=False, indent=2)
    return report


# ---------------------------------------------------------------------------
# 主流程
# ---------------------------------------------------------------------------
def connect(port, timeout):
    url = "ws://%s:%d%s" % (HOST, port, WS_PATH)
    print("[连接] %s" % url)
    ws = websocket.create_connection(url, timeout=timeout, suppress_origin=True)
    return ws


def main():
    ap = argparse.ArgumentParser(description="原生 Protobuf 国服 SC2 分阶段诊断")
    ap.add_argument("--flow", required=True,
                    choices=["ping", "maps", "create_path", "create_data", "all"],
                    help="要执行的流程；create_path/create_data 会跑完整对局序列")
    ap.add_argument("--port", type=int, default=5000, help="SC2 API 监听端口（默认5000）")
    ap.add_argument("--pause", action="store_true", help="每阶段发送前暂停，等待回车（人工观察窗口）")
    ap.add_argument("--settle", type=int, default=0, help="连接后先等待N秒再发请求（让实例就绪）")
    ap.add_argument("--timeout", type=int, default=15, help="单次请求超时秒数")
    ap.add_argument("--map-path", default=DEFAULT_MAP, help="map_path 模式使用的地图路径")
    ap.add_argument("--out-root", default=None, help="输出根目录（默认 <脚本上级>/probe_out）")
    args = ap.parse_args()

    script_dir = os.path.dirname(os.path.abspath(__file__))
    project_dir = os.path.dirname(script_dir)
    out_root = args.out_root or os.path.join(project_dir, "probe_out")
    ts = datetime.datetime.now().strftime("%Y%m%d_%H%M%S")
    out_dir = os.path.join(out_root, ts, args.flow)
    os.makedirs(out_dir, exist_ok=True)

    meta = {
        "flow": args.flow,
        "port": args.port,
        "start_time": datetime.datetime.now().isoformat(timespec="seconds"),
        "python": sys.version,
        "map_path": args.map_path,
        "settle": args.settle,
        "constraints": {
            "no_sdk": True,
            "no_kill_client": True,
            "no_game_file_modification": True,
            "no_auth_bypass": True,
            "read_only_snapshot": True,
        },
    }
    print("输出目录: %s" % out_dir)
    print("初始客户端状态: %s" % snapshot_line(snapshot(args.port)))

    if args.pause:
        input("[暂停] 确认客户端窗口状态后按回车开始...")

    map_bytes = b""
    if args.flow in ("create_data", "all"):
        try:
            with open(args.map_path, "rb") as f:
                map_bytes = f.read()
            print("[地图] 已读取 map_data: %d 字节" % len(map_bytes))
        except OSError as exc:
            print("[地图] 读取失败: %s" % exc)

    try:
        ws = connect(args.port, args.timeout)
    except Exception as exc:
        meta["fatal"] = "连接失败: %r" % exc
        print("[致命] 连接失败: %s" % exc)
        with open(os.path.join(out_dir, "summary.json"), "w", encoding="utf-8") as f:
            json.dump(meta, f, ensure_ascii=False, indent=2)
        sys.exit(1)

    sess = Session(out_dir, args.port, ws)

    def maybe_pause():
        if args.pause:
            input("  [暂停] 检查客户端窗口后按回车发送下一请求...")

    try:
        if args.settle:
            print("[等待] 连接后等待 %d 秒让实例就绪..." % args.settle)
            time.sleep(args.settle)

        flows = {
            "ping": [("ping", req_ping)],
            "maps": [("available_maps", req_maps)],
            "create_path": [
                ("ping", req_ping),
                ("create_game_path", lambda r: req_create(r, "path", args.map_path, b"")),
                ("join_game", req_join),
                ("observation", req_observation),
                ("step", req_step),
            ],
            "create_data": [
                ("ping", req_ping),
                ("create_game_data", lambda r: req_create(r, "data", "", map_bytes)),
                ("join_game", req_join),
                ("observation", req_observation),
                ("step", req_step),
            ],
            "all": [
                ("ping", req_ping),
                ("available_maps", req_maps),
                ("create_game_path", lambda r: req_create(r, "path", args.map_path, b"")),
                ("join_game", req_join),
                ("observation", req_observation),
                ("step", req_step),
            ],
        }[args.flow]

        for name, builder in flows:
            maybe_pause()
            rec = sess.call(name, builder)
            # 若客户端 PID 变化或端口关闭，标记并停止后续阶段（避免锤已崩溃实例）
            if rec.get("client_change") and ("退出" in rec["client_change"] or "重启" in rec["client_change"]):
                print("[停止] 客户端状态变化，停止后续阶段: %s" % rec["client_change"])
                meta["stopped_reason"] = rec["client_change"]
                break
            if "error" in rec and "WebSocket" in rec["error"]:
                print("[停止] WebSocket 断开，停止后续阶段")
                meta["stopped_reason"] = rec["error"]
                break
    finally:
        try:
            ws.close()
        except Exception:
            pass

    meta["end_time"] = datetime.datetime.now().isoformat(timespec="seconds")
    meta["stages"] = sess.stages
    meta["client_logs"] = collect_client_logs(out_dir)
    with open(os.path.join(out_dir, "summary.json"), "w", encoding="utf-8") as f:
        json.dump(meta, f, ensure_ascii=False, indent=2)

    print("\n=== 流程结束: %s ===" % args.flow)
    print("结果已保存: %s" % os.path.join(out_dir, "summary.json"))


if __name__ == "__main__":
    main()
