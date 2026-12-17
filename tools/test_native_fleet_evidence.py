"""Independently assembled native-shaped synthetic envelope and schema7 rows."""
import copy
import json
import unittest
from native_fleet_evidence import audit,PREFIX,CORE,SCOPES,QUOTAS
from test_fleet_evidence import task,fleet,fact,fcall,reservation
from test_portfolio_evidence import row,candidate,alloc
from test_handoff_evidence import ext
from test_advisory_evidence import advice,assessment
from test_feedback_evidence import annotate
from test_evaluation_evidence import evaluate

TAGS=[40,41,42,43]
MEMBERS=[[40,70],[41,70],[42,80],[43,80]]
LEASES=[[40,10,1],[41,10,1],[42,11,1],[43,11,1]]
CLAIMS=[[40,10],[41,10],[42,11],[43,11]]
STARTS=[[2,2],[2,4],[2,6],[4,6]]
ENDS=[[6,2],[6,4],[2,9],[4,9]]
OBJECTIVES=[[30,2],[2,30]]

def synthetic_rows():
    rs=[]
    for i,frame in enumerate([7,8,9]):
        # First callback is waiting; next frame enrolls all four and launches
        # both whole groups, final observation records arrival for each call.
        cs=[] if i==0 else [candidate(a,"guard" if i==1 else "assigned",None if i==1 else CLAIMS[j][1],
                            pos=STARTS[j] if i==1 else ENDS[j]) for j,a in enumerate(TAGS)]
        tasks=[]
        for j,(tid,team) in enumerate(SCOPES):
            roster=[] if i==0 else [(a,"active") for a in TAGS[j*2:j*2+2]]
            t=task(tid,team,i+1,frame,"waiting" if i<2 else "advancing",
                   "waiting" if i==0 else "advancing",roster,None if i==0 else 8)
            t["operation"]["decision"].update(members=2,home=[0,0],home_radius=14,objective=OBJECTIVES[j],
                objective_radius=6,corridor=16)
            t["navigation"]["sites"]=ENDS
            t["graph"]["tiles"]=[[x,y] for x in range(11) for y in range(11)]
            tasks.append(t)
        selected=[alloc(tid,j+1,2,[],[],[],"insufficient") if i==0 else
                  alloc(tid,j+1,2,TAGS[2*j:2*j+2],TAGS[2*j:2*j+2],TAGS[2*j:2*j+2],"assigned")
                  for j,(tid,_) in enumerate(SCOPES)] if i<2 else []
        calls=[fcall(a,CLAIMS[j][1],MEMBERS[j][1],frame,ENDS[j]) for j,a in enumerate(TAGS)] if i==1 else []
        effects=[dict(task=CLAIMS[j][1],actor=a,admitted_frame=8,action="move",effect="arrived",attribution="UNCONFIRMED")
                 for j,a in enumerate(TAGS)] if i==2 else []
        r=ext(row(i+1,frame,cs,TAGS if i==1 else [],CLAIMS if i==2 else [],CLAIMS if i else [],selected,tasks,
                  CLAIMS if i else [],CLAIMS if i else [],calls),LEASES if i==2 else [],LEASES if i else [],effects=effects)
        fleet(r,MEMBERS if i==2 else [],MEMBERS if i else [],MEMBERS if i==1 else [],
              [fact(a,pos=STARTS[j] if i==1 else ENDS[j]) for j,a in enumerate(TAGS)] if i else [],
              closing=[reservation(a,ENDS[j],"returned") for j,a in enumerate(TAGS)] if i==1 else [])
        r["fleet"]["capacity"]=4
        for t in r["fleet"]["teams"]:t["max_members"]=2
        r["rebalance"]=dict(quotas_before=QUOTAS,quotas_after=QUOTAS,transfers=[])
        a=[assessment(frame,tid,team,shortage=2 if i==0 else 0,
                reason="multi_shortage" if i==0 else "not_waiting",active=0 if i==0 else 2)
           for tid,team in SCOPES]
        advice(r,a)
        annotate(r,rs[-1] if rs else None)
        rs.append(r)
    return evaluate(rs)

def fixtures(rows=None,with_rejected=True,include_end=True):
    rows=synthetic_rows() if rows is None else rows
    records=[(PREFIX,dict(schema=1,type="start",frame=6,mode="evaluation_no_approval",scopes=SCOPES))]
    callback=0
    for i,r in enumerate(rows):
        if i==1 and with_rejected:
            callback+=1;records.append((PREFIX,dict(schema=1,type="rejected",frame=7,callback=callback,seq=i,attempt_count=0)))
        callback+=1
        records.append((CORE,r))
        records.append((PREFIX,dict(schema=1,type="step",frame=r["frame"],seq=r["seq"],callback=callback,
                    ready=[c["tag"] for c in r["candidates"] if c["pos"] is not None],
                    action_errors=0,attempts=[dict(team=c["fleet_team"],task=c["task"],actor=c["actor"],
                        epoch=c["task_epoch"],frame=c["frame"],gate_admitted=True,sdk_returned=c["sdk_returned"])
                        for c in r["calls"]])))
    if include_end:records.append((PREFIX,dict(schema=1,type="end",callbacks=callback,accepted=len(rows))))
    return copy.deepcopy(records)

