"""Synthetic schema 6 fixtures and independent assertions, not Rust/SC2."""
import copy
import json
import unittest
from feedback_evidence import PREFIX,audit,Stabilizer
from advisory_evidence import audit as advisory_audit
from test_advisory_evidence import fixture as raw_fixture,unapproved as raw_unapproved,advice,assessment,hint,set_contacts,abstain,multi_target
from test_adaptive_evidence import convert
from test_handoff_evidence import fixture as handoff_fixture,pending,transfer,grant,quiet,ext,t
from test_portfolio_evidence import row,candidate,alloc
from fleet_evidence import reservation
from test_fleet_evidence import task as fleet_task,fact,fcall


def tracked(status,ended=None,first_return=None,first_effect=None,*,phase="waiting",n=0,no=0,records=0,terminal=None):
    return {"grant":90,"actor":40,"from":10,"to":11,"advice_frame":10,"issued_frame":10,
            "status":status,"ended_frame":ended,"first_return":first_return,"returned_calls":n,
            "no_calls":no,"effect_records":records,"first_effect":first_effect,
            "first_terminal_effect":terminal,"target_phase":phase}


def trend(tid,*,short=None,home=0,obj=0,cooldown=0,review=0):
    return {"task":tid,"shortage_delta":short,"home_delta":home,"objective_delta":obj,
            "rising_contact":obj is not None and obj>0,"cooldown_samples":cooldown,
            "return_review_streak":review,"review_return":review>=2}


def annotate(r,previous,*,mode="abstain",preferred=None,published=None,pending_hint=None,count=0,
             available=0,tracked_records=(),trends=None):
    # Default for the static, complete-contact fixtures. Nonzero temporal
    # deltas and incomplete/gap boundaries in tests are asserted explicitly.
    frame=r["frame"];prev=previous["frame"] if previous else None
    continuous=prev is not None and 0<frame-prev<=4
    if trends is None:
        old={t["task"]:t for t in previous["advisory"]["tasks"]} if continuous else {}
        trends=[]
        for a in r["advisory"]["tasks"]:
            before=old.get(a["task"])
            short=(a["shortage"]-before["shortage"] if before and
                   before["reason"]!="not_waiting" and a["reason"]!="not_waiting" else None)
            known=continuous and previous["advisory"]["contacts_complete"] and r["advisory"]["contacts_complete"]
            home=a["home_contacts"]-before["home_contacts"] if known and before else None
            obj=a["objective_contacts"]-before["objective_contacts"] if known and before else None
            trends.append(trend(a["task"],short=short,home=home,obj=obj))
    r["schema"]=6
    r["feedback"]={"frame":frame,"tick":r["seq"],"previous_frame":prev,"continuous":continuous,"trends":trends,
                   "available":available,"preferred":preferred,"pending":pending_hint,"pending_count":count,
                   "mode":mode,"hint":published,"tracked":list(tracked_records)}
    return r


def rec(status="pending",ended=None,q=None):
    r=grant(status,ended,q,expires=18);r["issued_frame"]=10
    return r


