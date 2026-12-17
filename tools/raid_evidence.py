"""Version 5 operation evidence replay; no causal attribution or SDK access."""
import math


def check_raid(replay, row, counts, *, require, fields, uint, array):
    frame = row["frame"]
    a = row["operation"]
    fields(a, "decision", "phase", "reason", "outcome", "launch_frame", "reached_frame",
           "contact", "returning_frame", "finished_frame", "members")
    d = a["decision"]
    fields(d, "id", "team", "fixed_base", "home", "objective", "home_radius",
           "objective_radius", "corridor", "step", "local_radius", "members",
           "launch_deadline", "raid_deadline", "return_deadline", "contact_timeout",
           "min_interval", "feedback_timeout")

    def numeric(n):
        require(type(n) in (float, int) and math.isfinite(n) and abs(n) <= 3.4028235e38,
                "invalid raid coordinate or radius")
        return n

    def point(p):
        require(type(p) is list and len(p) == 2, "invalid raid point")
        return tuple(numeric(n) for n in p)

    home, obj = point(d["home"]), point(d["objective"])
    hr, rad, corridor, stride, local = map(numeric, (d[k] for k in
        ("home_radius", "objective_radius", "corridor", "step", "local_radius")))
    task, team, _ = (uint(d[k], k, minimum=1) for k in ("id", "team", "fixed_base"))
    n = uint(d["members"], "raid members", minimum=1, maximum=8)
    ld, rd, td, ct, mi, ft = (uint(d[k], k, minimum=1) for k in
        ("launch_deadline", "raid_deadline", "return_deadline", "contact_timeout",
         "min_interval", "feedback_timeout"))
    require(task != team and 3 <= hr <= 14 and 2 <= rad <= 10
            and max(hr, rad) <= corridor <= 20 and 1 < stride <= 6
            and stride <= local <= 12 and hr+rad+2 < math.dist(home, obj) <= 160
            and ld < rd < td and mi < ft, "invalid raid decision")

    def inside(p, center, radius):
        return p is not None and math.dist(p, center) <= radius+1e-5

    def scope(p):
        dx, dy = obj[0]-home[0], obj[1]-home[1]
        t = max(0, min(1, ((p[0]-home[0])*dx+(p[1]-home[1])*dy)/(dx*dx+dy*dy)))
        return inside(p, (home[0]+dx*t, home[1]+dy*t), corridor)

    phase = a["phase"]
    old = replay.previous
    transitions = {
        "waiting": {"waiting", "advancing", "paused", "cancelled"},
        "advancing": {"advancing", "engaging", "returning", "finished", "paused", "cancelled"},
        "engaging": {"engaging", "returning", "finished", "paused", "cancelled"},
        "returning": {"returning", "finished", "paused", "cancelled"},
        "finished": {"finished"}, "paused": {"paused"}, "cancelled": {"cancelled"},
    }
    prior = old["phase"] if old else "waiting"
    require(phase in transitions[prior], "invalid raid phase transition")
    require(old is None or old["decision"] == d, "raid decision changed")
    if old is None:
        require(replay.start_frame < ld, "raid launch deadline precedes activation")
    require(a["reason"] in (None, "contact", "no_contact", "raid_deadline", "recall",
            "member_unavailable", "insufficient_members", "base_unavailable",
            "return_deadline", "cancelled"), "invalid raid reason")
    milestones = ("launch_frame", "reached_frame", "returning_frame", "finished_frame")
    for k in milestones:
        if a[k] is not None:
            uint(a[k], k)
            require(a[k] == frame if old is None or old[k] is None else a[k] == old[k],
                    "raid milestone changed or not observed in current frame")
        else:
            require(old is None or old[k] is None, "raid milestone vanished")
    launch, reached, returning, finished = (a[k] for k in milestones)
    require(launch is None or launch < ld, "late raid launch")
    require(reached is None or launch is not None and launch < reached < rd,
            "raid reached without prior advance")
    require(returning is None or launch is not None and launch < returning,
            "return precedes launch")
    require(finished is None or returning is not None and returning <= finished <= td,
            "invalid raid finish")
    require(phase not in ("advancing", "engaging", "returning", "finished") or launch is not None,
            "raid phase lacks launch")
    require(phase != "engaging" or reached is not None, "engaging without arrival")
    require(phase not in ("returning", "finished") or returning is not None, "missing return milestone")
    require((phase == "finished") == (finished is not None), "finish phase mismatch")
    require((phase == "finished" and a["outcome"] in ("completed", "returned_incomplete")) or
            (phase != "finished" and a["outcome"] is None), "invalid raid outcome")
    if old and prior in ("finished", "paused", "cancelled"):
        require(all(old[k] == a[k] for k in (*milestones, "contact", "reason", "outcome")),
                "terminal raid changed")
    if phase in ("waiting", "advancing", "engaging"):
        require(returning is None and a["reason"] is None and a["contact"] is None
                and (phase == "engaging" or reached is None), "active raid milestone/reason mismatch")
    if phase == "paused":
        require(a["reason"] in ("insufficient_members", "base_unavailable",
                "member_unavailable", "return_deadline"), "invalid pause reason")
    if phase == "cancelled":
        require(a["reason"] == "cancelled", "invalid cancellation reason")
    if prior == "returning" and phase in ("returning", "finished"):
        require(old["reason"] == a["reason"], "return reason changed")
    members = {}
    for m in array(a["members"]):
        fields(m, "tag", "status", "pos", "order")
        tag = uint(m["tag"], "raid member", minimum=1)
        require(tag not in members and m["status"] in
                ("active", "paused", "revoked", "released", "unavailable"), "invalid raid member")
        if m["pos"] is not None:
            point(m["pos"])
            require(tag in row["observed_zealots"] and m["order"] in
                    ("idle", "move", "attack", "hold", "other"), "member observation mismatch")
        else:
            require(m["order"] is None and m["status"] != "active", "missing active raid member")
        require(m["status"] != "released" or phase in ("finished", "cancelled"),
                "raid member prematurely released")
        if tag in replay.members and replay.members[tag]["status"] != "active":
            require(replay.members[tag]["status"] == m["status"], "inactive raid member revived")
        members[tag] = m
    require(len(members) == (n if launch is not None else 0), "raid fixed member count mismatch")
    if old and old["launch_frame"] is not None:
        require(members.keys() == replay.members.keys(), "raid member replacement")
    if launch == frame:
        acquired = {m["accepted"]["tag"] for m in row["military_attempts"] if m["accepted"] is not None}
        require(phase == "advancing" and set(members) <= acquired
                and all(inside(m["pos"], home, hr) and m["order"] == "idle" for m in members.values()),
                "raid launch lacks acquired idle home group")
    if reached == frame:
        require(phase == "engaging" and all(inside(m["pos"], obj, rad)
                for m in members.values()), "raid arrival lacks full objective observation")
    if phase in ("finished", "paused", "cancelled"):
        require(all(m["status"] != "active" for m in members.values()), "terminal raid retained active members")
    if phase == "returning" or (phase == "finished" and prior != "finished"):
        require(a["reason"] in ("contact", "no_contact", "raid_deadline", "recall", "member_unavailable"),
                "return missing reason")
    if phase == "waiting":
        require(launch is None and a["reason"] is None, "waiting raid already launched")

    effects = row["combat_effects"]
    for effect in effects:
        key = (effect["actor"], effect["admitted_frame"])
        require(effect["task"] == task and key in replay.calls, "raid effect lacks prior raid command")
        c = replay.calls[key]
        if effect["action"] == "move":
            m = members.get(effect["actor"], {})
            require(m.get("pos") is not None, "raid movement effect lacks position")
            distance = math.dist(point(m["pos"]), point(c["point"]))
            if effect["effect"] == "arrived":
                require(distance <= 1+1e-5, "raid arrival effect lacks endpoint observation")
            else:
                require(distance+0.25 <= replay.best_distance[key]+1e-5,
                        "raid progress effect lacks closer observation")
                replay.best_distance[key] = distance
            if c["phase"] in ("advancing", "returning"):
                replay.progress[c["phase"]].add(effect["actor"])
    c = a["contact"]
    if old and old["contact"] is not None:
        require(c == old["contact"], "raid contact changed")
    elif c is not None:
        fields(c, "actor", "target", "admitted_frame", "frame", "attribution")
        actor, target, admitted = (uint(c[k], k, minimum=1) for k in ("actor", "target", "admitted_frame"))
        prev = replay.calls.get((actor, admitted), {})
        require(c["frame"] == frame and c["attribution"] == "UNCONFIRMED"
                and reached is not None and reached <= admitted < frame and returning == frame
                and a["reason"] == "contact" and actor in members
                and inside(members[actor]["pos"], obj, rad)
                and prev.get("phase") == "engaging" and prev.get("target") == target
                and any(e["actor"] == actor and e["admitted_frame"] == admitted
                        and e["action"] == "attack" and e["effect"] == "target_hits_decreased"
                        for e in effects), "raid contact lacks matching observed attack evidence")
    require(a["reason"] != "contact" or c is not None, "contact reason lacks evidence")

    for call in row["calls"]:
        stage, p, target = (call[k] for k in ("phase", "point", "target"))
        if call["kind"] != "combat":
            require(stage is None and p is None and target is None, "noncombat call contains raid action")
            continue
        actor = call["actor"]
        require(call["task"] == task and actor in members and stage == phase
                and phase in ("advancing", "engaging", "returning")
                and (members[actor]["status"] == "active" or
                     members[actor]["status"] == "paused" and not call["sdk_returned"])
                and (actor not in replay.members or replay.members[actor]["status"] == "active")
                and frame < (td if phase == "returning" else rd),
                "raid command outside task, phase, deadline or member authority")
        src = point(members[actor]["pos"])
        require(scope(src), "raid actor outside corridor")
        action = call["action"]
        if action == "move":
            p = point(p)
            require(scope(p) and 1-1e-5 < math.dist(src, p) <= stride+1e-5,
                    "raid move outside local corridor")
            if target is None:
                goal, radius = (home, hr) if phase == "returning" else (obj, rad)
                require(not inside(src, goal, radius) and (call.get("recovery") is not None or
                        math.dist(p, goal)+0.25 <= math.dist(src, goal)+1e-5),
                        "raid move does not advance phase goal")
            else:
                uint(target, "raid move target", minimum=1)
                require(phase == "engaging" and inside(src, obj, rad) and inside(p, obj, rad),
                        "raid pursuit outside objective")
        elif action == "attack":
            uint(target, "raid attack target", minimum=1)
            require(p is None and phase != "returning" and
                    (phase != "engaging" or inside(src, obj, rad)), "raid attack outside phase")
        else:
            require(action == "hold" and p is None and target is None, "invalid raid hold")
        if call["sdk_returned"]:
            replay.calls[(actor, frame)] = call
            replay.latest[actor] = call
            if action == "move":
                replay.best_distance[(actor, frame)] = math.dist(src, p)
    if finished == frame:
        released = [m for m in members.values() if m["status"] == "released"]
        require(released and all(inside(m["pos"], home, hr) and
                (m["order"] == "idle" or m["order"] == "hold" and
                 replay.latest.get(m["tag"], {}).get("action") == "hold")
                for m in released), "raid finish lacks observed safe home return")
        complete = a["reason"] == "contact" and len(released) == n
        require((a["outcome"] == "completed") == complete, "raid completion misclassified")
        if complete:
            require(prior == "returning" and reached is not None and c is not None
                    and reached < returning < finished, "raid missing ordered mission phases")
            counts["raid_completed"] += 1
            counts["raid_full_progress"] = int(all(set(members) <= p for p in replay.progress.values()))
        else:
            counts["raid_returned_incomplete"] += 1
    counts["raid_members"] = n
    counts["raid_advance_progress_actors"] = len(replay.progress["advancing"])
    counts["raid_return_progress_actors"] = len(replay.progress["returning"])
    replay.members = members
    replay.previous = a


class RaidReplay:
    def __init__(self):
        self.start_frame = None
        self.previous = None
        self.members = {}
        self.calls = {}
        self.latest = {}
        self.best_distance = {}
        self.progress = {"advancing": set(), "returning": set()}
