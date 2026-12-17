"""Independently constructed synthetic schema 5 assertions. Not Rust/SC2."""
import copy
import json
import unittest
from advisory_evidence import PREFIX,audit
from adaptive_evidence import audit as old_audit
from test_adaptive_evidence import fixture as adaptive,waiting_case
from test_handoff_evidence import grant,quiet
from test_fleet_evidence import task as fleet_task,fact
from test_portfolio_evidence import alloc,candidate


def hint(to=11,receiver=80,expires=17):
    return {"actor":40,"from":10,"to":to,"from_team":70,"to_team":receiver,
            "expected_epoch":1,"expires":expires,"min_new_samples":2}


def assessment(frame,task,team,*,active=0,shortage=0,fresh=0,reason="not_waiting",n=0,
               deadline=60,home=0,objective=0,review=False):
    return {"task":task,"team":team,"fresh_ready":fresh,"shortage":shortage,"active":active,
            "launch_slack":max(0,deadline-frame),"home_contacts":home,"objective_contacts":objective,
            "reason":reason,"donor_options":n,"review_return":review}


def advice(r,assessments,chosen=None,options=0,contacts=(),total=None):
    r["schema"]=5
    n=len(contacts) if total is None else total
    r["advisory"]={"frame":r["frame"],"observed_contacts":n,"contacts_complete":n<=128,
                   "contacts":list(contacts),"tasks":assessments,"alternatives":options,"hint":chosen}
    return r


def fixture(match=True):
    rs=adaptive()
    for i,r in enumerate(rs):
        frame=r["frame"]
        if match:
            for rec in r["handoffs"]:rec["expires"]=17
        a=assessment(frame,10,70,active=int(i<2))
        if i<2:b=assessment(frame,11,80,shortage=1,reason="no_donor")
        elif i==2:b=assessment(frame,11,80,shortage=1,reason="candidate",n=1)
        elif i==3:b=assessment(frame,11,80,shortage=1,reason="transfer_busy")
        else:b=assessment(frame,11,80,active=1)
        advice(r,[a,b],hint() if i==2 else None,int(i==2))
    return rs


def unapproved():
    # Same observations and task decisions, no external authorization.
    rs=waiting_case(grant("expired",11,quiet(10,1),expires=11))
    for i,r in enumerate(rs):
        frame=r["frame"];r["handoffs"]=[]
        a=assessment(frame,10,70,active=int(i<2))
        b=assessment(frame,11,80,shortage=1,
                     reason="no_donor" if i<2 else "candidate",n=int(i>=2))
        advice(r,[a,b],hint(expires=frame+8) if i>=2 else None,int(i>=2))
    return rs


def encode(rows):
    return [PREFIX+json.dumps(r) for r in rows]


def set_contacts(r,contacts,total=None):
    a=r["advisory"];n=len(contacts) if total is None else total
    a.update(contacts=contacts,observed_contacts=n,contacts_complete=n<=128)


def abstain(r,reason):
    a=r["advisory"];a.update(alternatives=0,hint=None)
    a["tasks"][1].update(reason=reason,donor_options=0)


def multi_target(*,priority=2,deadline=60,objective=(0,20),contacts=()):
    rs=fixture()[:3]
    for i,r in enumerate(rs):
        t=fleet_task(12,90,r["seq"],r["frame"])
        t["priority"]=priority
        t["operation"]["decision"].update(launch_deadline=deadline,objective=list(objective))
        r["tasks"].append(t)
        r["tasks"].sort(key=lambda x:(x["priority"],x["operation"]["decision"]["id"]))
        r["allocations"].append(alloc(12,priority,1,[],[],[],"insufficient"))
        r["allocations"].sort(key=lambda x:(x["priority"],x["task"]))
        r["fleet"]["capacity"]=3
        r["fleet"]["teams"].append({"id":90,"parent":6,"priority":3,"max_members":1})
        r["rebalance"]["quotas_before"].append([90,1]);r["rebalance"]["quotas_after"].append([90,1])
        a=r["advisory"]
        a["tasks"].append(assessment(r["frame"],12,90,reason="candidate" if i==2 else "no_donor",
                                     shortage=1,n=int(i==2),deadline=deadline))
        ranks={x["operation"]["decision"]["id"]:x["priority"] for x in r["tasks"]}
        a["tasks"].sort(key=lambda x:(ranks[x["task"]],x["task"]))
        if i==2:
            a["alternatives"]=2
    if contacts:
        set_contacts(rs[-1],list(contacts))
        # tests supply positions only around task 10 and 11 objectives.
        for a in rs[-1]["advisory"]["tasks"]:
            if a["task"] in (10,11):a["objective_contacts"]=len(contacts)
    return rs