def fixture():
    rs=handoff_fixture()[:3]
    p=pending(4,10,grant());p["handoffs"]=[];rs.append(p)
    rs.append(pending(5,11,rec(q=quiet(11,1))))
    rs.append(transfer(6,12,rec("consumed",12,quiet(12,2))))
    last=ext(row(7,13,[candidate(40,"assigned",11,pos=(5,2))],[],[[40,10]],[[40,10]],[],
                 [t(10,7,13,"finished",status="released",launch=7,finish=9),
                  t(11,7,13,"advancing",status="active",launch=12)],[[40,11]],[[40,11]]),
             [[40,11,2]],[[40,11,2]],[rec("consumed",12,quiet(12,2))],
             [{"task":11,"actor":40,"admitted_frame":12,"action":"move","effect":"arrived","attribution":"UNCONFIRMED"}])
    rs.append(last);convert(rs)
    for i,r in enumerate(rs):
        frame=r["frame"]
        a=assessment(frame,10,70,active=int(i<2))
        b=(assessment(frame,11,80,shortage=1,reason="no_donor") if i<2 else
           assessment(frame,11,80,shortage=1,reason="candidate",n=1) if i in (2,3) else
           assessment(frame,11,80,shortage=1,reason="transfer_busy") if i==4 else
           assessment(frame,11,80,active=1))
        chosen=hint(expires=frame+8) if i in (2,3) else None
        advice(r,[a,b],chosen,int(chosen is not None))
        previous=rs[i-1] if i else None
        if i==2:annotate(r,previous,mode="confirming",preferred=chosen,pending_hint=chosen,count=1,available=1)
        elif i==3:annotate(r,previous,mode="confirmed",preferred=chosen,published=chosen,available=1)
        elif i==4:annotate(r,previous,tracked_records=[tracked("pending")])
        elif i==5:annotate(r,previous,tracked_records=[tracked("consumed",12,12,phase="advancing",n=1)])
        elif i==6:
            e={"observed_frame":13,"admitted_frame":12,"kind":"arrived"}
            annotate(r,previous,tracked_records=[tracked("consumed",12,12,e,phase="advancing",n=1,records=1,terminal=e)])
        else:annotate(r,previous)
    return rs


def next_waiting(prev,frame):
    r=copy.deepcopy(prev);r["seq"]+=1;r["frame"]=frame
    r["fleet"]["board"]["frame"]=frame
    r["combat_effects"]=[];r["calls"]=[]
    for t in r["tasks"]:
        t["graph"]["tick"]=r["seq"];t["graph"]["frame"]=frame
    a=r["advisory"];a["frame"]=frame
    for t in a["tasks"]:t["launch_slack"]=max(0,60-frame)
    if a["hint"] is not None:a["hint"]["expires"]=frame+8
    r.pop("feedback",None)
    return r


def unapproved():
    rs=raw_unapproved()
    rs.append(next_waiting(rs[-1],12));rs.append(next_waiting(rs[-1],13))
    for i,r in enumerate(rs):
        h=r["advisory"]["hint"];p=rs[i-1] if i else None
        if i==2:annotate(r,p,mode="confirming",preferred=h,pending_hint=h,count=1,available=1)
        elif i>=3:annotate(r,p,mode="confirmed" if i==3 else "retain",preferred=h,published=h,available=1)
        else:annotate(r,p)
    return rs


def raw_only_approval():
    rs=raw_fixture()
    for i,r in enumerate(rs):
        h=r["advisory"]["hint"];p=rs[i-1] if i else None
        if h:annotate(r,p,mode="confirming",preferred=h,pending_hint=h,count=1,available=1)
        else:annotate(r,p)
    return rs


def cancelled():
    rs=fixture()[:5]
    r=next_waiting(rs[-1],12)
    r["handoffs"]=[rec("cancelled",11,quiet(11,1))]
    r["advisory"]["tasks"][1]["reason"]="no_donor"
    annotate(r,rs[-1],tracked_records=[tracked("cancelled",11)])
    r["feedback"]["trends"][1]["cooldown_samples"]=2
    rs.append(r)
    for frame,cool in [(13,1),(14,0)]:
        r=next_waiting(rs[-1],frame)
        annotate(r,rs[-1],tracked_records=[tracked("cancelled",11)])
        r["feedback"]["trends"][1]["cooldown_samples"]=cool
        rs.append(r)
    return rs


