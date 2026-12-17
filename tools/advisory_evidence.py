#!/usr/bin/env python3
"""Schema 5: independent replay of bounded read-only strategic assessments.

Verifies ranking against supplied observed-contact projection and the existing
adaptive/tenure evidence. No source authentication, strategic efficacy, native
acceptance or proof that a matching external grant was caused by the advice.
"""
import argparse
import json
import struct
from pathlib import Path
from adaptive_evidence import AdaptiveReplay, donor_terminal
from fleet_evidence import team
from handoff_evidence import guard,home,dist2
from portfolio_evidence import require,uid,point,f32,mapping

PREFIX="SKYLYN_ADVISORY "
MAX_CONTACTS=128
MIN_SAMPLES=2
WINDOW=8
MAX_U64=2**64-1


def integer(v,low=0,high=MAX_U64):
    require(type(v) is int and low<=v<=high,"invalid advisory integer")
    return v


def same(a,b):
    # bool is not int, and no extra output fields are permitted.
    return json.dumps(a,sort_keys=True,separators=(",",":"))==json.dumps(b,sort_keys=True,separators=(",",":"))


class AdvisoryReplay(AdaptiveReplay):
    schema=5

    def __init__(self):
        super().__init__()
        self.previous_hint=None
        self.seen_grants=set()
        self.matched={}
        self.matched_commits=set()
        self.matched_returns=set()
        self.hint_frames=0
        self.return_review_frames=0
        self.truncated_frames=0

    def rederive(self,row,tasks,candidates):
        record=row["advisory"]
        require(type(record) is dict and set(record)=={"frame","observed_contacts","contacts_complete","contacts",
                "tasks","alternatives","hint"} and integer(record["frame"],1)==row["frame"],
                "invalid/stale advisory report")
        count=integer(record["observed_contacts"])
        complete=count<=MAX_CONTACTS
        require(record["contacts_complete"] is complete and type(record["contacts"]) is list
                and len(record["contacts"])==min(MAX_CONTACTS,count),"invalid contact completeness")
        positions=[]
        last=0
        for item in record["contacts"]:
            require(type(item) is list and len(item)==2,"invalid projected contact")
            tag=uid(item[0]);point(item[1])
            require(tag>last and (tag not in candidates or candidates[tag]["pos"] is None),
                    "duplicate, unsorted or friendly projected contact")
            last=tag
            positions.append(item[1])
        after=mapping(row["claims_after"])
        consumed=mapping(row["consumed_after"])
        frame=row["frame"]
        used={r["actor"] for r in self.records.values()}
        cross=lambda r:team(tasks[r["from"]])!=team(tasks[r["to"]])
        busy=any(cross(r) and (r["status"]=="pending" or r["issued_frame"]==frame or
                    r["status"] in {"cancelled","invalidated"} and r["ended_frame"]==frame)
                 for r in self.records.values())
        allocs={a["task"]:a for a in row["allocations"]}
        def available(c):
            return (guard(c) and c["tag"] not in after and c["idle"] is True
                    and c["move_available"] is True and c["pos"] is not None)
        def contact_count(t,at_home):
            d=t["operation"]["decision"]
            k="home" if at_home else "objective"
            return sum(dist2(p,d[k])<=f32(d[k+"_radius"])**2 for p in positions)
        assessments=[]
        choices=[]
        for tid,t in tasks.items():
            op=t["operation"];d=op["decision"];receiver=team(t)
            phase=op["phase"];waiting=phase=="waiting"
            active=sum(m["status"]=="active" and after.get(m["tag"])==tid for m in op["members"])
            fresh=sum(available(c) and home(c,t) and self.members.get(tag)==receiver
                      and tag not in consumed and tag not in self.leases
                      for tag,c in candidates.items()) if waiting else 0
            shortage=max(0,d["members"]-fresh) if waiting else 0
            slack=max(0,d["launch_deadline"]-frame)
            home_n=contact_count(t,True);obj_n=contact_count(t,False)
            review=complete and phase in {"advancing","engaging"} and active>0 and home_n==0 and obj_n>active
            expiry=min(d["launch_deadline"],min(MAX_U64,frame+WINDOW))
            allocation=allocs.get(tid,{}).get("result")
            n=0
            if not waiting:reason="not_waiting"
            elif allocation=="higher_priority":reason="higher_priority"
            elif allocation!="insufficient":reason="internal_conflict"
            elif shortage==0:reason="no_shortage"
            elif shortage!=1:reason="multi_shortage"
            elif expiry-frame<=MIN_SAMPLES:reason="deadline"
            elif len(self.records)>=32:reason="grant_limit"
            elif busy:reason="transfer_busy"
            elif any(r["status"]=="pending" and r["to"]==tid for r in self.records.values()):reason="target_pending"
            elif not complete:reason="contact_limit"
            elif home_n:reason="home_contact"
            elif self.quotas[receiver]>=8:reason="quota_limit"
            else:
                for actor,c in candidates.items():
                    if not available(c) or not home(c,t) or actor in used or actor not in self.leases:continue
                    source,epoch=self.leases[actor]
                    src=tasks[source];donor=team(src)
                    if (epoch!=1 or consumed.get(actor)!=source or not self.can_transfer(actor,donor,receiver)
                            or not home(c,src) or contact_count(src,True)>0
                            or not donor_terminal(tasks,donor) or not self.source_settled(source,actor,tasks)):
                        continue
                    n+=1
                    choice={"actor":actor,"from":source,"to":tid,"from_team":donor,"to_team":receiver,
                            "expected_epoch":1,"expires":expiry,"min_new_samples":MIN_SAMPLES}
                    choices.append(((t["priority"],slack,obj_n,tid,actor,source),choice))
                reason="candidate" if n else "no_donor"
            assessments.append({"task":tid,"team":receiver,"fresh_ready":fresh,"shortage":shortage,"active":active,
                                "launch_slack":slack,"home_contacts":home_n,"objective_contacts":obj_n,
                                "reason":reason,"donor_options":n,"review_return":review})
        choices.sort(key=lambda pair:pair[0])
        self.raw_choices=[pair[1] for pair in choices]
        hint=choices[0][1] if choices else None
        return assessments,len(choices),hint

    def finish_extension(self,row,tasks,candidates):
        # The underlying replay first accounts for this frame's effects and
        # all actual claims/tenures/membership. Only then assess the input.
        super().finish_extension(row,tasks,candidates)
        assessments,n,hint=self.rederive(row,tasks,candidates)
        actual=row["advisory"]
        if self.schema==5:require("feedback" not in row,"feedback trace in advisory schema 5")
        require(same(actual["tasks"],assessments),"task advisory assessment mismatch")
        require(integer(actual["alternatives"])==n and same(actual["hint"],hint),"advisory ranking/hint mismatch")
        self.hint_frames+=int(hint is not None)
        self.return_review_frames+=int(any(t["review_return"] for t in assessments))
        self.truncated_frames+=int(not actual["contacts_complete"])
        # Match, never authorize. A different explicit grant is legal under
        # schema 4 and still legal here; it just cannot satisfy this gate.
        for rid,r in self.records.items():
            if rid not in self.seen_grants:
                if self.previous_hint is not None and r["issued_frame"]==self.frame and all(
                        r[k]==self.previous_hint[k] for k in ("actor","from","to","expected_epoch","expires")):
                    self.matched[rid]=(r["actor"],r["to"])
                self.seen_grants.add(rid)
            if rid in self.matched and r["status"]=="consumed":
                self.matched_commits.add(rid)
        for c in row["calls"]:
            if c["sdk_returned"] and c["task_epoch"]==2:
                for rid,pair in self.matched.items():
                    if rid in self.matched_commits and pair==(c["actor"],c["task"]):
                        self.matched_returns.add(rid)
        self.previous_hint=hint

    def summary(self):
        result=super().summary()
        result.update(hint_frames=self.hint_frames,return_review_frames=self.return_review_frames,
                      truncated_contact_frames=self.truncated_frames,
                      matching_external_grants=len(self.matched),
                      matching_consumed_grants=len(self.matched_commits),
                      matching_epoch2_returned_grants=len(self.matched_returns),
                      scope="advice rederivation and matching grant evidence only; not causal strategy/native proof")
        return result


def audit(lines,require_advice=False,require_adoption=False):
    replay=AdvisoryReplay()
    try:
        for line in lines:
            if line.startswith(PREFIX):
                replay.check(json.loads(line[len(PREFIX):]))
        result=replay.summary()
        if require_adoption and not replay.matched_returns:
            result.update(status="BLOCKED",reason="no exact prior-frame hint matched to explicit consumed grant and epoch-2 returned call")
        elif require_advice and not replay.hint_frames:
            result.update(status="BLOCKED",reason="no eligible reinforcement hint")
        return result
    except (ValueError,KeyError,TypeError,OverflowError,struct.error,AttributeError,IndexError) as exc:
        return {"status":"FAIL","reason":str(exc),"accepted_frames":replay.seq}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("log",type=Path)
    p.add_argument("--require-advice",action="store_true")
    p.add_argument("--require-adoption",action="store_true")
    args=p.parse_args()
    with args.log.open(encoding="utf-8") as src:
        result=audit(src,args.require_advice,args.require_adoption)
    print(json.dumps(result,indent=2))
    return {"PASS":0,"FAIL":1,"BLOCKED":2}[result["status"]]


if __name__=="__main__":
    raise SystemExit(main())
