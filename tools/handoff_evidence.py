#!/usr/bin/env python3
"""Schema 2 independent replay: explicit handoff, quiet window, tenure epochs.

Uses the schema 1 allocation replay for shared invariants, adding its own
transfer state machine derived from historical call/effect and candidate data.
Recorded observation assertions are not authenticated native order drainage.
"""
import argparse
import copy
import json
import struct
from pathlib import Path
from portfolio_evidence import Replay, require, uid, mapping, point, f32

PREFIX = "SKYLYN_HANDOFF "
TERMINAL = {"consumed", "expired", "cancelled", "invalidated"}
EXPECTED_EFFECT = {"move": "arrived", "attack": "target_hits_decreased", "hold": "stationary_observed"}
FIELDS = ("id", "actor", "from", "to", "expected_epoch", "expires", "issued_frame")


def leases(v):
    require(type(v) is list, "invalid lease list")
    out = {}
    for row in v:
        require(type(row) is list and len(row) == 3, "invalid lease")
        tag, task, epoch = map(uid, row)
        require(epoch in (1, 2) and tag not in out, "duplicate/invalid epoch")
        out[tag] = (task, epoch)
    return out


def dist2(a, b):
    return sum((x-y)**2 for x,y in zip(point(a), point(b)))


def home(c, task):
    d = task["operation"]["decision"]
    return c["pos"] is not None and dist2(c["pos"], d["home"]) <= f32(d["home_radius"])**2


def guard(c):
    return c is not None and c["state"] == "guard" and c["granted"] is True and c["retired"] is False and c["claim"] is None