def encode(records):return [p+json.dumps(x) for p,x in records]

class NativeTests(unittest.TestCase):
    def bad(self,change):
        rs=fixtures();change(rs);r=audit(encode(rs));self.assertEqual(r["status"],"FAIL",r)
    def test_paired_complete_both_teams(self):
        r=audit(encode(fixtures()),OBJECTIVES)
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual((r["accepted_frames"],r["callbacks"],r["rejected_frames"]),(3,4,1))
        self.assertEqual(r["returned_calls"],4);self.assertEqual(r["progress_teams"],[70,80])
        self.assertEqual(r["parallel_return_frames"],1)
    def test_short_prefix_blocks_progress(self):
        r=audit(encode(fixtures(synthetic_rows()[:2])))
        self.assertEqual(r["status"],"BLOCKED",r)
    def test_no_end_blocks(self):
        r=audit(encode(fixtures(include_end=False)));self.assertEqual(r["status"],"BLOCKED",r)
    def test_orphan_core_rejected(self):
        self.assertEqual(audit(encode(fixtures()[1:]))["status"],"FAIL")
    def test_empty_blocks(self):self.assertEqual(audit([])["status"],"BLOCKED")
    def test_rejected_dispatch(self):self.bad(lambda r:r[3][1].update(attempt_count=1))
    def test_rejected_tick(self):self.bad(lambda r:r[3][1].update(seq=2))
    def test_missing_core(self):self.bad(lambda r:r.pop(4))
    def test_missing_envelope(self):self.bad(lambda r:r.pop(5))
    def test_callback_gap(self):self.bad(lambda r:r[5][1].update(callback=4))
    def test_wrong_frame(self):self.bad(lambda r:r[5][1].update(frame=9))
    def test_extra_ready_omission(self):self.bad(lambda r:r[5][1]["ready"].remove(40))
    def test_duplicate_ready(self):self.bad(lambda r:r[5][1]["ready"].append(40))
    def test_wrong_epoch(self):self.bad(lambda r:r[5][1]["attempts"][0].update(epoch=2))
    def test_wrong_team(self):self.bad(lambda r:r[5][1]["attempts"][0].update(team=80))
    def test_wrong_task(self):self.bad(lambda r:r[5][1]["attempts"][0].update(task=11))
    def test_wrong_actor(self):self.bad(lambda r:r[5][1]["attempts"][0].update(actor=41))
    def test_stale_permit(self):self.bad(lambda r:r[5][1]["attempts"][0].update(frame=7))
    def test_wrong_return(self):self.bad(lambda r:r[5][1]["attempts"][0].update(sdk_returned=False))
    def test_gate_denial(self):self.bad(lambda r:r[5][1]["attempts"][0].update(gate_admitted=False))
    def test_extra_native_dispatch(self):self.bad(lambda r:r[5][1]["attempts"].append(r[5][1]["attempts"][0]))
    def test_missing_native_dispatch(self):self.bad(lambda r:r[5][1]["attempts"].pop())
    def test_end_mismatch(self):self.bad(lambda r:r[-1][1].update(callbacks=3))
    def test_after_end(self):self.bad(lambda r:r.append(r[-1]))
    def test_wrong_objectives(self):self.assertEqual(audit(encode(fixtures()),[[31,2],[2,30]])["status"],"FAIL")
    def test_wrong_policy(self):self.bad(lambda r:r[1][1]["fleet"]["teams"][0].update(max_members=1))
    def test_forged_grant(self):self.bad(lambda r:r[4][1]["handoffs"].append({"id":90}))
    def test_core_remains_independently_checked(self):self.bad(lambda r:r[4][1]["evaluation"].update(transfers=1))
    def test_serializer_pairing_accepts_exact_fixture_shape(self):
        from native_gate_fixture import check
        self.assertEqual(check(encode([(p,r) for p,r in fixtures() if p==PREFIX]))["status"],"PASS")
    def test_serializer_pairing_missing_record_fails(self):
        from native_gate_fixture import check
        self.assertEqual(check(encode([(p,r) for p,r in fixtures() if p==PREFIX][:-1]))["status"],"FAIL")
    def test_serializer_pairing_extra_record_fails(self):
        from native_gate_fixture import check
        rs=[(p,r) for p,r in fixtures() if p==PREFIX]
        self.assertEqual(check(encode(rs+[rs[-1]]))["status"],"FAIL")
    def test_errors_count_not_native_acceptance(self):
        rs=fixtures();rs[5][1]["action_errors"]=3
        r=audit(encode(rs));self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["uncorrelated_action_errors"],3)

if __name__=="__main__":unittest.main()
