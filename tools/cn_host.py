"""Attach-only standard SC2 benchmark probe. Never owns the game process."""
import argparse
import hashlib
import json
import time
from pathlib import Path
from datetime import datetime, timezone

def main():
    import websocket
    from s2clientprotocol import sc2api_pb2 as sc
    from s2clientprotocol import common_pb2 as common
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--map", type=Path, required=True)
    p.add_argument("--gap", type=float, default=6)
    p.add_argument("--loops", type=int, default=1000)
    p.add_argument("--out", type=Path, default=Path("runs") / datetime.now(timezone.utc).strftime("cn-%Y%m%dT%H%M%S%fZ"))
    a = p.parse_args()
    if a.gap < 0 or a.loops < 1:
        p.error("invalid gap or loops")
    if a.map.suffix.lower() != ".sc2map" or not a.map.is_file():
        p.error("provide an existing standard melee SC2Map file")
    data = a.map.read_bytes()
    if not data:
        p.error("empty map")
    a.out.mkdir(parents=True, exist_ok=False)
    report = dict(map=str(a.map), map_sha256=hashlib.sha256(data).hexdigest(),
                  port=5000, seed=42, gap=a.gap, requested_loops=a.loops,
                  controller="none", skylyn_tested=False, status="FAIL")
    ws = None
    seq = 0
    def call(name, payload=None):
        nonlocal seq
        seq += 1
        req = sc.Request(id=seq)
        f = getattr(req, name)
        if payload is None:
            f.SetInParent()
        else:
            f.CopyFrom(payload)
        prefix = a.out / f"{seq:05d}-{name}"
        raw = req.SerializeToString()
        prefix.with_suffix(".req.pb").write_bytes(raw)
        ws.send_binary(raw)
        raw = ws.recv()
        if not isinstance(raw, bytes) or not raw:
            raise RuntimeError("missing binary response")
        prefix.with_suffix(".res.pb").write_bytes(raw)
        res = sc.Response.FromString(raw)
        prefix.with_suffix(".res.txt").write_text(str(res), encoding="utf-8")
        if res.HasField("id") and res.id != seq:
            raise RuntimeError("response ID mismatch")
        if res.error or not res.HasField(name):
            raise RuntimeError(str(res))
        f = getattr(res, name)
        if "error" in f.DESCRIPTOR.fields_by_name and f.HasField("error"):
            raise RuntimeError(str(f))
        return res, f
    try:
        ws = websocket.create_connection("ws://127.0.0.1:5000/sc2api", timeout=90)
        res, ping = call("ping")
        report["version"] = ping.game_version
        if res.status != sc.launched:
            raise RuntimeError("fresh launched client required; no automatic reset")
        create = sc.RequestCreateGame(realtime=False, random_seed=42)
        create.local_map.map_data = data
        create.player_setup.add(type=sc.Participant)
        create.player_setup.add(type=sc.Computer, race=common.Terran, difficulty=sc.VeryEasy)
        call("create_game", create)
        time.sleep(a.gap)
        join = sc.RequestJoinGame(race=common.Protoss)
        join.options.raw = True
        join.options.score = True
        res, joined = call("join_game", join)
        if res.status != sc.in_game or not joined.player_id:
            raise RuntimeError("join not confirmed")
        report["player_id"] = joined.player_id
        call("game_info")
        _, obs = call("observation")
        start = obs.observation.game_loop
        last = start
        while last - start < a.loops and not obs.player_result:
            call("step", sc.RequestStep(count=min(8, a.loops-(last-start))))
            _, obs = call("observation")
            now = obs.observation.game_loop
            if now <= last and not obs.player_result:
                raise RuntimeError("simulation stalled")
            last = now
        report.update(start_loop=start, end_loop=last,
                      results=[str(x) for x in obs.player_result],
                      status="PASS" if last-start >= a.loops else "INCOMPLETE")
    except Exception as exc:
        report["error"] = repr(exc)
    finally:
        if ws is not None:
            ws.close()
        (a.out / "summary.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
        print(json.dumps(report, indent=2))
    return 0 if report["status"] == "PASS" else 1

if __name__ == "__main__":
    raise SystemExit(main())