def cooldown_alternative():
    # Two independently settled donor Teams; the first grant is cancelled.
    # The unspent alternate remains raw-eligible but feedback suppresses it
    # for two accepted reports, then requires a fresh two-report streak.
    rs=cancelled()
    rs.append(next_waiting(rs[-1],15))
    for i,r in enumerate(rs):
        frame=r["frame"];active=frame in (7,8)
        position=[2,2] if frame==7 else [2,5] if frame==8 else [1,3.75]
        c=candidate(41,"assigned",12,pos=position) if frame==8 else candidate(41,pos=position)
        r["candidates"].append(c)
        phase="waiting" if frame==7 else "returning" if frame==8 else "finished"
        t12=fleet_task(12,90,r["seq"],frame,phase,"advancing" if frame==7 else phase,
                       [(41,"active" if active else "released")],7)
        t12["operation"]["decision"]["objective"]=[0,20]
        t12["operation"]["finished_frame"]=None if active else 9
        t12["navigation"]["sites"] += [[2,5],[1,3.75]]
        r["tasks"].append(t12)
        if frame==7:
            r["pool"].append(41)
            r["allocations"].append(alloc(12,3,1,[41],[41],[41],"assigned"))
        r["consumed_after"].append([41,12])
        r["leases_after"].append([41,12,1])
        if frame>7:
            r["consumed_before"].append([41,12]);r["leases_before"].append([41,12,1])
        if active:
            r["claims_before_dispatch"].append([41,12]);r["claims_after"].append([41,12])
            endpoint=[2,5] if frame==7 else [1,3.75]
            call=fcall(41,12,90,frame,endpoint)
            if frame==8:call["phase"]="returning"
            r["calls"].append(call)
            r["fleet"]["board"]["closing"].append(reservation(41,endpoint,"returned"))
        if frame in (8,9):
            r["combat_effects"].append({"task":12,"actor":41,"admitted_frame":frame-1,"action":"move",
                                        "effect":"arrived","attribution":"UNCONFIRMED"})
        r["fleet"]["capacity"]=3;r["fleet"]["teams"][1]["priority"]=3
        r["fleet"]["teams"].append({"id":90,"parent":6,"priority":2,"max_members":1})
        r["fleet"]["members_after"].append([41,90])
        if frame==7:r["fleet"]["enrollments"].append([41,90])
        else:r["fleet"]["members_before"].append([41,90])
        r["fleet"]["board"]["actors"].append(fact(41,pos=position))
        r["rebalance"]["quotas_before"].append([90,1]);r["rebalance"]["quotas_after"].append([90,1])
        a=r["advisory"];a["tasks"].append(assessment(frame,12,90,active=int(active)))
        h=a["hint"]
        if frame in (9,10):
            a["tasks"][1]["donor_options"]=2;a["alternatives"]=2
        if frame>=12:
            h=hint(expires=frame+8);h.update(actor=41,from_=12,from_team=90)
            h["from"]=h.pop("from_")
            a["hint"]=h;a["alternatives"]=1;a["tasks"][1].update(reason="candidate",donor_options=1)
        previous=rs[i-1] if i else None
        if frame==9:annotate(r,previous,mode="confirming",preferred=h,pending_hint=h,count=1,available=2)
        elif frame==10:annotate(r,previous,mode="confirmed",preferred=h,published=h,available=2)
        elif frame==11:annotate(r,previous,tracked_records=[tracked("pending")])
        elif frame in (12,13):
            annotate(r,previous,tracked_records=[tracked("cancelled",11)])
            r["feedback"]["trends"][1]["cooldown_samples"]=14-frame
        elif frame==14:
            annotate(r,previous,mode="confirming",preferred=h,pending_hint=h,count=1,available=1,tracked_records=[tracked("cancelled",11)])
        elif frame==15:
            annotate(r,previous,mode="confirmed",preferred=h,published=h,available=1,tracked_records=[tracked("cancelled",11)])
        else:annotate(r,previous)
    return rs


def rising():
    rs=unapproved()[:4]
    r=next_waiting(rs[-1],11);set_contacts(r,[[200,[20,0]]])
    for a in r["advisory"]["tasks"]:a["objective_contacts"]=1
    annotate(r,rs[-1]);rs.append(r) # immediate withdrawal despite raw hint
    for frame,mode in [(12,"confirming"),(13,"confirmed")]:
        r=next_waiting(rs[-1],frame);h=r["advisory"]["hint"]
        annotate(r,rs[-1],mode=mode,preferred=h,published=h if mode=="confirmed" else None,
                 pending_hint=h if mode=="confirming" else None,count=int(mode=="confirming"),available=1)
        rs.append(r)
    return rs


