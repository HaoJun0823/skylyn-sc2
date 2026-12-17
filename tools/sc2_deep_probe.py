#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
sc2_deep_probe.py -- 单连接深度验证：LeaveGame -> CreateGame(data) -> JoinGame -> Observation -> Step

背景：sc2_native_probe.py 的分阶段实验发现 create_data 模式下
    CreateGame 报 MissingMap(1)，但随后 JoinGame 返回 status=in_game(3) 且 player_id=1。
本脚本在一条连接内、加大阶段间隔，验证对局是否真正建立、能否拿到玩家视角数据。

严格遵守：不杀进程、不改游戏文件、不绕过授权、原生 protobuf。
"""
import argparse
import base64
import datetime
import json
import os
import sys
import time

import websocket
from google.protobuf import text_format
from s2clientprotocol import common_pb2
from s2clientprotocol import sc2api_pb2 as sc

HOST, WS_PATH = "127.0.0.1", "/sc2api"
STATUS = {v.number: v.name for v in sc.Status.DESCRIPTOR.values}
JOIN_ERR = {v.number: v.name for v in sc.ResponseJoinGame.DESCRIPTOR.fields_by_name["error"].enum_type.values}
CREATE_ERR = {v.number: v.name for v in sc.ResponseCreateGame.DESCRIPTOR.fields_by_name["error"].enum_type.values}
DEFAULT_MAP = r"D:\Battle.net\StarCraft II\Maps\Campaign\swarm\zchar01.SC2Map"


def call(ws, builder, rid, out_dir, tag, state):
    """发一个原生 Request，保存原始字节，返回解析后的 Response。"""
    req = sc.Request()
    req.id = rid
    builder(req)
    rb = req.SerializeToString()
    with open(os.path.join(out_dir, "%02d_%s_req.bin" % (rid, tag)), "wb") as f:
        f.write(rb)
    with open(os.path.join(out_dir, "%02d_%s_req.txt" % (rid, tag)), "w", encoding="utf-8") as f:
        f.write("# Request.id=%d\n" % rid + text_format.MessageToString(req))

    ws.send_binary(rb)
    raw = ws.recv()
    if isinstance(raw, str):
        raw = raw.encode("utf-8", "ignore")
    with open(os.path.join(out_dir, "%02d_%s_res.bin" % (rid, tag)), "wb") as f:
        f.write(raw)
    res = sc.Response()
    res.ParseFromString(raw)
    with open(os.path.join(out_dir, "%02d_%s_res.txt" % (rid, tag)), "w", encoding="utf-8") as f:
        f.write(text_format.MessageToString(res))

    rec = {
        "id": rid, "tag": tag, "status": res.status,
        "status_name": STATUS.get(res.status, "?"),
        "req_size": len(rb), "res_size": len(raw),
        "req_hex": base64.b16encode(rb).decode(),
        "res_hex": base64.b16encode(raw).decode(),
    }
    if res.HasField("ping"):
        rec["ping"] = {"game_version": res.ping.game_version, "base_build": res.ping.base_build}
    if res.HasField("create_game"):
        rec["create_game"] = {"error": res.create_game.error,
                              "error_name": CREATE_ERR.get(res.create_game.error, "?"),
                              "error_details": res.create_game.error_details}
    if res.HasField("join_game"):
        rec["join_game"] = {"player_id": res.join_game.player_id,
                            "error": res.join_game.error,
                            "error_name": JOIN_ERR.get(res.join_game.error, "?"),
                            "error_details": res.join_game.error_details}
    if res.HasField("observation"):
        ob = res.observation
        obs = ob.observation
        rec["observation"] = {
            "has_observation": ob.HasField("observation"),
            "game_loop": getattr(obs, "game_loop", None),
            "player_id": obs.player_common.player_id,
            "minerals": obs.player_common.minerals,
            "vespene": obs.player_common.vespene,
            "food_cap": obs.player_common.food_cap,
            "food_used": obs.player_common.food_used,
            "unit_count": len(obs.raw_data.units) if obs.HasField("raw_data") else 0,
            "player_result_count": len(ob.player_result),
        }
    if res.HasField("step"):
        rec["step"] = {"ok": True}
    state.append(rec)
    print("[阶段%d %-14s] status=%s(%d)" % (rid, tag, STATUS.get(res.status, "?"), res.status))
    for key in ("ping", "create_game", "join_game", "observation"):
        if key in rec:
            print("     %s: %s" % (key, json.dumps(rec[key], ensure_ascii=False)[:400]))
    return res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=5000)
    ap.add_argument("--map-path", default=DEFAULT_MAP)
    ap.add_argument("--gap", type=int, default=8, help="CreateGame 后等待对局初始化的秒数")
    args = ap.parse_args()

    with open(args.map_path, "rb") as f:
        map_bytes = f.read()
    print("[地图] %s -> %d 字节" % (args.map_path, len(map_bytes)))

    root = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "probe_out")
    out_dir = os.path.join(root, datetime.datetime.now().strftime("%Y%m%d_%H%M%S") + "_deep")
    os.makedirs(out_dir, exist_ok=True)
    state = {"stages": [], "map_path": args.map_path, "gap": args.gap}
    stages = state["stages"]

    ws = websocket.create_connection("ws://%s:%d%s" % (HOST, args.port, WS_PATH),
                                     timeout=30, suppress_origin=True)
    try:
        # 0) 先清理可能残留的旧对局
        call(ws, lambda r: r.leave_game.SetInParent(), 1, out_dir, "leave", stages)
        time.sleep(2)

        # 1) Ping 记录就绪状态
        call(ws, lambda r: r.ping.SetInParent(), 2, out_dir, "ping", stages)

        # 2) CreateGame 用 map_data 二进制
        def cg_builder(r):
            cg = r.create_game
            cg.local_map.map_data = map_bytes
            cg.realtime = False
            p1 = cg.player_setup.add()
            p1.type = sc.PlayerType.Value("Participant")
            p1.race = common_pb2.Race.Value("Protoss")
            p2 = cg.player_setup.add()
            p2.type = sc.PlayerType.Value("Computer")
            p2.race = common_pb2.Race.Value("Zerg")
            p2.difficulty = sc.Difficulty.Value("Medium")
        call(ws, cg_builder, 3, out_dir, "create", stages)

        print("   [等待] %d 秒让对局初始化..." % args.gap)
        time.sleep(args.gap)

        # 3) JoinGame
        def jg_builder(r):
            jg = r.join_game
            jg.race = common_pb2.Race.Value("Protoss")
            jg.options.raw = True
            jg.player_name = "deep-probe"
        call(ws, jg_builder, 4, out_dir, "join", stages)

        # 4) 连续 Observation 三次，看数据是否就绪
        for i in range(3):
            call(ws, lambda r: r.observation.SetInParent(), 5 + i, out_dir, "obs%d" % i, stages)
            time.sleep(2)

        # 5) Step 推进
        def step_builder(r):
            r.step.count = 5
        call(ws, step_builder, 8, out_dir, "step", stages)
        call(ws, lambda r: r.observation.SetInParent(), 9, out_dir, "obs_after_step", stages)

    except Exception as exc:
        state["error"] = repr(exc)
        print("[异常] %s" % exc)
    finally:
        try:
            ws.close()
        except Exception:
            pass

    with open(os.path.join(out_dir, "summary.json"), "w", encoding="utf-8") as f:
        json.dump(state, f, ensure_ascii=False, indent=2)
    print("\n结果: %s" % os.path.join(out_dir, "summary.json"))


if __name__ == "__main__":
    main()