class HandoffReplay(Replay):
    schema = 2

    def __init__(self):
        super().__init__()
        self.leases = {}
        self.records = {}
        self.commands = {}
        self.effects = {}
        self.prev_tasks = {}
        self.prev_candidates = {}
        self.ready = {}
        self.transfers = 0
        self.epoch2_returns = 0

    def owner_before(self, tag, before):
        value = self.leases.get(tag)
        return value[0] if value else None

    def source_settled(self, task, actor, tasks):
        t = tasks.get(task, {})
        op = t.get("operation", {})
        if op.get("phase") != "finished" or not op.get("finished_frame"):
            return False
        if not any(m["tag"] == actor and m["status"] == "released" for m in op["members"]):
            return False
        for key, c in self.commands.items():
            if key[:2] == (task, actor):
                ev = self.effects.get(key)
                if (not c["sdk_returned"] or ev is None or ev[0] != EXPECTED_EFFECT[c["action"]]
                        or not key[2] < ev[1] <= op["finished_frame"]):
                    return False
        return True

    def prepare_pool(self, row, tasks, candidates, pool):
        frame = row["frame"]
        require(leases(row["leases_before"]) == self.leases
                and set(self.leases) == set(self.consumed), "lease history mismatch")
        self.ready = {}
        self.initial_leases = dict(self.leases)
        actual = {}
        actor_ids = set()
        for r in row["handoffs"]:
            require(type(r) is dict and set(r) == set(FIELDS) | {"status", "ended_frame", "quiet"},
                    "invalid grant record fields")
            rid, actor, source, target, epoch, expires, issued = [uid(r[f]) for f in FIELDS]
            require(rid not in actual and actor not in actor_ids and source != target
                    and source in tasks and target in tasks and epoch == 1
                    and issued < expires <= tasks[target]["operation"]["decision"]["launch_deadline"]
                    and r["status"] in TERMINAL | {"pending"}, "invalid grant scope")
            require((r["ended_frame"] is None) == (r["status"] == "pending")
                    and (r["ended_frame"] is None or issued <= uid(r["ended_frame"]) <= frame),
                    "invalid grant end frame")
            q = r["quiet"]
            if q is not None:
                require(type(q) is dict and set(q) == {"frame","pos","count"}
                        and issued < uid(q["frame"]) <= frame
                        and type(q["count"]) is int and q["count"] in (1,2), "invalid quiet window")
                point(q["pos"])
            actor_ids.add(actor)
            actual[rid] = r
            prev = self.records.get(rid)
            if prev is None:
                require(issued == self.frame and self.leases.get(actor) == (source, 1)
                        and self.source_settled(source, actor, self.prev_tasks)
                        and self.prev_tasks[target]["operation"]["phase"] == "waiting"
                        and guard(self.prev_candidates.get(actor))
                        and actor not in self.claims, "grant issued without settled source/fresh guard")
                prev = {f: r[f] for f in FIELDS}
                prev.update(status="pending", ended_frame=None, quiet=None)
            else:
                require(all(r[f] == prev[f] for f in FIELDS), "grant fields mutated")
            expected = copy.deepcopy(prev)
            if prev["status"] in TERMINAL:
                require(r == prev, "terminal grant revived or edited")
            else:
                c = candidates.get(actor)
                if r["status"] == "cancelled" and r["ended_frame"] == self.frame:
                    expected.update(status="cancelled", ended_frame=self.frame)
                elif r["status"] == "invalidated" and r["ended_frame"] in (self.frame, frame) and (
                    c is None or c["retired"] is True or c["state"] in {"revoked", "unavailable"}):
                    # Session revocation/loss invalidates before observe().
                    expected.update(status="invalidated", ended_frame=r["ended_frame"])
                elif frame >= expires:
                    expected.update(status="expired", ended_frame=frame)
                elif (not self.source_settled(source, actor, tasks)
                      or tasks[target]["phase_before"] != "waiting"
                      or not guard(c) or self.leases.get(actor) != (source, 1)):
                    expected.update(status="invalidated", ended_frame=frame)
                else:
                    quiet = None
                    if c["idle"] is True and c["move_available"] is True and home(c, tasks[source]) and home(c, tasks[target]):
                        old = prev["quiet"]
                        count = min(2, old["count"] + 1) if old is not None and dist2(old["pos"], c["pos"]) <= 0.25**2 else 1
                        quiet = {"frame": frame, "pos": c["pos"], "count": count}
                    expected["quiet"] = quiet
                    if quiet is not None and quiet["count"] == 2:
                        self.ready[actor] = (target, rid)
                        pool.add(actor)
            self.records[rid] = expected
        require(set(self.records) == set(actual) and len(actual) <= 32, "grant record removed or limit exceeded")
        self.actual = actual
        return pool

    def eligible_for(self, tag, task):
        return tag not in self.initial_leases or self.ready.get(tag, (None, None))[0] == task

    def commit_actor(self, tag, task, consumed, claims, frame):
        require(tag not in claims, "double claim")
        if tag in self.leases:
            require(tag in consumed and self.leases[tag][1] == 1
                    and self.ready.get(tag, (None, None))[0] == task, "transfer without ready grant")
            rid = self.ready[tag][1]
            require(self.records[rid]["status"] == "pending", "transfer grant already spent")
            self.records[rid].update(status="consumed", ended_frame=frame)
            self.leases[tag] = (task, 2)
            self.transfers += 1
        else:
            require(tag not in consumed, "missing historical lease")
            consumed[tag] = task
            self.leases[tag] = (task, 1)
        claims[tag] = task

    def valid_member(self, tag, task, consumed, expected):
        # Original source roster remains historical after transfer.
        return tag in expected and tag in consumed

    def check_call_scope(self, c):
        tag, task, epoch = c["actor"], c["task"], uid(c["task_epoch"])
        require(self.leases.get(tag) == (task, epoch), "stale or wrong task epoch")
        key = (task, tag, c["frame"])
        require(key not in self.commands, "duplicate call history")
        self.commands[key] = copy.deepcopy(c)
        if epoch == 2 and c["sdk_returned"]:
            self.epoch2_returns += 1

    def finish_extension(self, row, tasks, candidates):
        require(self.records == self.actual, "handoff status/quiet/consume transition mismatch")
        require(leases(row["leases_after"]) == self.leases, "post-commit tenure mismatch")
        seen_effects=set()
        for e in row["combat_effects"]:
            key = (uid(e["task"]), uid(e["actor"]), uid(e["admitted_frame"]))
            c = self.commands.get(key)
            require(key not in seen_effects and c is not None and c["sdk_returned"] is True
                    and key[2] < row["frame"] and c["action"] == e["action"]
                    and e["attribution"] == "UNCONFIRMED"
                    and (e["effect"] == EXPECTED_EFFECT[e["action"]] or
                         e["action"] == "move" and e["effect"] == "moved_closer"),
                    "effect not attributable to earlier returned call")
            completed=tasks[key[0]]["operation"].get("finished_frame")
            require(completed is None or row["frame"] <= completed, "late effect after source finish")
            seen_effects.add(key)
            self.effects[key] = (e["effect"],row["frame"])
        for tid,t in tasks.items():
            op=t["operation"]
            if op["phase"] in {"finished","paused","cancelled"}:
                require(all(m["status"] != "active" for m in op["members"]), "active terminal member")
            if op["phase"] == "finished":
                prev=self.prev_tasks.get(tid,{}).get("operation",{})
                require(uid(op["finished_frame"]) == (prev.get("finished_frame") if prev.get("phase")=="finished" else row["frame"]),
                        "finished frame changed or missing")
        self.prev_tasks = copy.deepcopy(tasks)
        self.prev_candidates = copy.deepcopy(candidates)

    def summary(self):
        s = super().summary()
        s.update(transfers=self.transfers, epoch2_sdk_returns=self.epoch2_returns,
                 grants=len(self.records), scope="allocation and handoff evidence; not native order drainage")
        return s


def audit(lines, require_transfer=False):
    r = HandoffReplay()
    try:
        for line in lines:
            if line.startswith(PREFIX):
                r.check(json.loads(line[len(PREFIX):]))
        result = r.summary()
        if require_transfer and (not r.transfers or not r.epoch2_returns):
            result.update(status="BLOCKED", reason="no committed transfer with an epoch-2 returned call")
        return result
    except (ValueError, KeyError, TypeError, OverflowError, struct.error, AttributeError, IndexError) as exc:
        return {"status": "FAIL", "reason": str(exc), "accepted_frames": r.seq}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("log", type=Path)
    p.add_argument("--require-transfer", action="store_true")
    args = p.parse_args()
    with args.log.open(encoding="utf-8") as source:
        result = audit(source, args.require_transfer)
    print(json.dumps(result, indent=2))
    return {"PASS": 0, "FAIL": 1, "BLOCKED": 2}[result["status"]]


if __name__ == "__main__":
    raise SystemExit(main())
