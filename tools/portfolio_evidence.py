#!/usr/bin/env python3
"""Independent replay of Alpha 13.3 core allocation diagnostics.

Validates recorded L2 inputs, strict-priority allocation, immutable rosters,
no reuse, claims and call witnesses. Not v7 terrain/effect or native proof.
"""
import argparse
import json
import math
import struct
from pathlib import Path

PREFIX = "SKYLYN_PORTFOLIO "
ACTIVE = {"advancing", "engaging", "returning"}
TERMINAL = {"paused", "finished", "cancelled"}
PHASES = ACTIVE | TERMINAL | {"waiting"}
STATES = {"guard", "assigned", "unavailable", "revoked"}
MEMBERS = {"active", "paused", "unavailable", "revoked", "released"}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def positive(v):
    return type(v) is int and 0 < v <= 2**64-1


def uid(v):
    require(positive(v), "invalid positive integer identity")
    return v


def tags(v):
    require(type(v) is list and all(positive(x) for x in v)
            and len(v) == len(set(v)), "invalid/duplicate tags")
    return set(v)


def mapping(v):
    require(type(v) is list, "invalid mapping")
    result = {}
    for pair in v:
        require(type(pair) is list and len(pair) == 2, "invalid mapping pair")
        a, b = map(uid, pair)
        require(a not in result, "duplicate actor mapping")
        result[a] = b
    return result


def f32(v):
    require(type(v) in (float, int) and math.isfinite(v), "invalid position/radius")
    return struct.unpack("f", struct.pack("f", v))[0]


def point(v):
    require(type(v) is list and len(v) == 2, "invalid point")
    return tuple(map(f32, v))


