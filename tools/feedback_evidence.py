#!/usr/bin/env python3
"""Schema 6: independent accepted-frame feedback and stability replay.

Reconstructs raw choices from schema 5, matches only the previously published
stable suggestion, derives temporal proxy deltas and bounded cooldown/hysteresis.
Recorded terminal effects are associations, not native acceptance or causal
proof; no evidence of strategic optimization/actual SC2 performance.
"""
import argparse
import copy
import json
import struct
from pathlib import Path
from advisory_evidence import AdvisoryReplay,same
from portfolio_evidence import require

PREFIX="SKYLYN_FEEDBACK "
MAX_GAP=4
CONFIRM=2
COOLDOWN=2
FAILED={"expired","cancelled","invalidated"}


def key(h):
    if h is None:return None
    return tuple(h[k] for k in ("actor","from","to","from_team","to_team","expected_epoch","min_new_samples"))


class Stabilizer:
    def __init__(self):
        self.published=None
        self.pending=None
        self.streak=0

    def select(self,continuous,options):
        if not continuous:
            self.published=self.pending=None;self.streak=0
        if not options:
            self.published=self.pending=None;self.streak=0
            return "abstain"
        best=options[0]
        retained=next((h for h in options if key(h)==key(self.published)),None)
        if key(retained)==key(best):
            self.published=best;self.pending=None;self.streak=0
            return "retain"
        streak=self.streak+1 if key(self.pending)==key(best) else 1
        if streak>=CONFIRM:
            self.published=best;self.pending=None;self.streak=0
            return "switched" if retained is not None else "confirmed"
        self.published=retained;self.pending=best;self.streak=streak
        return "hold_incumbent" if retained is not None else "confirming"


