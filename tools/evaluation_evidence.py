#!/usr/bin/env python3
"""Schema 7: independently replay observational policy/latency/quota metrics.

All three policies share realized observations and the actual approval history.
This is a paired diagnostic/shadow comparison, NOT three simulated matches,
causal inference, economic opportunity cost, or strategic performance proof.
"""
import argparse
import copy
import json
import struct
from pathlib import Path
from feedback_evidence import FeedbackReplay,key
from advisory_evidence import same
from portfolio_evidence import require

PREFIX="SKYLYN_EVALUATION "
MAX=(1<<64)-1
NAMES=("raw","filtered","stable")


def inc(d,name,amount=1):
    d[name]=min(MAX,d[name]+amount)


def policy():
    return dict(published_samples=0,adjacent_switches=0,adjacent_entries=0,adjacent_withdrawals=0)


def lifecycle(t,frame):
    end=t["ended_frame"]
    first=t["first_return"]
    terminal=t["first_terminal_effect"]
    stage="pending"
    delay=None
    observed=None
    age=None
    if t["status"]=="pending":
        age=frame-t["issued_frame"]
    elif t["status"]!="consumed":
        stage="grant_failed"
    elif first is None:
        stage="consumed_no_return";age=frame-end
    else:
        delay=first-end
        if terminal is None:
            stage="returned_no_terminal";age=frame-first
        else:
            stage="terminal_observed";observed=terminal["observed_frame"]-first
    return dict(grant=t["grant"],stage=stage,resolution_frames=None if end is None else end-t["issued_frame"],
                commit_to_return_frames=delay,return_to_terminal_frames=observed,open_stage_age_frames=age)


class EvaluationReplay(FeedbackReplay):
    schema=7

    def __init__(self):
        super().__init__()
        self.metrics={n:policy() for n in NAMES}
        self.metrics.update(continuous_pairs=0,gap_pairs=0,raw_filtered_differences=0,
                            filtered_stable_differences=0,transfers=0,
                            confirmation=dict(completed=0,interrupted=0,gap_censored=0,
                                total_frame_delay=0,max_frame_delay=0,pending_since=None))
        self.prior=None
        self.pending_key=None
        self.team_metrics={}
        self.latest=None

    def measure(self,row):
        f=row["feedback"];a=row["advisory"];m=self.metrics;frame=row["frame"]
        now=tuple(map(key,(a["hint"],f["preferred"],f["hint"])))
        if self.prior is not None:
            inc(m,"continuous_pairs" if f["continuous"] else "gap_pairs")
        for i,n in enumerate(NAMES):
            stats=m[n];current=now[i]
            if current is not None:
                inc(stats,"published_samples")
            if f["continuous"]:
                previous=self.prior[i]
                if previous!=current:
                    transition="adjacent_entries" if previous is None else "adjacent_withdrawals" if current is None else "adjacent_switches"
                    inc(stats,transition)
        inc(m,"raw_filtered_differences",int(now[0]!=now[1]))
        inc(m,"filtered_stable_differences",int(now[1]!=now[2]))
        c=m["confirmation"]
        if c["pending_since"] is not None:
            if not f["continuous"]:
                inc(c,"gap_censored")
            elif f["mode"] in ("confirmed","switched") and self.pending_key==now[2]:
                elapsed=frame-c["pending_since"]
                inc(c,"completed");inc(c,"total_frame_delay",elapsed)
                c["max_frame_delay"]=max(c["max_frame_delay"],elapsed)
            else:
                inc(c,"interrupted")
        self.pending_key=key(f["pending"])
        c["pending_since"]=frame if self.pending_key is not None else None
        self.prior=now
        q=dict(row["rebalance"]["quotas_after"])
        inc(m,"transfers",len(row["rebalance"]["transfers"]))
        for t in row["fleet"]["teams"]:
            tid=t["id"];initial=t["max_members"]
            b=self.team_metrics.setdefault(tid,dict(team=tid,initial_quota=initial,current_quota=initial,
                    removed_slot_samples=0,added_slot_samples=0,waiting_shortage_samples=0))
            b["current_quota"]=q[tid]
            inc(b,"removed_slot_samples",max(0,initial-q[tid]))
            inc(b,"added_slot_samples",max(0,q[tid]-initial))
            inc(b,"waiting_shortage_samples",sum(x["shortage"] for x in a["tasks"] if x["team"]==tid))
        return dict(frame=frame,samples=f["tick"],**copy.deepcopy(m),
                    teams=[copy.deepcopy(self.team_metrics[t]) for t in sorted(self.team_metrics)],
                    lifecycles=[lifecycle(t,frame) for t in f["tracked"]])

    def finish_extension(self,row,tasks,candidates):
        super().finish_extension(row,tasks,candidates)
        expected=self.measure(row)
        require(same(row["evaluation"],expected),"evaluation counters/latency/quotas mismatch")
        self.latest=expected

    def summary(self):
        r=super().summary()
        r["evaluation"]=self.latest
        r["scope"]="same realized accepted reports; descriptive shadow policy comparison and ledger measures, not causal efficacy"
        return r


def audit(lines,require_contrast=False,require_lifecycle=False):
    replay=EvaluationReplay()
    try:
        for line in lines:
            if line.startswith(PREFIX):
                replay.check(json.loads(line[len(PREFIX):]))
        r=replay.summary()
        e=replay.latest
        if require_contrast and not (e["raw_filtered_differences"] or e["filtered_stable_differences"]):
            r.update(status="BLOCKED",reason="no observed difference between diagnostic policy views")
        elif require_lifecycle and not any(x["stage"]=="terminal_observed" for x in e["lifecycles"]):
            r.update(status="BLOCKED",reason="no matched consumed/returned grant with observed terminal effect")
        return r
    except (ValueError,KeyError,TypeError,OverflowError,struct.error,AttributeError,IndexError) as exc:
        return dict(status="FAIL",reason=str(exc),accepted_frames=replay.seq)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("log",type=Path)
    p.add_argument("--require-contrast",action="store_true")
    p.add_argument("--require-lifecycle",action="store_true")
    a=p.parse_args()
    with a.log.open(encoding="utf-8") as src:
        r=audit(src,a.require_contrast,a.require_lifecycle)
    print(json.dumps(r,indent=2))
    return {"PASS":0,"FAIL":1,"BLOCKED":2}[r["status"]]


if __name__=="__main__":
    raise SystemExit(main())