def switching(oscillate=False):
    rs=multi_target()
    contacts=[[200,[20,0]],[201,[0,20]],[202,[0,21]]]
    for i,r in enumerate(rs):
        set_contacts(r,contacts)
        for a in r["advisory"]["tasks"]:a["objective_contacts"]=2 if a["task"]==12 else 1
        h=r["advisory"]["hint"]
        annotate(r,rs[i-1] if i else None,mode="confirming" if i==2 else "abstain",
                 preferred=h,pending_hint=h,count=int(i==2),available=2 if i==2 else 0)
    r=next_waiting(rs[-1],10);h=r["advisory"]["hint"]
    annotate(r,rs[-1],mode="confirmed",preferred=h,published=h,available=2);rs.append(r)
    r=next_waiting(rs[-1],11);set_contacts(r,contacts[:1]);r["advisory"]["tasks"][2]["objective_contacts"]=0
    h=hint(to=12,receiver=90,expires=19);r["advisory"]["hint"]=h
    annotate(r,rs[-1],mode="hold_incumbent",preferred=h,published=hint(expires=19),pending_hint=h,count=1,available=2)
    rs.append(r)
    r=next_waiting(rs[-1],12)
    if oscillate:
        set_contacts(r,contacts);r["advisory"]["tasks"][2]["objective_contacts"]=2
        h=hint(expires=20);r["advisory"]["hint"]=h
        annotate(r,rs[-1],mode="retain",preferred=h,published=h,available=1)
    else:
        h=r["advisory"]["hint"];annotate(r,rs[-1],mode="switched",preferred=h,published=h,available=2)
    rs.append(r)
    return rs


def encode(rows):
    return [PREFIX+json.dumps(r) for r in rows]