class AdvisoryTests(unittest.TestCase):
    def bad(self,change):
        rs=fixture();change(rs)
        result=audit(encode(rs))
        self.assertEqual(result["status"],"FAIL",result)

    def test_prior_hint_exact_grant_commit_return(self):
        result=audit(encode(fixture()),require_adoption=True)
        self.assertEqual(result["status"],"PASS",result)
        self.assertEqual(result["hint_frames"],1)
        self.assertEqual(result["matching_epoch2_returned_grants"],1)

    def test_advice_is_not_grant_or_commit(self):
        result=audit(encode(fixture()[:3]),require_advice=True)
        self.assertEqual(result["status"],"PASS",result)
        self.assertEqual(result["matching_external_grants"],0)
        self.assertEqual(result["cross_team_transfers"],0)
        self.assertEqual(audit(encode(fixture()[:3]),require_adoption=True)["status"],"BLOCKED")

    def test_matched_unapproved_control(self):
        a=fixture();b=unapproved()
        self.assertEqual([r["candidates"] for r in a],[r["candidates"] for r in b])
        self.assertEqual([[t["operation"]["decision"] for t in r["tasks"]] for r in a],
                         [[t["operation"]["decision"] for t in r["tasks"]] for r in b])
        result=audit(encode(b),require_adoption=True)
        self.assertEqual(result["status"],"BLOCKED",result)
        self.assertEqual(result["hint_frames"],3)
        self.assertEqual(result["cross_team_transfers"],0)
        self.assertEqual(b[-1]["tasks"][1]["operation"]["phase"],"waiting")
        self.assertEqual(a[-1]["tasks"][1]["operation"]["phase"],"advancing")

    def test_priority_block_prevents_lower_recipient_hint(self):
        rs=fixture()[:3]
        for r in rs:
            r["tasks"].append(fleet_task(12,80,r["seq"],r["frame"]))
            r["allocations"].append(alloc(12,3,1,[],[],[],"higher_priority"))
            r["advisory"]["tasks"].append(assessment(r["frame"],12,80,shortage=1,reason="higher_priority"))
        res=audit(encode(rs),True)
        self.assertEqual(res["status"],"PASS",res)
        self.assertEqual(rs[-1]["advisory"]["alternatives"],1)

    def test_one_missing_actor_in_two_person_group(self):
        rs=fixture()[:3]
        for r in rs:
            r["fleet"]["capacity"]=3;r["fleet"]["teams"][1]["max_members"]=2
            r["rebalance"]["quotas_before"][1][1]=2;r["rebalance"]["quotas_after"][1][1]=2
            r["tasks"][1]["operation"]["decision"]["members"]=2
            r["allocations"][-1]["count"]=2
        for r in rs[:2]:
            r["advisory"]["tasks"][1].update(shortage=2,reason="multi_shortage")
        r=rs[-1];r["candidates"].append(candidate(41))
        r["pool"]=[41];r["allocations"][-1].update(eligible=[41],available=[41])
        r["fleet"]["members_after"].append([41,80]);r["fleet"]["enrollments"].append([41,80])
        r["fleet"]["board"]["actors"].append(fact(41))
        r["advisory"]["tasks"][1]["fresh_ready"]=1
        res=audit(encode(rs),True)
        self.assertEqual(res["status"],"PASS",res)
        self.assertEqual(rs[-1]["advisory"]["tasks"][1]["shortage"],1)

    def test_receiver_at_quota_cap_abstains(self):
        rs=fixture()[:3]
        for r in rs:
            r["fleet"]["capacity"]=9;r["fleet"]["teams"][1]["max_members"]=8
            r["rebalance"]["quotas_before"][1][1]=8;r["rebalance"]["quotas_after"][1][1]=8
            abstain(r,"quota_limit")
        self.assertEqual(audit(encode(rs),True)["status"],"BLOCKED")

    def test_missing_terminal_effect_blocks_donor(self):
        rs=fixture()[:3]
        rs[-1]["combat_effects"]=[]
        abstain(rs[-1],"no_donor")
        # The unmatched returned Move may need an opening pending endpoint;
        # source is observed at the return endpoint, so none is necessary.
        self.assertEqual(audit(encode(rs),True)["status"],"BLOCKED")

    def test_no_hint_gate(self):
        self.assertEqual(audit(encode(fixture()[:2]),True)["status"],"BLOCKED")

    def test_legal_unmatched_grant_not_rejected(self):
        result=audit(encode(fixture(False)),require_adoption=True)
        self.assertEqual(result["status"],"BLOCKED",result)
        self.assertEqual(result["cross_team_transfers"],1)
        self.assertEqual(result["matching_external_grants"],0)

    def test_pending_match_not_commit(self):
        result=audit(encode(fixture()[:4]),require_adoption=True)
        self.assertEqual(result["status"],"BLOCKED",result)
        self.assertEqual(result["matching_external_grants"],1)
        self.assertEqual(result["matching_consumed_grants"],0)

    def test_matched_no_call_not_return_evidence(self):
        rs=fixture();r=rs[-1]
        r["calls"][0]["sdk_returned"]=False
        r["claims_after"]=[]
        r["tasks"][1]["operation"]["members"][0]["status"]="paused"
        r["fleet"]["board"]["closing"]=[]
        r["advisory"]["tasks"][1]["active"]=0
        result=audit(encode(rs),require_adoption=True)
        self.assertEqual(result["status"],"BLOCKED",result)
        self.assertEqual(result["matching_consumed_grants"],1)

    def test_forged_grant_id_in_hint(self):
        self.bad(lambda r:r[2]["advisory"]["hint"].update(id=90))

    def test_wrong_epoch_hint(self):
        self.bad(lambda r:r[2]["advisory"]["hint"].update(expected_epoch=2))

    def test_wrong_actor_hint(self):
        self.bad(lambda r:r[2]["advisory"]["hint"].update(actor=41))

    def test_wrong_expiry_hint(self):
        self.bad(lambda r:r[2]["advisory"]["hint"].update(expires=30))

    def test_missing_real_hint(self):
        self.bad(lambda r:r[2]["advisory"].update(hint=None,alternatives=0))

    def test_false_early_hint(self):
        self.bad(lambda r:r[0]["advisory"].update(hint=hint(),alternatives=1))

    def test_wrong_assessment_order(self):
        self.bad(lambda r:r[2]["advisory"]["tasks"].reverse())

    def test_bool_not_integer(self):
        self.bad(lambda r:r[2]["advisory"]["tasks"][1].update(shortage=True))

    def test_wrong_fresh_or_active_counts(self):
        self.bad(lambda r:r[2]["advisory"]["tasks"][1].update(fresh_ready=1))
        self.bad(lambda r:r[0]["advisory"]["tasks"][0].update(active=0))

    def test_stale_report_frame(self):
        self.bad(lambda r:r[2]["advisory"].update(frame=8))

    def test_stale_lease_or_authority(self):
        self.bad(lambda r:r[2]["candidates"][0].update(granted=False))

    def test_donor_is_not_idle(self):
        rs=fixture()[:3];r=rs[-1]
        r["candidates"][0]["idle"]=False
        r["fleet"]["board"]["actors"][0]["order"]="other"
        abstain(r,"no_donor")
        res=audit(encode(rs),True)
        self.assertEqual(res["status"],"BLOCKED",res)

    def test_donor_move_unknown(self):
        rs=fixture()[:3];r=rs[-1]
        r["candidates"][0]["move_available"]=None
        abstain(r,"no_donor")
        self.assertEqual(audit(encode(rs),True)["status"],"BLOCKED")

    def test_donor_not_home(self):
        rs=fixture()[:3];r=rs[-1]
        r["candidates"][0]["pos"]=[5,2]
        r["fleet"]["board"]["actors"][0]["pos"]=[5,2]
        abstain(r,"no_donor")
        self.assertEqual(audit(encode(rs),True)["status"],"BLOCKED")

    def test_deadline_exclusive_and_two_future_samples(self):
        rs=fixture()[:3]
        for r in rs:
            r["tasks"][1]["operation"]["decision"]["launch_deadline"]=11
            r["advisory"]["tasks"][1]["launch_slack"]=11-r["frame"]
        abstain(rs[-1],"deadline")
        self.assertEqual(audit(encode(rs),True)["status"],"BLOCKED")
        for r in rs:
            r["tasks"][1]["operation"]["decision"]["launch_deadline"]=12
            r["advisory"]["tasks"][1]["launch_slack"]=12-r["frame"]
        rs[-1]["advisory"].update(hint=hint(expires=12),alternatives=1)
        rs[-1]["advisory"]["tasks"][1].update(reason="candidate",donor_options=1)
        self.assertEqual(audit(encode(rs),True)["status"],"PASS")

    def test_multi_shortage_abstention(self):
        rs=fixture()[:3]
        for r in rs:
            r["fleet"]["capacity"]=3;r["fleet"]["teams"][1]["max_members"]=2
            r["tasks"][1]["operation"]["decision"]["members"]=2
            r["allocations"][-1]["count"]=2
            r["rebalance"]["quotas_before"][1][1]=2;r["rebalance"]["quotas_after"][1][1]=2
            r["advisory"]["tasks"][1].update(shortage=2,reason="multi_shortage",donor_options=0)
        rs[-1]["advisory"].update(hint=None,alternatives=0)
        res=audit(encode(rs),True)
        self.assertEqual(res["status"],"BLOCKED",res)

    def test_home_contact_abstains(self):
        rs=fixture()[:3];r=rs[-1]
        set_contacts(r,[[200,[2,2]]])
        for a in r["advisory"]["tasks"]:a["home_contacts"]=1
        abstain(r,"home_contact")
        result=audit(encode(rs),True)
        self.assertEqual(result["status"],"BLOCKED",result)
        r["advisory"]["tasks"][1].update(reason="candidate",donor_options=1)
        r["advisory"].update(hint=hint(),alternatives=1)
        self.assertEqual(audit(encode(rs))["status"],"FAIL")

    def test_source_home_contact_blocks_donor(self):
        rs=fixture()[:3]
        for r in rs:r["tasks"][0]["operation"]["decision"]["home_radius"]=5
        r=rs[-1];set_contacts(r,[[200,[4.5,0]]])
        r["advisory"]["tasks"][0]["home_contacts"]=1
        abstain(r,"no_donor")
        self.assertEqual(audit(encode(rs),True)["status"],"BLOCKED")

    def test_contact_cap_abstains(self):
        rs=fixture()[:3];r=rs[-1]
        set_contacts(r,[[i,[100,100]] for i in range(200,328)],129)
        abstain(r,"contact_limit")
        res=audit(encode(rs),True)
        self.assertEqual(res["status"],"BLOCKED",res)
        self.assertEqual(res["truncated_contact_frames"],1)

    def test_contact_count_lies(self):
        self.bad(lambda r:r[2]["advisory"].update(observed_contacts=1))

    def test_contact_duplicate_or_friendly(self):
        self.bad(lambda r:set_contacts(r[2],[[200,[100,100]],[200,[100,100]]]))
        self.bad(lambda r:set_contacts(r[2],[[40,[100,100]]]))

    def test_contact_count_projection_mismatch(self):
        self.bad(lambda r:set_contacts(r[2],[[200,[2,2]]]))

    def test_return_review_is_only_signal(self):
        rs=fixture()[:1];r=rs[0]
        set_contacts(r,[[200,[20,0]],[201,[21,0]]])
        for a in r["advisory"]["tasks"]:a["objective_contacts"]=2
        r["advisory"]["tasks"][0]["review_return"]=True
        res=audit(encode(rs))
        self.assertEqual(res["status"],"PASS",res)
        self.assertEqual(res["return_review_frames"],1)
        self.assertEqual(r["tasks"][0]["operation"]["phase"],"advancing")

    def test_return_review_suppressed_when_home_has_contact(self):
        rs=fixture()[:1];r=rs[0]
        set_contacts(r,[[200,[20,0]],[201,[21,0]],[202,[1,0]]])
        for a in r["advisory"]["tasks"]:a.update(objective_contacts=2,home_contacts=1)
        r["advisory"]["tasks"][1]["reason"]="home_contact"
        res=audit(encode(rs))
        self.assertEqual(res["status"],"PASS",res)
        self.assertEqual(res["return_review_frames"],0)

    def test_rank_priority_first(self):
        rs=multi_target(priority=3,deadline=40,contacts=[[200,[20,0]]])
        res=audit(encode(rs),True)
        self.assertEqual(res["status"],"PASS",res)
        self.assertEqual(rs[-1]["advisory"]["hint"]["to"],11)

    def test_rank_deadline_then_contact(self):
        rs=multi_target(priority=2,deadline=50)
        rs[-1]["advisory"]["hint"]=hint(to=12,receiver=90)
        self.assertEqual(audit(encode(rs),True)["status"],"PASS")
        rs=multi_target(priority=2,contacts=[[200,[20,0]]])
        rs[-1]["advisory"]["hint"]=hint(to=12,receiver=90)
        self.assertEqual(audit(encode(rs),True)["status"],"PASS")
        rs[-1]["advisory"]["hint"]=hint()
        self.assertEqual(audit(encode(rs))["status"],"FAIL")

    def test_rank_stable_id_tie(self):
        rs=multi_target()
        self.assertEqual(audit(encode(rs),True)["status"],"PASS")
        rs[-1]["advisory"]["hint"]=hint(to=12,receiver=90)
        self.assertEqual(audit(encode(rs))["status"],"FAIL")

    def test_old_schema_rejects_advice(self):
        rs=fixture()
        for r in rs:r["schema"]=4
        self.assertEqual(old_audit(["SKYLYN_ADAPTIVE "+json.dumps(r) for r in rs])["status"],"FAIL")


if __name__=="__main__":unittest.main()