class Replay:
    schema = 1

    def __init__(self):
        self.frame = None
        self.seq = 0
        self.policies = None
        self.consumed = {}
        self.claims = {}
        self.previous_phases = {}
        self.rosters = {}
        self.parallel_claim_frames = 0
        self.parallel_return_frames = 0
        self.no_calls = 0
        self.waits = 0

    def validate_team_policies(self, policies):
        require(len({(p[1]["team"], p[1]["fixed_base"]) for p in policies.values()}) == 1,
                "portfolio spans different Team/base")

    def partition(self, task, tasks):
        return 0

    def owner_before(self, tag, before):
        return before.get(tag)

    def prepare_pool(self, row, tasks, candidates, pool):
        return pool

    def eligible_for(self, tag, task):
        return True

    def commit_actor(self, tag, task, consumed, claims, frame):
        require(tag not in consumed and tag not in claims, "actor reused/double assigned")
        consumed[tag] = task
        claims[tag] = task

    def valid_member(self, tag, task, consumed, expected):
        return consumed.get(tag) == task

    def check_call_scope(self, call):
        pass

    def finish_extension(self, row, tasks, candidates):
        pass

    def check(self, row):
        frame, seq = row["frame"], row["seq"]
        require(row["schema"] == self.schema and type(row["schema"]) is int
                and uid(seq) == self.seq + 1 and uid(frame) == frame
                and (self.frame is None or frame > self.frame), "stale frame or sequence")
        if self.schema<7:
            require("evaluation" not in row, "evaluation trace in older schema")
        before = mapping(row["consumed_before"])
        require(before == self.consumed, "consumed history mismatch")
        tasks = {}
        policies = {}
        ranks = []
        for t in row["tasks"]:
            op = t["operation"]
            d = op["decision"]
            task = uid(d["id"])
            priority = t["priority"]
            require(type(priority) is int and 0 <= priority <= 65535
                    and task not in tasks, "invalid priority or duplicate task")
            require(type(d["members"]) is int and 1 <= d["members"] <= 8,
                    "invalid task size")
            uid(d["team"])
            uid(d["fixed_base"])
            require(task != d["team"], "identity collision")
            point(d["home"])
            require(3 <= f32(d["home_radius"]) <= 14, "invalid home radius")
            pre, post = t["phase_before"], op["phase"]
            require(pre in PHASES and post in PHASES, "invalid phase")
            prev = self.previous_phases.get(task, "waiting")
            require(pre == prev or prev not in TERMINAL and
                    (pre in TERMINAL or prev == "advancing" and pre in {"engaging", "returning"}
                     or prev == "engaging" and pre == "returning"), "phase regression")
            require(post == pre or pre == "waiting" and post == "advancing",
                    "unexpected allocation phase change")
            g, n = t["graph"], t["navigation"]["policy"]
            gp = g["policy"]
            require(g["frame"] == frame and g["tick"] == seq and gp["task"] == task
                    and gp["team"] == d["team"] and n["task"] == task and n["team"] == d["team"],
                    "graph/navigation scope mismatch")
            policies[task] = (priority, d, gp, n)
            tasks[task] = t
            ranks.append((priority, task))
        require(2 <= len(tasks) <= 4 and ranks == sorted(ranks), "task ordering/limit")
        self.validate_team_policies(policies)
        require(self.policies is None or self.policies == policies, "task policy changed")
        # Build pool from actual recorded L2 candidate inputs, not selected entries.
        candidates = {}
        existing = {}
        pool = set()
        for c in row["candidates"]:
            tag = uid(c["tag"])
            state = c["state"]
            require(tag not in candidates and state in STATES
                    and type(c["granted"]) is bool and type(c["retired"]) is bool
                    and type(c["idle"]) is bool
                    and (c["move_available"] is None or type(c["move_available"]) is bool),
                    "invalid candidate")
            if c["pos"] is not None:
                point(c["pos"])
            if c["claim"] is not None:
                uid(c["claim"])
            require(not (c["granted"] and c["retired"]), "retired candidate still granted")
            if state == "assigned":
                task = uid(c["assigned"])
                require(task in tasks and c["claim"] == task and c["granted"]
                        and not c["retired"] and self.owner_before(tag, before) == task
                        and self.claims.get(tag) == task and c["pos"] is not None,
                        "invalid existing claim")
                existing[tag] = task
            else:
                require(c["assigned"] is None and c["claim"] is None, "nonassigned candidate has claim")
            if state == "guard" and c["granted"] and not c["retired"] and tag not in before and c["pos"] is not None:
                pool.add(tag)
            candidates[tag] = c
        pool = self.prepare_pool(row, tasks, candidates, pool)
        require(tags(row["pool"]) == pool, "pool differs from roster/grant/consumed evidence")
        waiting = [task for _, task in ranks if tasks[task]["phase_before"] == "waiting"]
        require([a["task"] for a in row["allocations"]] == waiting, "waiting task missing/out of order")
        consumed = dict(before)
        claims = dict(existing)
        remaining = set(pool)
        blocked = set()
        new = {}
        for a in row["allocations"]:
            task = a["task"]
            t = tasks[task]
            d = t["operation"]["decision"]
            home, radius = point(d["home"]), f32(d["home_radius"])
            eligible = {tag for tag in pool if candidates[tag]["idle"] and
                        candidates[tag]["move_available"] is True and self.eligible_for(tag, task) and
                        sum((x-y)**2 for x,y in zip(point(candidates[tag]["pos"]), home)) <= radius**2}
            available = eligible & remaining
            require(a["priority"] == t["priority"] and a["count"] == d["members"]
                    and tags(a["eligible"]) == eligible and tags(a["available"]) == available,
                    "allocation eligibility/count mismatch")
            selected = set()
            partition = self.partition(task,tasks)
            if partition in blocked:
                result = "higher_priority"
            elif len(available) < d["members"]:
                result = "insufficient"
                blocked.add(partition)
            else:
                result = "assigned"
                selected = set(sorted(available)[:d["members"]])
            require(a["result"] == result and tags(a["selected"]) == selected,
                    "allocation violates strict priority/whole-group selection")
            if result != "assigned":
                self.waits += 1
                require(t["operation"]["phase"] == "waiting", "unassigned task advanced")
            else:
                require(frame < uid(d["launch_deadline"]) and t["operation"]["phase"] == "advancing"
                        and t["operation"]["launch_frame"] == frame, "invalid launch")
                for tag in selected:
                    self.commit_actor(tag, task, consumed, claims, frame)
                remaining -= selected
                new[task] = selected
        require(mapping(row["consumed_after"]) == consumed, "consumed tombstone mismatch")
        require(mapping(row["claims_before_dispatch"]) == claims, "pre-dispatch claim mismatch")
        after = {}
        for task, t in tasks.items():
            op = t["operation"]
            members = {}
            expected = self.rosters.get(task, set()) | new.get(task, set())
            for m in op["members"]:
                tag = uid(m["tag"])
                require(tag not in members and m["status"] in MEMBERS, "invalid member")
                require(self.valid_member(tag, task, consumed, expected), "member belongs to another/no allocation")
                members[tag] = m["status"]
                if m["status"] == "active" and op["phase"] in ACTIVE:
                    require(claims.get(tag) == task, "active member lacks claim")
                    after[tag] = task
            require(set(members) == expected, "frozen roster changed")
            require(not expected or len(expected) == op["decision"]["members"], "partial roster")
            require(op["phase"] != "waiting" or not expected, "waiting task has roster")
            self.rosters[task] = expected
            self.previous_phases[task] = op["phase"]
        require(mapping(row["claims_after"]) == after, "post-dispatch claim mismatch")
        seen = set()
        returned = set()
        last_rank = None
        for c in row["calls"]:
            tag, task = uid(c["actor"]), uid(c["task"])
            require(tag not in seen and c["frame"] == frame and c["kind"] == "combat"
                    and claims.get(tag) == task and c["claim"] == task
                    and c["granted"] is True and c["retired"] is False
                    and c["native_acceptance"] == "UNCONFIRMED"
                    and type(c["sdk_returned"]) is bool and c["action"] in {"move", "attack", "hold"},
                    "unauthorized, duplicate or invalid call witness")
            require(c["phase"] == tasks[task]["operation"]["phase"] and c["phase"] in ACTIVE,
                    "call phase mismatch")
            rank = (tasks[task]["priority"], task)
            require(last_rank is None or rank >= last_rank, "task dispatch priority reordered")
            last_rank = rank
            self.check_call_scope(c)
            seen.add(tag)
            if c["sdk_returned"]:
                returned.add(task)
                require(after.get(tag) == task, "returned call unexpectedly released")
            else:
                self.no_calls += 1
                require(tag not in after, "no-call failed to release claim")
        self.finish_extension(row, tasks, candidates)
        self.parallel_claim_frames += int(len(set(claims.values())) >= 2)
        self.parallel_return_frames += int(len(returned) >= 2)
        self.consumed, self.claims, self.policies = consumed, after, policies
        self.frame, self.seq = frame, seq

    def summary(self):
        require(self.seq > 0, "no portfolio records")
        return {"status": "PASS", "accepted_frames": self.seq, "unique_allocated": len(self.consumed),
                "parallel_claim_frames": self.parallel_claim_frames,
                "parallel_sdk_return_frames": self.parallel_return_frames,
                "blocked_requests": self.waits, "sdk_no_calls": self.no_calls,
                "native_acceptance": "UNCONFIRMED",
                "scope": "allocation evidence only, not complete trajectory or native validation"}


def audit(lines, require_parallel=False):
    replay = Replay()
    try:
        for line in lines:
            if line.startswith(PREFIX):
                replay.check(json.loads(line[len(PREFIX):]))
        result = replay.summary()
        if require_parallel and result["parallel_sdk_return_frames"] == 0:
            result.update(status="BLOCKED", reason="no frame with task-scoped returned calls for two tasks")
        return result
    except (ValueError, KeyError, TypeError, OverflowError, struct.error, AttributeError) as exc:
        return {"status": "FAIL", "reason": str(exc), "accepted_frames": replay.seq}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("log", type=Path)
    p.add_argument("--require-parallel", action="store_true")
    args = p.parse_args()
    with args.log.open(encoding="utf-8") as source:
        result = audit(source, args.require_parallel)
    print(json.dumps(result, indent=2))
    return {"PASS": 0, "FAIL": 1, "BLOCKED": 2}[result["status"]]


if __name__ == "__main__":
    raise SystemExit(main())