class FeedbackTests(unittest.TestCase):
    def bad(self,change):
        rs=fixture();change(rs);r=audit(encode(rs));self.assertEqual(r["status"],"FAIL",r)

    def test_matched_publication_return_and_terminal_effect(self):
        r=audit(encode(fixture()),require_feedback=True)
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["stable_matching_terminal_effects"],1)
        self.assertEqual(r["stable_matching_returned"],1)
        self.assertEqual(r["stable_hint_frames"],1)

    def test_return_without_observed_effect_gate_blocked(self):
        r=audit(encode(fixture()[:-1]),require_feedback=True)
        self.assertEqual(r["status"],"BLOCKED",r)
        self.assertEqual(r["stable_matching_returned"],1)

    def test_moved_closer_not_terminal(self):
        rs=fixture();r=rs[-1]
        r["combat_effects"][0]["effect"]="moved_closer"
        t=r["feedback"]["tracked"][0]
        t["first_effect"]["kind"]="moved_closer"
        t["first_terminal_effect"]=None
        result=audit(encode(rs),require_feedback=True)
        self.assertEqual(result["status"],"BLOCKED",result)

    def test_unapproved_matched_observations(self):
        a=fixture();b=unapproved()
        # Current logical decisions are identical until explicit approval;
        # observations diverge only after the actual synthetic target Move.
        self.assertEqual([r["candidates"] for r in a[:6]],[r["candidates"] for r in b[:6]])
        self.assertEqual([[t["operation"]["decision"] for t in r["tasks"]] for r in a],
                         [[t["operation"]["decision"] for t in r["tasks"]] for r in b])
        result=audit(encode(b),require_feedback=True)
        self.assertEqual(result["status"],"BLOCKED",result)
        self.assertEqual(result["stable_matching_grants"],0)
        self.assertEqual(result["stable_hint_frames"],4)

    def test_raw_hint_approval_is_legal_but_not_stable_match(self):
        res=audit(encode(raw_only_approval()),require_feedback=True)
        self.assertEqual(res["status"],"BLOCKED",res)
        self.assertEqual(res["raw_matching_external_grants"],1)
        self.assertEqual(res["stable_matching_grants"],0)

    def test_single_raw_sample_not_published(self):
        r=audit(encode(fixture()[:3]),require_stable=True)
        self.assertEqual(r["status"],"BLOCKED",r)

    def test_two_samples_publish_fresh_expiry(self):
        rs=unapproved()[:4]
        r=audit(encode(rs),require_stable=True)
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(rs[-1]["feedback"]["hint"]["expires"],18)

    def test_hysteresis_switch_and_oscillation(self):
        r=audit(encode(switching()),require_stable=True)
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["hold_incumbent_frames"],1)
        self.assertEqual(r["stable_adjacent_switches"],1)
        r=audit(encode(switching(True)),require_stable=True)
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["raw_adjacent_switches"],2)
        self.assertEqual(r["stable_adjacent_switches"],0)

    def test_rising_contact_withdraws_then_reconfirms(self):
        r=audit(encode(rising()),require_stable=True)
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["rising_contact_frames"],1)
        self.assertEqual(rising()[4]["feedback"]["hint"],None)

    def test_failed_grant_cooldown_counts_exactly_two_reports(self):
        rs=cancelled()
        r=audit(encode(rs),require_feedback=True)
        self.assertEqual(r["status"],"BLOCKED",r)
        self.assertEqual(r["cooldown_frames"],2)
        self.assertEqual([x["feedback"]["trends"][1]["cooldown_samples"] for x in rs[-3:]],[2,1,0])

    def test_cooldown_really_defers_unspent_alternative(self):
        rs=cooldown_alternative()
        result=audit(encode(rs),require_stable=True)
        self.assertEqual(result["status"],"PASS",result)
        for r in rs[-4:-2]:
            self.assertEqual(r["advisory"]["hint"]["actor"],41)
            self.assertIsNone(r["feedback"]["hint"])
            self.assertEqual(r["feedback"]["available"],0)
        self.assertEqual(rs[-1]["feedback"]["hint"]["actor"],41)
        self.assertEqual(result["cooldown_frames"],2)

    def test_gap_resets_incumbent_and_pending(self):
        rs=unapproved()[:4]
        r=next_waiting(rs[-1],15);h=r["advisory"]["hint"]
        annotate(r,rs[-1],mode="confirming",preferred=h,pending_hint=h,count=1,available=1);rs.append(r)
        r=next_waiting(rs[-1],16);h=r["advisory"]["hint"]
        annotate(r,rs[-1],mode="confirmed",preferred=h,published=h,available=1);rs.append(r)
        result=audit(encode(rs),True)
        self.assertEqual(result["status"],"PASS",result)
        self.assertIsNone(rs[-2]["feedback"]["trends"][1]["objective_delta"])

    def test_incomplete_projection_resets_and_no_delta(self):
        rs=unapproved()[:4]
        r=next_waiting(rs[-1],11);set_contacts(r,[[i,[100,100]] for i in range(200,328)],129);abstain(r,"contact_limit")
        annotate(r,rs[-1]);rs.append(r)
        r=next_waiting(rs[-1],12);set_contacts(r,[]);h=hint(expires=20)
        r["advisory"]["tasks"][1].update(reason="candidate",donor_options=1)
        r["advisory"].update(hint=h,alternatives=1)
        annotate(r,rs[-1],mode="confirming",preferred=h,pending_hint=h,count=1,available=1);rs.append(r)
        res=audit(encode(rs),True);self.assertEqual(res["status"],"PASS",res)
        self.assertIsNone(rs[-1]["feedback"]["trends"][1]["objective_delta"])

    def test_no_call_lifecycle_blocks_feedback(self):
        rs=fixture()[:-1];r=rs[-1]
        r["calls"][0]["sdk_returned"]=False;r["claims_after"]=[]
        r["tasks"][1]["operation"]["members"][0]["status"]="paused"
        r["fleet"]["board"]["closing"]=[];r["advisory"]["tasks"][1]["active"]=0
        r["feedback"]["tracked"]=[tracked("consumed",12,phase="advancing",no=1)]
        res=audit(encode(rs),require_feedback=True)
        self.assertEqual(res["status"],"BLOCKED",res)
        self.assertEqual(res["stable_matching_consumed"],1)

    def test_forged_confirm_count(self):
        self.bad(lambda r:r[2]["feedback"].update(pending_count=2))

    def test_premature_publication(self):
        self.bad(lambda r:r[2]["feedback"].update(hint=hint(),mode="confirmed"))

    def test_expired_old_hint(self):
        self.bad(lambda r:r[3]["feedback"]["hint"].update(expires=17))

    def test_forged_previous_frame(self):
        self.bad(lambda r:r[3]["feedback"].update(previous_frame=8))

    def test_forged_tick(self):
        self.bad(lambda r:r[3]["feedback"].update(tick=5))

    def test_false_continuity(self):
        self.bad(lambda r:r[3]["feedback"].update(continuous=False))

    def test_forged_contact_delta(self):
        self.bad(lambda r:r[3]["feedback"]["trends"][1].update(objective_delta=1))

    def test_forged_shortage_delta(self):
        self.bad(lambda r:r[3]["feedback"]["trends"][1].update(shortage_delta=-1))

    def test_invented_cooldown(self):
        self.bad(lambda r:r[3]["feedback"]["trends"][1].update(cooldown_samples=2))

    def test_forged_approval_frame(self):
        self.bad(lambda r:r[4]["feedback"]["tracked"][0].update(advice_frame=9))

    def test_forged_tracker_or_missing_record(self):
        self.bad(lambda r:r[4]["feedback"].update(tracked=[]))
        self.bad(lambda r:r[4]["feedback"]["tracked"].append(tracked("pending")))

    def test_no_native_effect_invention(self):
        self.bad(lambda r:r[-2]["feedback"]["tracked"][0].update(first_effect={"observed_frame":12,"admitted_frame":12,"kind":"arrived"}))

    def test_forged_effect_scope(self):
        self.bad(lambda r:r[-1]["feedback"]["tracked"][0]["first_terminal_effect"].update(admitted_frame=7))

    def test_missing_effect_record(self):
        self.bad(lambda r:r[-1]["feedback"]["tracked"][0].update(effect_records=0))

    def test_forged_call_counter(self):
        self.bad(lambda r:r[-1]["feedback"]["tracked"][0].update(returned_calls=2))

    def test_return_signal_needs_two_consecutive_reports(self):
        rs=raw_fixture()[:1];r=rs[0];set_contacts(r,[[200,[20,0]],[201,[21,0]]])
        for a in r["advisory"]["tasks"]:a["objective_contacts"]=2
        r["advisory"]["tasks"][0]["review_return"]=True
        annotate(r,None);r["feedback"]["trends"][0]["return_review_streak"]=1
        q=next_waiting(r,8);q["candidates"]=[candidate(40,"assigned",10)]
        q["pool"]=[];q["consumed_before"]=[[40,10]];q["allocations"]=[alloc(11,2,1,[],[],[],"insufficient")]
        q["tasks"][0]["phase_before"]="advancing";q["calls"]=[]
        q["leases_before"]=[[40,10,1]]
        q["fleet"]["members_before"]=[[40,70]];q["fleet"]["enrollments"]=[]
        opening=[reservation(40,[5,2],"pending")]
        q["fleet"]["board"]["opening"]=opening;q["fleet"]["board"]["closing"]=opening
        annotate(q,r);q["feedback"]["trends"][0].update(return_review_streak=2,review_return=True);rs.append(q)
        result=audit(encode(rs));self.assertEqual(result["status"],"PASS",result)
        self.assertEqual(result["stable_return_review_frames"],1)
        self.assertEqual(q["tasks"][0]["operation"]["phase"],"advancing")

    def test_stable_review_cannot_be_minted(self):
        self.bad(lambda r:r[0]["feedback"]["trends"][0].update(return_review_streak=2,review_return=True))

    def test_old_schema_cannot_consume_feedback(self):
        rs=fixture()
        for r in rs:r["schema"]=5
        self.assertEqual(advisory_audit(["SKYLYN_ADVISORY "+json.dumps(r) for r in rs])["status"],"FAIL")

    def test_stabilizer_drops_invalid_option(self):
        s=Stabilizer();a=hint();b=hint(to=12,receiver=90)
        self.assertEqual(s.select(False,[a]),"confirming");self.assertEqual(s.select(True,[a]),"confirmed")
        self.assertEqual(s.select(True,[b]),"confirming")
        self.assertIsNone(s.published)

if __name__=="__main__": unittest.main()
