
import argparse
import traceback
from pathlib import Path

import websocket
from s2clientprotocol import sc2api_pb2 as sc
from s2clientprotocol import common_pb2 as common


parser = argparse.ArgumentParser()
parser.add_argument("--port", type=int, default=5000)
parser.add_argument("--map")
parser.add_argument("--map-data")
parser.add_argument(
    "--until",
    choices=["ping", "maps", "create", "join", "step"],
    default="step",
)
parser.add_argument("--pause", action="store_true")
args = parser.parse_args()

log = Path("sc2-probe-logs")
log.mkdir(exist_ok=True)

ws = None
seq = 0


def request(name, payload=None):
    global seq
    seq += 1

    req = sc.Request(id=seq)
    field = getattr(req, name)

    if payload is None:
        field.SetInParent()
    else:
        field.CopyFrom(payload)

    prefix = log / f"{seq:02d}-{name}"

    prefix.with_suffix(".request.pb").write_bytes(
        req.SerializeToString()
    )

    print(f"\n>>> SEND: {name}", flush=True)

    if args.pause:
        input("Press Enter to send request...")

    ws.send_binary(req.SerializeToString())
    raw = ws.recv()

    if not isinstance(raw, bytes) or not raw:
        raise RuntimeError("No binary response")

    prefix.with_suffix(".response.pb").write_bytes(raw)

    res = sc.Response()
    res.ParseFromString(raw)

    prefix.with_suffix(".response.txt").write_text(
        str(res), encoding="utf-8"
    )

    print(f"<<< RECV: {name}", flush=True)

    if name != "observation":
        print(res)

    if res.HasField("id") and res.id != seq:
        raise RuntimeError("Response ID mismatch")

    if res.error:
        raise RuntimeError(str(list(res.error)))

    if not res.HasField(name):
        raise RuntimeError("Missing response: " + name)

    result = getattr(res, name)

    if (
        "error" in result.DESCRIPTOR.fields_by_name
        and result.HasField("error")
    ):
        enum = result.DESCRIPTOR.fields_by_name["error"].enum_type
        error = enum.values_by_number[result.error].name
        details = getattr(result, "error_details", "")
        raise RuntimeError(f"{name}: {error}: {details}")

    return result


def main():
    global ws

    url = f"ws://127.0.0.1:{args.port}/sc2api"

    print("Connecting:", url, flush=True)
    ws = websocket.create_connection(url, timeout=90)
    print("WebSocket connected", flush=True)

    # 1. Ping
    request("ping")

    if args.until == "ping":
        return

    # 2. Available maps
    request("available_maps")

    if args.until == "maps":
        return

    if not args.map:
        raise RuntimeError("--map is required")

    # 3. Create a standard local game
    create = sc.RequestCreateGame()
    create.realtime = False
    create.random_seed = 42

    create.local_map.map_path = args.map

    if args.map_data:
        create.local_map.map_data = Path(
            args.map_data
        ).read_bytes()

    create.player_setup.add(
        type=sc.Participant
    )

    create.player_setup.add(
        type=sc.Computer,
        race=common.Terran,
        difficulty=sc.VeryEasy
    )

    request("create_game", create)

    if args.until == "create":
        return

    # 4. Join as Protoss
    join = sc.RequestJoinGame()
    join.race = common.Protoss
   