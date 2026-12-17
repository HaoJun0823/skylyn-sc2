"""Synthetic schema 4 diagnostics; not Rust execution or SC2 observations."""
import copy
import json
import unittest
from adaptive_evidence import PREFIX,audit
from fleet_evidence import audit as fixed_audit,reservation
from test_fleet_evidence import fleet,fact,task,SITES,TILES
from test_handoff_evidence import fixture as handoff_fixture,pending,transfer,grant,quiet
from test_portfolio_evidence import candidate,alloc

INITIAL=[[70,1],[80,1]]
AFTER=[[70,0],[80,2]]


def convert(rs, *, large=False):
    for i,r in enumerate(rs):
        frame=r["frame"]
        committed=bool(r["handoffs"] and r["handoffs"][0]["status"]=="consumed")
        past=any(x["handoffs"] and x["handoffs"][0]["status"]=="consumed" for x in rs[:i])
        for t in r["tasks"]:
            tid=t["operation"]["decision"]["id"]
            tm=70 if tid==10 else 80
            t["operation"]["decision"].update(team=tm,objective=[20,0],objective_radius=3,corridor=6,step=4)
            t["navigation"]["policy"]["team"]=tm
            t["navigation"]["sites"]=copy.deepcopy(SITES)+[[2,2]]
            t["graph"]["policy"]["team"]=tm
            t["graph"]["tiles"]=copy.deepcopy(TILES)
        if i==0:
            r["allocations"][1].update(eligible=[],available=[])
        closing=[]
        for c in r["calls"]:
            p=[2,2] if c["phase"]=="returning" else [5,2]
            c.update(fleet_team=70 if c["task"]==10 else 80,point=p)
            if c["sdk_returned"]:closing.append(reservation(c["actor"],p,"returned"))
        old=[[40,80 if past else 70]] if i else []
        new=[[40,80 if committed or past else 70]]
        enroll=[[40,70]] if i==0 else []
        actors=[fact(c["tag"],"idle" if c["idle"] else "other",pos=c["pos"])
                for c in r["candidates"] if c["pos"] is not None and c["tag"]==40]
        fleet(r,old,new,enroll,actors,[],closing)
        r["schema"]=4
        r["rebalance"]={"quotas_before":copy.deepcopy(AFTER if past else INITIAL),
                        "quotas_after":copy.deepcopy(AFTER if committed or past else INITIAL),
                        "transfers":[[40,70,80,90]] if committed and not past else []}
        if large:
            # Initial 1+2 capacity, two-person target. Transfer shifts to 0+3.
            r["fleet"]["capacity"]=3
            r["fleet"]["teams"][1]["max_members"]=2
            for k in ("quotas_before","quotas_after"):
                r["rebalance"][k][1][1]+=1
            r["tasks"][1]["operation"]["decision"]["members"]=2
            for a in r["allocations"]:
                if a["task"]==11:a["count"]=2
    return rs


def fixture():
    return convert(handoff_fixture())


def encode(rows):
    return [PREFIX+json.dumps(r) for r in rows]


def waiting_case(rec, actor=None):
    return convert(handoff_fixture()[:4]+[pending(5,11,rec,actor=actor)])


def fixed_control():
    # Same synthetic actor observations and task policies through frame 11.
    # No cross-Team authorization or transfer in the fixed partition.
    rs=waiting_case(grant("expired",11,quiet(10,1),expires=11))
    for r in rs:
        r["schema"]=3
        r.pop("rebalance")
        r["handoffs"]=[]
    return rs


