#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
sc2_matrix.py -- 第二阶段控制变量实验

用标准 1v1 天梯图（AutomatonLE），测试：
    地图加载方式: rel_path / abs_path / map_data / path_and_data
    等待时间:     0 / 1 / 3 / 6 秒（CreateGame -> JoinGame 之间）
共 4x4 = 16 组合。每组前先 LeaveGame 复位客户端，确保干净状态。

保留全部原始协议证据到 probe_out/matrix_<时间戳>/。
不杀进程、不改游戏文件、不绕过授权。

用法：C:\\Python314\\python.exe tools/sc2_matrix.py --port 5000
"""
import argparse
import base64
import datetime
import json
import os
import time

import websocket
from google.protobuf import text_format
from s2clientprotocol import common_pb2
from s2clientprotocol import sc2api_pb2 as sc

HOST, PATH = "127.0.0.1", "/sc2api"
STATUS = {v.number: v.name for v in sc.Status.DESCRIPTOR.values}
CE = {v.number: v.name for v in sc.ResponseCreateGame.DESCRIPTOR.fields_by_name["error"].enum_type.values}
JE = {v.number: v.name for v in sc.ResponseJoinGame.DESCRIPTOR.fields_by_name["error"].enum_type.values}
MAP_REL = r"LadderTest\AutomatonLE.SC2Map"
MAP_ABS = r"D:\Battle.net\StarCraft II\Maps\LadderTest\AutomatonLE.SC2Map"
MAP_DATA_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "maps", "AutomatonLE.SC2Map")


def send(ws, builder, rid):
    r = sc.Request(); r.id = rid; builder(r)
    rb = r.SerializeToString()
    ws.send_binary(rb)
    raw = ws.recv()
    if isinstance(raw, str):
        raw = raw.encode("utf-8", "ignore")
    res = sc.Response(); res.ParseFromString(raw)
    return r, rb, res, raw


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=5000)
    ap.add_argument("--settle", type=int, default=5)
    args = ap.parse_args()

    with open(MAP_DATA_PATH, "rb") as f:
        map_data = f.read()
    print("[地图] %d 字节 | rel=%s | abs=%s" % (len(map_data), MAP_REL, MAP_ABS))

    out_root = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "probe_out")
    out_dir = os.path.join(out_root, "matrix_" + datetime.datetime.now().strftime("%Y%m%d_%H%M%S"))
    os.makedirs(out_dir, exist_ok=True)

    ws = websocket.create_connection("ws://%s:%d%s" % (HOST, args.port, PATH),
                                     timeout=30, suppress_origin=True)
    time.sleep(args.settle)

    modes = ["rel_path", "abs_path", "map_data", "path_and_data"]
    gaps = [0, 1, 3, 6]
    results = []

    def build_cg(mode):
        def b(r):
            cg = r.create_game
            if mode in ("rel_path", "path_and_data"):
                cg.local_map.map_path = MAP_REL
            if mode in ("abs_path",):
                cg.local_map.map_path = MAP_ABS
            if mode in ("map_data", "path_and_data"):
                cg.local_map.map_data = map_data
            cg.realtime = False
            p1 = cg.player_setup.add(); p1.type = sc.PlayerType.Value("Participant"); p1.race = common_pb2.Race.Value("Protoss")
            p2 = cg.player_setup.add(); p2.type = sc.PlayerType.Value("Computer"); p2.race = common_pb2.Race.Value("Zerg"); p2.difficulty = sc.Difficulty.Value("Medium")
        return b

    try:
        for mode in modes:
            for gap in gaps:
                tag = "%s_gap%d" % (mode, gap)
                rec = {"mode": mode, "gap": gap, "time": datetime.datetime.now().isoformat(timespec="seconds")}
                d = os.path.join(out_dir, tag); os.makedirs(d, exist_ok=True)

                # 会话复位：LeaveGame + 等待
                try:
                    send(ws, lambda r: r.leave_game.SetInParent(), 1)
                    time.sleep(2)
                except Exception as e:
                    rec["leave_error"] = repr(e)

                # Ping 基线
                try:
                    _, _, rp, _ = send(ws, lambda r: r.ping.SetInParent(), 2)
                    rec["ping_status"] = rp.status
                    rec["version"] = rp.ping.game_version
                except Exception as e:
                    rec["ping_error"] = repr(e)
                    results.append(rec)
                    print("%-24s PING_FAIL %s" % (tag, e))
                    continue

                # CreateGame
                try:
                    rq, rqb, rc, rcraw = send(ws, build_cg(mode), 3)
                    rec["create_status"] = rc.status
                    rec["create_has_error"] = rc.create_game.HasField("error")
                    rec["create_error"] = rc.create_game.error
                    rec["create_error_name"] = CE.get(rc.create_game.error, "?")
                    open(os.path.join(d, "create_req.bin"), "wb").write(rqb)
                    open(os.path.join(d, "create_res.bin"), "wb").write(rcraw)
                    open(os.path.join(d, "create.txt"), "w", encoding="utf-8").write(text_format.MessageToString(rc))
                except Exception as e:
                    rec["create_error_exception"] = repr(e)
                    results.append(rec)
                    print("%-24s CREATE_FAIL %s" % (tag, e))
                    continue

                # 等待
                if gap > 0:
                    time.sleep(gap)

                # JoinGame
                try:
                    def jg(r):
                        r.join_game.race = common_pb2.Race.Value("Protoss")
                        r.join_game.options.raw = True
                        r.join_game.player_name = "matrix-probe"
                    rj, rjb, rjr, rjraw = send(ws, jg, 4)
                    rec["join_status"] = rjr.status
                    rec["join_status_name"] = STATUS.get(rjr.status, "?")
                    rec["join_has_error"] = rjr.join_game.HasField("error")
                    rec["join_error"] = rjr.join_game.error
                    rec["join_error_name"] = JE.get(rjr.join_game.error, "?")
                    rec["join_player_id"] = rjr.join_game.player_id
                    open(os.path.join(d, "join_req.bin"), "wb").write(rjb)
                    open(os.path.join(d, "join_res.bin"), "wb").write(rjraw)
                    open(os.path.join(d, "join.txt"), "w", encoding="utf-8").write(text_format.MessageToString(rjr))
                except Exception as e:
                    rec["join_error_exception"] = repr(e)
                    results.append(rec)
                    print("%-24s JOIN_FAIL %s" % (tag, e))
                    continue

                # Observation
                try:
                    ro, rob, ror, roraw = send(ws, lambda r: r.observation.SetInParent(), 5)
                    ob = ror.observation.observation
                    rec["obs_status"] = ror.status
                    rec["obs_minerals"] = ob.player_common.minerals
                    rec["obs_units"] = len(ob.raw_data.units)
                    rec["obs_game_loop"] = ob.game_loop
                    open(os.path.join(d, "obs_res.bin"), "wb").write(roraw)
                except Exception as e:
                    rec["obs_error_exception"] = repr(e)

                ok = rec.get("join_status_name") == "in_game" and rec.get("obs_units", 0) > 0
                rec["success"] = ok
                print("%-24s create_has_err=%-5s join=%-10s has_err=%-5s err=%-22s units=%-5s %s" % (
                    tag, rec.get("create_has_error"), rec.get("join_status_name"),
                    rec.get("join_has_error"), rec.get("join_error_name"),
                    rec.get("obs_units"), "OK" if ok else "--"))
                results.append(rec)

                with open(os.path.join(d, "meta.json"), "w", encoding="utf-8") as f:
                    json.dump(rec, f, ensure_ascii=False, indent=2)
    finally:
        try:
            send(ws, lambda r: r.leave_game.SetInParent(), 99)
        except Exception:
            pass
        ws.close()

    with open(os.path.join(out_dir, "summary.json"), "w", encoding="utf-8") as f:
        json.dump({"map": MAP_ABS, "map_size": len(map_data), "results": results}, f, ensure_ascii=False, indent=2)
    print("\n=== 结果矩阵 ===")
    print("%-16s %s" % ("mode", " ".join("gap=%d" % g for g in gaps)))
    for mode in modes:
        row = []
        for gap in gaps:
            r = next((x for x in results if x["mode"] == mode and x["gap"] == gap), None)
            row.append("OK" if r and r.get("success") else "XX")
        print("%-16s %s" % (mode, "  ".join("%-5s" % x for x in row)))
    print("\n证据目录: %s" % out_dir)


if __name__ == "__main__":
    main()
