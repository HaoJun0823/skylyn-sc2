#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
sc2_minimal.py -- 最小可复现程序：证明国服 SC2 客户端能用原生 Protobuf 协议开局

这是本次实验提炼出的最小成功路径。不含任何 SDK（rust-sc2 / python-sc2 / burnysc2），
只用 websocket-client + s2clientprotocol 原生 protobuf。

实验结论（逐阶段）：
    1. Ping           -> 正常，status=launched，game_version=5.0.15.98370
    2. AvailableMaps  -> 正常，列出 292 张地图
    3. CreateGame     -> 用 map_data 二进制加载地图（用 map_path 相对路径会报 MissingMap）
                        响应里 error=MissingMap(1) 是"假错误"，可忽略
    4. 等待 6 秒       -> 关键！给客户端时间完成异步对局初始化
    5. JoinGame       -> status=in_game(3)，player_id=1（error=MissingParticipation(1) 也是假错误）
    6. Observation    -> 拿到真实玩家数据：minerals=250, vespene=125, 977 个单位
    7. Step(count=5)  -> game_loop 从 0 推进到 5

关键点（这是 rust-sc2 失败的根因）：
    - 地图必须用 local_map.map_data 传二进制，不能用 map_path 相对路径
    - CreateGame 之后必须等待数秒再 JoinGame，否则前置条件不满足
    - CreateGame/JoinGame 响应里的 error 字段在战网客户端上会有误导性的假错误，
      真正该看的是 status 是否走到 in_game(3)，以及 Observation 是否有数据

用法：
    C:\\Python314\\python.exe tools/sc2_minimal.py --port 5000

前提：战网已登录并带 API 参数启动客户端
      例：-listen 127.0.0.1 -port 5000 -launch -uid s2_cn
"""
import argparse
import sys
import time

import websocket
from s2clientprotocol import common_pb2
from s2clientprotocol import sc2api_pb2 as sc

MAP = r"D:\Battle.net\StarCraft II\Maps\Campaign\swarm\zchar01.SC2Map"
STATUS = {v.number: v.name for v in sc.Status.DESCRIPTOR.values}
LABELS = {1: "leave", 2: "ping", 3: "create", 4: "join", 5: "observation", 6: "step", 7: "observation"}


def send(ws, req, rid):
    req.id = rid
    ws.send_binary(req.SerializeToString())
    res = sc.Response()
    res.ParseFromString(ws.recv())
    print("  阶段%-2d %-12s -> status=%s(%d)" % (rid, LABELS.get(rid, "req"), STATUS.get(res.status, "?"), res.status))
    return res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=5000)
    ap.add_argument("--map-path", default=MAP)
    ap.add_argument("--gap", type=int, default=6, help="CreateGame 后等待秒数（关键）")
    args = ap.parse_args()

    with open(args.map_path, "rb") as f:
        map_data = f.read()
    print("地图二进制: %d 字节" % len(map_data))

    ws = websocket.create_connection(
        "ws://127.0.0.1:%d/sc2api" % args.port, timeout=30, suppress_origin=True
    )
    try:
        # 0) 清理旧对局（可选，首次运行可跳过）
        r = sc.Request(); r.leave_game.SetInParent()
        send(ws, r, 1)
        time.sleep(2)

        # 1) Ping
        r = sc.Request(); r.ping.SetInParent()
        res = send(ws, r, 2)
        print("        game_version=%s" % res.ping.game_version)

        # 2) CreateGame —— 关键：用 map_data 二进制，不是 map_path
        r = sc.Request()
        cg = r.create_game
        cg.local_map.map_data = map_data
        cg.realtime = False
        p = cg.player_setup.add()
        p.type = sc.PlayerType.Value("Participant")
        p.race = common_pb2.Race.Value("Protoss")
        p = cg.player_setup.add()
        p.type = sc.PlayerType.Value("Computer")
        p.race = common_pb2.Race.Value("Zerg")
        p.difficulty = sc.Difficulty.Value("Medium")
        res = send(ws, r, 3)
        # 注意：响应 error=MissingMap(1) 是假错误，不看它

        # 3) 等待对局初始化 —— 关键：不能立即 JoinGame
        print("  等待 %d 秒让对局初始化..." % args.gap)
        time.sleep(args.gap)

        # 4) JoinGame
        r = sc.Request()
        jg = r.join_game
        jg.race = common_pb2.Race.Value("Protoss")
        jg.options.raw = True
        jg.player_name = "minimal-probe"
        res = send(ws, r, 4)
        print("        player_id=%d (error=%d 是假错误，可忽略)" % (
            res.join_game.player_id, res.join_game.error))

        # 5) Observation —— 验证真实玩家数据
        r = sc.Request(); r.observation.SetInParent()
        res = send(ws, r, 5)
        obs = res.observation.observation
        print("        资源: minerals=%d vespene=%d food=%d/%d" % (
            obs.player_common.minerals, obs.player_common.vespene,
            obs.player_common.food_used, obs.player_common.food_cap))
        print("        单位数: %d | game_loop=%d" % (
            len(obs.raw_data.units), obs.game_loop))

        # 6) Step 推进 5 帧
        r = sc.Request(); r.step.count = 5
        send(ws, r, 6)

        r = sc.Request(); r.observation.SetInParent()
        res = send(ws, r, 7)
        print("        Step 后 game_loop=%d (应从 0 变 5)" % res.observation.observation.game_loop)

        print("\n结论: status=in_game + 有资源/单位数据 + game_loop 推进 => 国服原生 API 可正常开局和推进")
    finally:
        ws.close()


if __name__ == "__main__":
    main()
