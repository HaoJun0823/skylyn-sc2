#!/usr/bin/env python3
"""Schema 4: independent replay of explicit cross-Team quota+Actor transfers.

Replays recorded authority, conservative quiet samples, whole-group commit,
immutable initial grants and shared endpoints. No native drainage/acceptance,
autonomous strategic optimization, or physical collision guarantee.
"""
import argparse
import json
import struct
from pathlib import Path
from fleet_evidence import FleetReplay, team
from handoff_evidence import HandoffReplay
from portfolio_evidence import require, uid, mapping, TERMINAL

PREFIX = "SKYLYN_ADAPTIVE "


def quota_map(value):
    require(type(value) is list, "invalid quota map")
    out = {}
    for pair in value:
        require(type(pair) is list and len(pair) == 2, "invalid quota entry")
        tid, n = pair
        uid(tid)
        require(tid not in out and type(n) is int and 0 <= n <= 8, "invalid Team quota")
        out[tid] = n
    return out


def donor_terminal(tasks, donor, before=False):
    return all((t["phase_before"] if before else t["operation"]["phase"]) in TERMINAL
               for t in tasks.values() if team(t) == donor)


class AdaptiveReplay(FleetReplay):
    schema = 4

    def __init__(self):
        super().__init__()
        self.quotas = None
        self.cross_count = 0
        self.cross_epoch2_returns = 0
        self.cross_actors = {}

    def team_limits(self, row, teams, tasks):
        if self.schema == 4:
            require("advisory" not in row, "advisory trace in adaptive schema 4")
        self.rebalance = row["rebalance"]
        require(set(self.rebalance) == {"quotas_before", "quotas_after", "transfers"},
                "invalid rebalance record")
        initial = {tid:g["max_members"] for tid,g in teams.items()}
        if self.quotas is None:
            self.quotas = initial.copy()
        require(quota_map(self.rebalance["quotas_before"]) == self.quotas,
                "quota history mismatch")
        require(all(t["operation"]["decision"]["members"] <= self.quotas[team(t)]
                    for t in tasks.values() if t["phase_before"] not in TERMINAL),
                "live/waiting task exceeds current quota")
        self.total_quota = sum(initial.values())
        self.events = []
        return self.quotas

    def check_enrolled(self, row, enroll):
        require(row["fleet"]["enrollments"] == enroll, "adaptive enrollment mismatch")
        # Membership-after is compared after all allocations, never here.

    def can_transfer(self, actor, donor, receiver):
        return (donor != receiver and self.members.get(actor) == donor
                and self.quotas[donor] > 0 and self.quotas[receiver] < 8)

    def check_handoff_teams(self, row, tasks):
        new_cross = []
        old_pending = []
        for r in row["handoffs"]:
            actor, rid = uid(r["actor"]), uid(r["id"])
            donor, receiver = team(tasks[r["from"]]), team(tasks[r["to"]])
            prev = self.records.get(rid)
            if donor == receiver:
                require(self.members.get(actor) == donor, "wrong same-Team grant member")
                continue
            if prev is not None and prev["status"] == "consumed":
                require(self.members.get(actor) == receiver, "consumed cross-Team member moved again")
                continue
            if prev is not None and prev["status"] in {"expired", "cancelled", "invalidated"}:
                require(self.members.get(actor) == donor, "failed cross-Team grant moved member")
                continue
            require(self.can_transfer(actor, donor, receiver)
                    and donor_terminal(tasks, donor, before=True), "invalid cross-Team donor/quota")
            if prev is None:
                new_cross.append(rid)
                require(donor_terminal(self.prev_tasks, donor), "donor had unfinished task at grant issue")
            elif prev["status"] == "pending":
                old_pending.append(rid)
        # Only one cross-Team request can be open at the frame boundary.
        # A cancelled or invalidated request cannot be replaced until the
        # next accepted boundary after its closure.
        require(len(new_cross) + len(old_pending) <= 1, "competing cross-Team grants")
        for r in row["handoffs"]:
            if (r["id"] in new_cross and any(
                    p["status"] in {"cancelled", "invalidated"} and p["ended_frame"] == self.frame
                    and team(tasks[p["from"]]) != team(tasks[p["to"]])
                    for p in self.records.values())):
                require(False, "cross-Team issue on closed boundary")

    def eligible_for(self, tag, task):
        if not HandoffReplay.eligible_for(self, tag, task):
            return False
        receiver = team(self.tasks[task])
        donor = self.members.get(tag)
        return donor == receiver or (donor is not None and self.ready.get(tag, (None,None))[0] == task
                                     and self.can_transfer(tag, donor, receiver))

    def commit_actor(self, tag, task, consumed, claims, frame):
        donor, receiver = self.members[tag], team(self.tasks[task])
        if donor != receiver:
            require(self.can_transfer(tag, donor, receiver) and self.ready.get(tag,(None,None))[0] == task,
                    "cross-Team assignment without ready grant")
            rid = self.ready[tag][1]
            require(not self.events, "multiple cross-Team commits")
            HandoffReplay.commit_actor(self, tag, task, consumed, claims, frame)
            self.quotas[donor] -= 1
            self.quotas[receiver] += 1
            self.members[tag] = receiver
            self.events.append([tag, donor, receiver, rid])
            self.cross_actors[tag] = task
            self.cross_count += 1
        else:
            HandoffReplay.commit_actor(self, tag, task, consumed, claims, frame)

    def valid_member(self, tag, task, consumed, expected):
        if not HandoffReplay.valid_member(self, tag, task, consumed, expected):
            return False
        # The released donor roster is a historical fact, not permission.
        if self.leases[tag][0] == task:
            return self.members.get(tag) == team(self.tasks[task])
        return (consumed[tag] == task and self.leases[tag][1] == 2
                and self.tasks[task]["operation"]["phase"] == "finished"
                and tag in self.rosters.get(task,set()))

    def check_call_scope(self, c):
        super().check_call_scope(c)
        if c["sdk_returned"] and c["task_epoch"] == 2 and self.cross_actors.get(c["actor"]) == c["task"]:
            self.cross_epoch2_returns += 1

    def finish_extension(self, row, tasks, candidates):
        super().finish_extension(row,tasks,candidates)
        require(mapping(row["fleet"]["members_after"]) == self.members, "post-commit Team membership mismatch")
        require(quota_map(self.rebalance["quotas_after"]) == self.quotas and
                sum(self.quotas.values()) == self.total_quota and
                all(sum(v==tid for v in self.members.values()) <= n for tid,n in self.quotas.items()),
                "post-commit quota conservation mismatch")
        actual = self.rebalance["transfers"]
        require(type(actual) is list and all(type(e) is list and len(e)==4 and
                all(type(v) is int and v>0 for v in e) for e in actual)
                and actual == self.events, "cross-Team commit witness mismatch")

    def summary(self):
        s = super().summary()
        s.update(cross_team_transfers=self.cross_count,
                 cross_team_epoch2_sdk_returns=self.cross_epoch2_returns,
                 final_quotas=self.quotas,
                 scope="explicit cross-Team quota/tenure and endpoint evidence; not native acceptance")
        return s


def audit(lines, require_rebalance=False):
    r=AdaptiveReplay()
    try:
        for line in lines:
            if line.startswith(PREFIX):
                r.check(json.loads(line[len(PREFIX):]))
        result=r.summary()
        if require_rebalance and (not r.cross_count or not r.cross_epoch2_returns):
            result.update(status="BLOCKED",reason="no cross-Team quota transfer with epoch-2 returned call")
        return result
    except (ValueError,KeyError,TypeError,OverflowError,struct.error,AttributeError,IndexError) as exc:
        return {"status":"FAIL","reason":str(exc),"accepted_frames":r.seq}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("log",type=Path)
    p.add_argument("--require-rebalance",action="store_true")
    args=p.parse_args()
    with args.log.open(encoding="utf-8") as src:
        result=audit(src,args.require_rebalance)
    print(json.dumps(result,indent=2))
    return {"PASS":0,"FAIL":1,"BLOCKED":2}[result["status"]]


if __name__=="__main__":
    raise SystemExit(main())