class AdaptiveTests(unittest.TestCase):
    def bad(self,mutate):
        rs=fixture();mutate(rs)
        self.assertEqual(audit(encode(rs))["status"],"FAIL")

    def test_rebalance_commit_and_permit(self):
        result=audit(encode(fixture()),True)
        self.assertEqual(result["status"],"PASS",result)
        self.assertEqual(result["cross_team_transfers"],1)
        self.assertEqual(result["cross_team_epoch2_sdk_returns"],1)
        self.assertEqual(result["unique_allocated"],1)
        self.assertEqual(result["final_quotas"],{70:0,80:2})

    def test_matched_fixed_partition_control(self):
        a=fixture();b=fixed_control()
        self.assertEqual([r["candidates"] for r in a],[r["candidates"] for r in b])
        self.assertEqual([r["tasks"][1]["operation"]["decision"] for r in a],
                         [r["tasks"][1]["operation"]["decision"] for r in b])
        res=fixed_audit(["SKYLYN_FLEET "+json.dumps(r) for r in b])
        self.assertEqual(res["status"],"PASS",res)
        self.assertEqual(b[-1]["tasks"][1]["operation"]["phase"],"waiting")
        self.assertEqual(audit(encode(a),True)["status"],"PASS")
        self.assertEqual(a[-1]["tasks"][1]["operation"]["phase"],"advancing")

    def test_same_team_epoch2_not_cross_team_witness(self):
        rs=fixture()
        for i,r in enumerate(rs):
            t=r["tasks"][1]
            t["operation"]["decision"]["team"]=70
            t["navigation"]["policy"]["team"]=70
            t["graph"]["policy"]["team"]=70
            r["tasks"].append(task(12,80,r["seq"],r["frame"]))
            r["allocations"].append(alloc(12,3,1,[],[],[],"insufficient"))
            if i==0:r["allocations"][1]["eligible"]=[40]
            r["fleet"]["members_before"]=[[40,70]] if i else []
            r["fleet"]["members_after"]=[[40,70]]
            for c in r["calls"]:c["fleet_team"]=70
            r["rebalance"]={"quotas_before":INITIAL,"quotas_after":INITIAL,"transfers":[]}
        result=audit(encode(rs),True)
        self.assertEqual(result["status"],"BLOCKED",result)
        self.assertEqual(result["transfers"],1)
        self.assertEqual(result["epoch2_sdk_returns"],1)
        self.assertEqual(result["cross_team_transfers"],0)

    def test_competing_cross_grants(self):
        rs=fixture()
        rs[3]["handoffs"].append({**rs[3]["handoffs"][0],"id":91})
        res=audit(encode(rs))
        self.assertEqual(res["status"],"FAIL")
        self.assertIn("competing cross-Team grants",res["reason"])

    def test_pending_is_not_rebalance(self):
        result=audit(encode(fixture()[:4]),True)
        self.assertEqual(result["status"],"BLOCKED",result)
        self.assertEqual(result["final_quotas"],{70:1,80:1})

    def test_wrong_original_team(self):
        self.bad(lambda r:r[-1]["calls"][0].update(fleet_team=70))

    def test_old_epoch(self):
        self.bad(lambda r:r[-1]["calls"][0].update(task_epoch=1))

    def test_wrong_quota_history(self):
        self.bad(lambda r:r[-1]["rebalance"].update(quotas_before=AFTER))

    def test_quota_minted(self):
        self.bad(lambda r:r[-1]["rebalance"]["quotas_after"][1].__setitem__(1,3))

    def test_quota_destroyed(self):
        self.bad(lambda r:r[-1]["rebalance"]["quotas_after"][1].__setitem__(1,1))

    def test_negative_quota(self):
        self.bad(lambda r:r[-1]["rebalance"]["quotas_after"][0].__setitem__(1,-1))

    def test_boolean_quota(self):
        self.bad(lambda r:r[-1]["rebalance"]["quotas_after"][0].__setitem__(1,False))

    def test_duplicate_quota(self):
        self.bad(lambda r:r[-1]["rebalance"]["quotas_after"].append([70,0]))

    def test_membership_changed_early(self):
        self.bad(lambda r:r[3]["fleet"].update(members_after=[[40,80]]))

    def test_quota_changed_early(self):
        self.bad(lambda r:r[3]["rebalance"].update(quotas_after=AFTER))

    def test_omitted_transfer_event(self):
        self.bad(lambda r:r[-1]["rebalance"].update(transfers=[]))

    def test_wrong_actor_or_grant_event(self):
        self.bad(lambda r:r[-1]["rebalance"].update(transfers=[[40,70,80,91]]))

    def test_old_roster_must_remain(self):
        self.bad(lambda r:r[-1]["tasks"][0]["operation"].update(members=[]))

    def test_old_roster_cannot_reactivate(self):
        self.bad(lambda r:r[-1]["tasks"][0]["operation"]["members"][0].update(status="active"))

    def test_stale_membership(self):
        self.bad(lambda r:r[-1]["fleet"].update(members_after=[[40,70]]))

    def test_unsettled_source(self):
        self.bad(lambda r:r[2].update(combat_effects=[]))

    def test_no_second_fresh_quiet(self):
        self.bad(lambda r:r[-1]["candidates"][0].update(move_available=None))

    def test_expired_grant(self):
        self.bad(lambda r:[q["handoffs"][0].update(expires=11) for q in r[3:]])

    def test_cancelled_grant_keeps_quota(self):
        rows=waiting_case(grant("cancelled",10,quiet(10,1)))
        result=audit(encode(rows),True)
        self.assertEqual(result["status"],"BLOCKED",result)
        self.assertEqual(result["final_quotas"],{70:1,80:1})

    def test_expiry_keeps_quota(self):
        rows=waiting_case(grant("expired",11,quiet(10,1),expires=11))
        rows[3]["handoffs"][0]["expires"]=11
        result=audit(encode(rows),True)
        self.assertEqual(result["status"],"BLOCKED",result)
        self.assertEqual(result["final_quotas"],{70:1,80:1})

    def test_revoke_keeps_quota(self):
        rows=waiting_case(grant("invalidated",10,quiet(10,1)),candidate(40,"revoked",pos=None))
        result=audit(encode(rows),True)
        self.assertEqual(result["status"],"BLOCKED",result)
        self.assertEqual(result["final_quotas"],{70:1,80:1})

    def test_no_call_is_not_return_evidence_but_commit_stands(self):
        rs=fixture();last=rs[-1]
        last["calls"][0]["sdk_returned"]=False
        last["tasks"][1]["operation"]["members"][0]["status"]="paused"
        last["claims_after"]=[]
        last["fleet"]["board"]["closing"]=[]
        result=audit(encode(rs),True)
        self.assertEqual(result["status"],"BLOCKED",result)
        self.assertEqual(result["cross_team_transfers"],1)
        self.assertEqual(result["final_quotas"],{70:0,80:2})

    def test_waiting_donor_task_rejects_transfer(self):
        rs=fixture()
        for r in rs:
            r["tasks"].append(task(12,70,r["seq"],r["frame"]))
            eligible=[40] if r["seq"]==1 else []
            r["allocations"].append(alloc(12,3,1,eligible,[],[],"insufficient"))
        # Failure must be donor validity, not unrelated first-frame mismatch.
        res=audit(encode(rs),True)
        self.assertEqual(res["status"],"FAIL",res)
        self.assertIn("donor",res["reason"])

    def test_receiver_cap(self):
        rs=fixture()
        for r in rs:
            r["fleet"]["capacity"]=9
            r["fleet"]["teams"][1]["max_members"]=8
            r["rebalance"]["quotas_before"][1][1]=8
            r["rebalance"]["quotas_after"][1][1]=8
        res=audit(encode(rs))
        self.assertEqual(res["status"],"FAIL",res)
        self.assertIn("donor/quota",res["reason"])

    def test_fixed_schema_cannot_read_adaptive(self):
        self.assertEqual(fixed_audit(["SKYLYN_FLEET "+json.dumps(r) for r in fixture()])["status"],"FAIL")

    def test_ready_waits_for_whole_group(self):
        rs=handoff_fixture()[:4]
        p=pending(5,11,grant(quiet=quiet(11,2)))
        p["pool"]=[40]
        p["allocations"][0].update(count=2,eligible=[40],available=[40])
        rs.append(p)
        q=transfer(6,12,grant("consumed",12,quiet(12,2)))
        q["candidates"].append(candidate(41))
        q["pool"]=[40,41]
        q["allocations"][0].update(count=2,eligible=[40,41],available=[40,41],selected=[40,41])
        q["consumed_after"].append([41,11])
        q["leases_after"].append([41,11,1])
        q["claims_before_dispatch"].append([41,11])
        q["claims_after"].append([41,11])
        q["tasks"][1]["operation"]["members"].append({"tag":41,"status":"active"})
        rs.append(q)
        convert(rs,large=True)
        q["fleet"]["members_after"].append([41,80])
        q["fleet"]["enrollments"].append([41,80])
        q["fleet"]["board"]["actors"].append(fact(41))
        result=audit(encode(rs),True)
        self.assertEqual(result["status"],"PASS",result)
        self.assertEqual(result["final_quotas"],{70:0,80:3})
        p["rebalance"]["transfers"]=[[40,70,80,90]]
        self.assertEqual(audit(encode(rs))["status"],"FAIL")

    def test_new_enrollment_respects_moved_quota(self):
        rs=fixture()
        from test_handoff_evidence import ext
        from test_portfolio_evidence import row
        c=row(6,12,[candidate(40,"assigned",11),candidate(41)], [41],[[40,10]],[[40,10]],
              [],[task(10,70,6,12,"finished",roster=[(40,"released")],launch=7),
                  task(11,80,6,12,"advancing",roster=[(40,"active")],launch=11)],
              [[40,11]],[[40,11]])
        c["tasks"][0]["operation"]["finished_frame"]=9
        for t in c["tasks"]:
            t["navigation"]["sites"]+= [[2,2]]
        ext(c,[[40,11,2]],[[40,11,2]],[grant("consumed",11,quiet(11,2))])
        opening=[reservation(40,[5,2],"pending")]
        fleet(c,[[40,80]],[[40,80],[41,80]],[[41,80]],[fact(40),fact(41)],opening,opening)
        c.update(schema=4,rebalance={"quotas_before":AFTER,"quotas_after":AFTER,"transfers":[]})
        result=audit(encode(rs+[c]),True)
        self.assertEqual(result["status"],"PASS",result)
        c["fleet"]["enrollments"]=[[41,70]]
        self.assertEqual(audit(encode(rs+[c]))["status"],"FAIL")


if __name__=="__main__":unittest.main()
