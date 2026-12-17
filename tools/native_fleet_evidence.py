#!/usr/bin/env python3
"""Audit paired native pilot envelope and Core schema 7. No native authenticity
or causal attribution is inferred from log text or SDK method return."""
import argparse
import json
import struct
from pathlib import Path
from evaluation_evidence import EvaluationReplay,PREFIX as CORE
from portfolio_evidence import require,tags,uid,f32
from advisory_evidence import same
from fleet_approval import valid_run,from_hint,KEYS

PREFIX="SKYLYN_FLEET_NATIVE "
SCOPES=[[10,70],[11,80]]
QUOTAS=[[70,2],[80,2]]
PROGRESS={"moved_closer","arrived","target_hits_decreased"}

def uint(v):
    require(type(v) is int and 0<=v<2**64,"invalid unsigned integer")
    return v

def fields(d,*keys):
    require(type(d) is dict and set(d)==set(keys),"unexpected envelope fields")

def audit(lines,objectives=None,adaptive_run=None):
    adaptive=adaptive_run is not None
    mode="adaptive_external_approval" if adaptive else "evaluation_no_approval"
    size=1 if adaptive else 2
    quotas=[[70,size],[80,size]]
    offer=None;last=None;offer_count=0;eligible=False;issued=None;observed=False
    outcomes={};epoch2_returned=0;epoch2_positive_terminal=0
    r=EvaluationReplay();start=None;pending=None;ended=False
    callbacks=0;accepted=0;rejected=0;returned=0;no_calls=0;errors=0
    returns=set();progress=set();parallel=0
    def result(status,reason=None):
        out=dict(status=status,mode=mode,callbacks=callbacks,
                 accepted_frames=accepted,rejected_frames=rejected,returned_calls=returned,
                 no_calls=no_calls,uncorrelated_action_errors=errors,
                 returned_teams=sorted(returns),progress_teams=sorted(progress),
                 parallel_return_frames=parallel,complete=ended,
                 scope="native-shaped host envelope and Core trace consistency; not authenticated runtime, SDK acceptance or causal efficacy")
        if adaptive:out.update(run=adaptive_run,offers=offer_count,approval_outcomes=outcomes,
            issued=issued is not None,issued_request=issued,grant_observed=observed,epoch2_returned_calls=epoch2_returned,
            epoch2_positive_terminal_effects=epoch2_positive_terminal)
        if reason:out["reason"]=reason
        if accepted:out["core"]=r.summary()
        return out
    try:
        require(not adaptive or valid_run(adaptive_run),"invalid adaptive run ID")
        for line in lines:
            if line.startswith(CORE):
                require(start is not None and not ended and pending is None and offer is None,"orphan or duplicate Core report / unresolved offer")
                row=json.loads(line[len(CORE):])
                require(row["frame"]>start,"Core frame precedes start")
                if issued is None:
                    require(not row["handoffs"] and not row["rebalance"]["transfers"]
                            and same(row["rebalance"]["quotas_before"],quotas)
                            and same(row["rebalance"]["quotas_after"],quotas),"unexpected authorization or quota change without external approval")
                else:
                    require(adaptive and len(row["handoffs"])==1,"issued grant missing or unexpected grant")
                    g=row["handoffs"][0]
                    expected=dict(id=issued["id"],actor=issued["actor"],**{"from":issued["from"],"to":issued["to"]},
                                  expected_epoch=issued["epoch"],expires=issued["expires"],issued_frame=issued["frame"])
                    require(same({k:g[k] for k in expected},expected),"grant differs from exact external approval")
                teams=row["fleet"]["teams"]
                require(row["fleet"]["parent"]==6 and row["fleet"]["capacity"]==2*size
                        and same(teams,[dict(id=70,parent=6,priority=1,max_members=size),
                                        dict(id=80,parent=6,priority=2,max_members=size)]),"pilot Team policy mismatch")
                decisions=[t["operation"]["decision"] for t in row["tasks"]]
                require(same([[d["id"],d["team"]] for d in decisions],SCOPES)
                        and all(d["members"]==size for d in decisions),"pilot task policy mismatch")
                coords=[[f32(x) for x in d["objective"]] for d in decisions]
                require(coords[0]!=coords[1],"duplicate objective")
                if objectives is not None:
                    require(same(coords,[[f32(x) for x in v] for v in objectives]),"operator objective mismatch")
                # Defer replay until paired envelope is present.
                pending=row
                continue
            if not line.startswith(PREFIX):continue
            x=json.loads(line[len(PREFIX):]);kind=x["type"]
            require(type(x["schema"]) is int and x["schema"]==1 and not ended,"bad envelope schema or post-end record")
            if kind=="start":
                fields(x,"schema","type","frame","mode","scopes",*(["run"] if adaptive else []))
                require(start is None and x["mode"]==mode and (not adaptive or x["run"]==adaptive_run)
                        and same(x["scopes"],SCOPES),"invalid start scope/mode/run")
                start=uint(x["frame"])
                continue
            require(start is not None,"record before start")
            if kind=="offer":
                fields(x,"schema","type","request")
                require(adaptive and eligible and pending is None and last is not None and offer is None
                        and issued is None and offer_count<4,"offer outside current accepted boundary or limit")
                h=last["feedback"]["hint"]
                require(h is not None and same(x["request"],from_hint(adaptive_run,last["frame"],h)),
                        "offer is not exact published stable hint")
                offer=x["request"];offer_count+=1;eligible=False
                continue
            if kind=="approval":
                fields(x,"schema","type","frame","status","received")
                require(adaptive and offer is not None and pending is None and uid(x["frame"])==offer["frame"],
                        "approval without current offer")
                status=x["status"];received=x["received"]
                if status in ("timeout","malformed","unreadable","offer_io_failed"):
                    require(received is None,"failure result has parsed request")
                elif status in ("mismatch","issued","core_rejected"):
                    fields(received,"run",*KEYS)
                    require(valid_run(received["run"]) and all(uint(received[k])==received[k] for k in KEYS),
                            "invalid parsed request")
                    require(same(received,offer)==(status!="mismatch"),"approval outcome inconsistent with request match")
                    if status=="issued":
                        require(issued is None,"second grant issuance")
                        issued=received
                else:raise ValueError("unknown approval outcome")
                outcomes[status]=outcomes.get(status,0)+1;offer=None
                continue
            require(offer is None,"callback/end before approval outcome")
            if kind=="end":
                fields(x,"schema","type","callbacks","accepted")
                require(pending is None and uint(x["callbacks"])==callbacks and uint(x["accepted"])==accepted,"end counter or pairing mismatch")
                ended=True
                continue
            require(uid(x["callback"])==callbacks+1,"native callback sequence mismatch")
            if kind=="rejected":
                fields(x,"schema","type","frame","callback","seq","attempt_count")
                uint(x["frame"])
                require(pending is None and uint(x["seq"])==accepted and uint(x["attempt_count"])==0,"rejected observation dispatched or advanced accepted sequence")
                callbacks+=1;rejected+=1;eligible=False
                continue
            require(kind=="step","unknown envelope record")
            fields(x,"schema","type","callback","seq","frame","ready","action_errors","attempts")
            row=pending
            require(row is not None and uid(x["seq"])==accepted+1==row["seq"]
                    and uid(x["frame"])==row["frame"],"native/Core pair mismatch")
            ready=tags(x["ready"]);action_errors=uint(x["action_errors"])
            require({a["actor"] for a in row["fleet"]["board"]["actors"]}<=ready
                    and {c["tag"] for c in row["candidates"] if c["pos"] is not None}<=ready,
                    "native ready set omits observed actor")
            expected=[dict(team=c["fleet_team"],task=c["task"],actor=c["actor"],epoch=c["task_epoch"],
                           frame=c["frame"],gate_admitted=True,sdk_returned=c["sdk_returned"]) for c in row["calls"]]
            require(same(x["attempts"],expected),"scoped native attempts do not match Core call witnesses")
            require(all(c["actor"] in ready and c["epoch"] in ((1,2) if adaptive else (1,))
                        and dict(SCOPES)[c["task"]]==c["team"] for c in expected),
                    "pilot permit scope/epoch/ready mismatch")
            for c in expected:
                if c["epoch"]==2:
                    require(issued is not None and c["actor"]==issued["actor"] and c["task"]==issued["to"]
                            and c["team"]==issued["to_team"] and row["handoffs"][0]["status"]=="consumed",
                            "epoch-2 call not covered by consumed external approval")
            r.check(row)
            if issued is not None:observed=True
            epoch2_returned+=sum(c["epoch"]==2 and c["sdk_returned"] for c in expected)
            current={c["team"] for c in expected if c["sdk_returned"]}
            returns.update(current);parallel+=int(len(current)==2)
            returned+=sum(c["sdk_returned"] for c in expected)
            no_calls+=sum(not c["sdk_returned"] for c in expected)
            for e in row["combat_effects"]:
                if e["effect"] in PROGRESS:progress.add(dict(SCOPES)[e["task"]])
                if adaptive and issued is not None and e["actor"]==issued["actor"] and e["task"]==issued["to"]:
                    c=r.commands[(e["task"],e["actor"],e["admitted_frame"])]
                    if c["task_epoch"]==2 and e["effect"] in {"arrived","target_hits_decreased"}:
                        epoch2_positive_terminal+=1
            errors+=action_errors;callbacks+=1;accepted+=1;pending=None;last=row;eligible=True
        if start is None or not ended or not accepted:
            return result("BLOCKED","missing complete native start/step/end evidence")
        if adaptive:
            if not issued or not observed or not epoch2_returned or not epoch2_positive_terminal:
                return result("BLOCKED","no complete externally approved grant -> consume -> epoch-2 return -> later positive terminal effect")
            return result("PASS")
        if len(returns)!=2 or len(progress)!=2 or not parallel:
            return result("BLOCKED","both Teams need returned calls and later observed progress, including a parallel returned frame")
        return result("PASS")
    except (ValueError,KeyError,TypeError,OverflowError,struct.error,AttributeError,IndexError) as exc:
        # A replay failure can leave temporary internal state; never publish
        # that partial state as validated summary.
        return dict(status="FAIL",reason=str(exc),accepted_frames=accepted,callbacks=callbacks)

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("log",type=Path)
    p.add_argument("--objectives",type=float,nargs=4)
    p.add_argument("--adaptive-run",help="exact 32-hex run ID for the external approval pilot")
    args=p.parse_args()
    coords=None if args.objectives is None else [args.objectives[:2],args.objectives[2:]]
    with args.log.open(encoding="utf-8") as f:r=audit(f,coords,args.adaptive_run)
    print(json.dumps(r,indent=2))
    return {"PASS":0,"FAIL":1,"BLOCKED":2}[r["status"]]

if __name__=="__main__":raise SystemExit(main())