class FeedbackReplay(AdvisoryReplay):
    schema=6

    def __init__(self):
        super().__init__()
        self.stable=Stabilizer()
        self.last_advisory=None
        self.last_trends={}
        self.stable_seen=set()
        self.tracked={}
        self.cooldowns={}
        self.stable_frames=0
        self.raw_switches=0
        self.stable_switches=0
        self.suppressed_frames=0
        self.hold_frames=0
        self.rising_frames=0
        self.cooldown_frames=0
        self.stable_review_frames=0

    def track(self,row,tasks,tick):
        frame=row["frame"]
        for rid,r in self.records.items():
            if rid not in self.stable_seen:
                self.stable_seen.add(rid)
                h=self.stable.published
                if h is not None and r["issued_frame"]==self.frame and all(
                        r[k]==h[k] for k in ("actor","from","to","expected_epoch","expires")):
                    self.tracked[rid]={"grant":rid,"actor":r["actor"],"from":r["from"],"to":r["to"],
                        "advice_frame":r["issued_frame"],"issued_frame":r["issued_frame"],
                        "status":"pending","ended_frame":None,"first_return":None,"returned_calls":0,
                        "no_calls":0,"effect_records":0,"first_effect":None,"first_terminal_effect":None,
                        "target_phase":tasks[r["to"]]["operation"]["phase"]}
            t=self.tracked.get(rid)
            if t is None:continue
            if t["status"]=="pending" and r["status"] in FAILED:
                self.cooldowns[r["to"]]=tick+COOLDOWN-1
            t.update(status=r["status"],ended_frame=r["ended_frame"],target_phase=tasks[r["to"]]["operation"]["phase"])
            if r["status"]!="consumed":continue
            for c in row["calls"]:
                if c["actor"]==r["actor"] and c["task"]==r["to"] and c["task_epoch"]==2 and c["frame"]>=r["ended_frame"]:
                    if c["sdk_returned"]:
                        t["returned_calls"]+=1
                        if t["first_return"] is None:t["first_return"]=frame
                    else:t["no_calls"]+=1
            relevant=[e for e in row["combat_effects"] if e["actor"]==r["actor"] and e["task"]==r["to"]
                      and r["ended_frame"]<=e["admitted_frame"]<frame
                      and t["first_return"] is not None and t["first_return"]<=e["admitted_frame"]]
            for e in sorted(relevant,key=lambda e:e["admitted_frame"]):
                fact={"observed_frame":frame,"admitted_frame":e["admitted_frame"],"kind":e["effect"]}
                t["effect_records"]+=1
                if t["first_effect"] is None:t["first_effect"]=fact
                if e["effect"]!="moved_closer" and t["first_terminal_effect"] is None:
                    t["first_terminal_effect"]=fact
        self.cooldowns={tid:until for tid,until in self.cooldowns.items() if until>=tick}

    def temporal(self,row,tasks):
        tick=self.seq+1
        frame=row["frame"]
        raw=row["advisory"]
        continuous=self.frame is not None and 0<frame-self.frame<=MAX_GAP
        prev=self.last_advisory
        previous_tasks={t["task"]:t for t in prev["tasks"]} if continuous else {}
        known=continuous and prev["contacts_complete"] and raw["contacts_complete"]
        self.track(row,tasks,tick)
        trends=[]
        for t in raw["tasks"]:
            tid=t["task"];old=previous_tasks.get(tid)
            shortage=(t["shortage"]-old["shortage"] if old is not None
                      and t["reason"]!="not_waiting" and old["reason"]!="not_waiting" else None)
            home=t["home_contacts"]-old["home_contacts"] if known and old is not None else None
            obj=t["objective_contacts"]-old["objective_contacts"] if known and old is not None else None
            streak=(min(CONFIRM,self.last_trends.get(tid,{}).get("return_review_streak",0)+1)
                    if continuous else 1) if t["review_return"] else 0
            trends.append({"task":tid,"shortage_delta":shortage,"home_delta":home,"objective_delta":obj,
                        "rising_contact":obj is not None and obj>0,
                        "cooldown_samples":max(0,self.cooldowns.get(tid,tick-1)-tick+1),
                        "return_review_streak":streak,"review_return":streak>=CONFIRM})
        by_task={t["task"]:t for t in trends}
        options=[h for h in self.raw_choices if not by_task[h["to"]]["rising_contact"]
                 and by_task[h["to"]]["cooldown_samples"]==0]
        last=self.stable.published
        mode=self.stable.select(continuous,options)
        now=self.stable.published
        if continuous and prev["hint"] is not None and raw["hint"] is not None and key(prev["hint"])!=key(raw["hint"]):
            self.raw_switches+=1
        if continuous and last is not None and now is not None and key(last)!=key(now):self.stable_switches+=1
        self.stable_frames+=int(now is not None)
        self.suppressed_frames+=int(raw["hint"] is not None and key(now)!=key(raw["hint"]))
        self.hold_frames+=int(mode=="hold_incumbent")
        self.rising_frames+=int(any(t["rising_contact"] for t in trends))
        self.cooldown_frames+=int(any(t["cooldown_samples"]>0 for t in trends))
        self.stable_review_frames+=int(any(t["review_return"] for t in trends))
        self.last_advisory=copy.deepcopy(raw)
        self.last_trends=by_task
        return {"frame":frame,"tick":tick,"previous_frame":self.frame,"continuous":continuous,
            "trends":trends,"available":len(options),"preferred":options[0] if options else None,
            "pending":self.stable.pending,"pending_count":self.stable.streak,"mode":mode,
            "hint":now,"tracked":[self.tracked[rid] for rid in sorted(self.tracked)]}

    def finish_extension(self,row,tasks,candidates):
        super().finish_extension(row,tasks,candidates)
        expected=self.temporal(row,tasks)
        require(same(row["feedback"],expected),"feedback stability/trend/lifecycle mismatch")

    def summary(self):
        r=super().summary()
        # Inherited raw-advice counts are not stable approval evidence.
        for k in ("matching_external_grants","matching_consumed_grants","matching_epoch2_returned_grants"):
            r["raw_"+k]=r.pop(k)
        r.update(stable_hint_frames=self.stable_frames,raw_adjacent_switches=self.raw_switches,
            stable_adjacent_switches=self.stable_switches,raw_hint_not_published_frames=self.suppressed_frames,
            hold_incumbent_frames=self.hold_frames,rising_contact_frames=self.rising_frames,
            cooldown_frames=self.cooldown_frames,stable_return_review_frames=self.stable_review_frames,
            stable_matching_grants=len(self.tracked),
            stable_matching_consumed=sum(t["status"]=="consumed" for t in self.tracked.values()),
            stable_matching_returned=sum(t["first_return"] is not None for t in self.tracked.values()),
            stable_matching_terminal_effects=sum(t["first_terminal_effect"] is not None for t in self.tracked.values()),
            scope="accepted-frame memory and associated terminal-effect evidence; not native acceptance or strategy efficacy")
        return r


def audit(lines,require_stable=False,require_feedback=False):
    r=FeedbackReplay()
    try:
        for line in lines:
            if line.startswith(PREFIX):r.check(json.loads(line[len(PREFIX):]))
        result=r.summary()
        if require_feedback and not result["stable_matching_terminal_effects"]:
            result.update(status="BLOCKED",reason="no published stable hint matched to explicit consumed grant, epoch-2 return and terminal observed effect")
        elif require_stable and not r.stable_frames:
            result.update(status="BLOCKED",reason="no confirmed stable reinforcement publication")
        return result
    except (ValueError,KeyError,TypeError,OverflowError,struct.error,AttributeError,IndexError) as exc:
        return {"status":"FAIL","reason":str(exc),"accepted_frames":r.seq}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("log",type=Path)
    p.add_argument("--require-stable",action="store_true")
    p.add_argument("--require-feedback",action="store_true")
    args=p.parse_args()
    with args.log.open(encoding="utf-8") as src:
        result=audit(src,args.require_stable,args.require_feedback)
    print(json.dumps(result,indent=2))
    return {"PASS":0,"FAIL":1,"BLOCKED":2}[result["status"]]


if __name__=="__main__":
    raise SystemExit(main())
