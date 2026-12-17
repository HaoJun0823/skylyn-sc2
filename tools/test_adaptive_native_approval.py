"""Synthetic native-shaped adaptive records. No SDK or human approval claimed."""
import copy
import json
import tempfile
import unittest
from pathlib import Path
from native_fleet_evidence import PREFIX,CORE,SCOPES,audit
from fleet_approval import parse,encode as request_bytes,from_hint,approve,confirmation
from test_evaluation_evidence import evaluate,fixture,unapproved,no_call,progress_only,cancelled,raw_only_approval
from test_native_fleet_evidence import encode as lines

RUN="1234567890abcdef1234567890abcdef"
OTHER="00000000000000000000000000000000"
COORDS=[[20,1],[20,2]]

def core_rows(rows):
    rows=copy.deepcopy(rows)
    for r in rows:
        for i,t in enumerate(r["tasks"]):t["operation"]["decision"]["objective"]=COORDS[i]
    return evaluate(rows)

def fixtures(rows=None,decision="issued",include_end=True,offer_frame=10,run=RUN):
    rows=core_rows(fixture() if rows is None else rows)
    records=[(PREFIX,dict(schema=1,type="start",frame=6,mode="adaptive_external_approval",scopes=SCOPES,run=run))]
    for i,r in enumerate(rows,1):
        records.append((CORE,r))
        records.append((PREFIX,dict(schema=1,type="step",frame=r["frame"],seq=i,callback=i,
                    ready=[c["tag"] for c in r["candidates"] if c["pos"] is not None],
                    action_errors=0,attempts=[dict(team=c["fleet_team"],task=c["task"],actor=c["actor"],
                        epoch=c["task_epoch"],frame=c["frame"],gate_admitted=True,sdk_returned=c["sdk_returned"]) for c in r["calls"]])))
        if r["frame"]==offer_frame and decision is not None:
            request=from_hint(run,r["frame"],r["feedback"]["hint"])
            records.append((PREFIX,dict(schema=1,type="offer",request=request)))
            received=(request if decision in ("issued","core_rejected") else
                      {**request,"run":OTHER} if decision=="mismatch" else None)
            records.append((PREFIX,dict(schema=1,type="approval",frame=r["frame"],status=decision,received=received)))
    if include_end:records.append((PREFIX,dict(schema=1,type="end",callbacks=len(rows),accepted=len(rows))))
    return copy.deepcopy(records)

def record(rs,kind):
    return next(x for p,x in rs if p==PREFIX and x["type"]==kind)

def row_at(rs,frame):
    return next(x for p,x in rs if p==CORE and x["frame"]==frame)

def step_at(rs,frame):
    return next(x for p,x in rs if p==PREFIX and x["type"]=="step" and x["frame"]==frame)

class AdaptiveEvidenceTests(unittest.TestCase):
    def check(self,rs,expected):
        r=audit(lines(rs),COORDS,RUN)
        self.assertEqual(r["status"],expected,r)
        return r
    def bad(self,change,rows=None):
        rs=fixtures() if rows is None else rows
        change(rs);self.check(rs,"FAIL")
    def test_full_matched_epoch2_lifecycle(self):
        r=self.check(fixtures(),"PASS")
        self.assertEqual(r["offers"],1);self.assertEqual(r["approval_outcomes"],{"issued":1})
        self.assertEqual(r["epoch2_returned_calls"],1);self.assertEqual(r["epoch2_positive_terminal_effects"],1)
        self.assertEqual(r["core"]["final_quotas"],{70:0,80:2})
    def test_timeout_without_grant(self):
        r=self.check(fixtures(unapproved(),"timeout"),"BLOCKED")
        self.assertFalse(r["issued"]);self.assertEqual(r["approval_outcomes"],{"timeout":1})
    def test_mismatching_request_without_grant(self):
        self.check(fixtures(unapproved(),"mismatch"),"BLOCKED")
    def test_core_rejected_without_grant(self):
        self.check(fixtures(unapproved(),"core_rejected"),"BLOCKED")
    def test_malformed_without_grant(self):
        self.check(fixtures(unapproved(),"malformed"),"BLOCKED")
    def test_unreadable_without_grant(self):
        self.check(fixtures(unapproved(),"unreadable"),"BLOCKED")
    def test_failed_offer_without_grant(self):
        self.check(fixtures(unapproved(),"offer_io_failed"),"BLOCKED")
    def test_no_offer_no_transfer(self):
        self.check(fixtures(unapproved(),None),"BLOCKED")
    def test_issued_at_end_not_observed(self):
        r=self.check(fixtures(fixture()[:4]),"BLOCKED")
        self.assertTrue(r["issued"]);self.assertFalse(r["grant_observed"])
    def test_pending_approval(self):
        self.check(fixtures(fixture()[:5]),"BLOCKED")
    def test_return_without_terminal_effect(self):
        self.check(fixtures(fixture()[:6]),"BLOCKED")
    def test_no_call_after_commit(self):
        self.check(fixtures(no_call()),"BLOCKED")
    def test_moved_closer_only(self):
        self.check(fixtures(progress_only()),"BLOCKED")
    def test_cancellation_after_approval(self):
        self.check(fixtures(cancelled()),"BLOCKED")
    def test_no_end_blocks(self):
        self.check(fixtures(include_end=False),"BLOCKED")
    def test_wrong_run_id(self):
        self.bad(lambda r:record(r,"start").update(run=OTHER))
    def test_no_approval_mode_rejects_adaptive(self):
        self.assertEqual(audit(lines(fixtures()),COORDS)["status"],"FAIL")
    def test_forged_offer_actor(self):
        self.bad(lambda r:record(r,"offer")["request"].update(actor=41))
    def test_forged_offer_expiry(self):
        self.bad(lambda r:record(r,"offer")["request"].update(expires=19))
    def test_forged_offer_run(self):
        self.bad(lambda r:record(r,"offer")["request"].update(run=OTHER))
    def test_wrong_grant_id(self):
        self.bad(lambda r:record(r,"offer")["request"].update(id=91))
    def test_forged_raw_offer(self):
        def change(rs):
            start=next(i for i,(p,x) in enumerate(rs) if p==PREFIX and x.get("type")=="offer")
            offer=rs.pop(start);approval=rs.pop(start)
            raw=row_at(rs,9)
            req=from_hint(RUN,9,raw["advisory"]["hint"])
            offer[1]["request"]=req;approval[1].update(frame=9,received=req)
            pos=next(i for i,(p,x) in enumerate(rs) if p==PREFIX and x.get("type")=="step" and x["frame"]==9)
            rs[pos+1:pos+1]=[offer,approval]
        self.bad(change)
    def test_without_offer(self):
        self.bad(lambda r:r.remove(next(x for x in r if x[0]==PREFIX and x[1]["type"]=="offer")))
    def test_without_approval_receipt(self):
        self.bad(lambda r:r.remove(next(x for x in r if x[0]==PREFIX and x[1]["type"]=="approval")))
    def test_unapproved_core_grant(self):
        self.check(fixtures(fixture(),None),"FAIL")
    def test_issued_without_next_grant(self):
        self.check(fixtures(unapproved()),"FAIL")
    def test_mismatch_cannot_be_issued(self):
        self.bad(lambda r:record(r,"approval").update(received={**record(r,"offer")["request"],"actor":41}))
    def test_timeout_cannot_have_received_request(self):
        self.bad(lambda r:record(r,"approval").update(status="timeout"))
    def test_exact_request_cannot_be_mismatch(self):
        self.bad(lambda r:record(r,"approval").update(status="mismatch"))
    def test_forged_grant_expiry(self):
        self.bad(lambda r:row_at(r,11)["handoffs"][0].update(expires=19))
    def test_forged_grant_issue_boundary(self):
        self.bad(lambda r:row_at(r,11)["handoffs"][0].update(issued_frame=9))
    def test_forged_epoch2(self):
        self.bad(lambda r:step_at(r,12)["attempts"][0].update(epoch=1))
    def test_forged_epoch2_core(self):
        def change(rs):
            row_at(rs,12)["calls"][0]["task_epoch"]=1;step_at(rs,12)["attempts"][0]["epoch"]=1
        self.bad(change)
    def test_raw_approval_legal_in_core_not_in_pilot(self):
        self.check(fixtures(raw_only_approval(),None),"FAIL")
    def test_bool_not_int(self):
        self.bad(lambda r:record(r,"approval")["received"].update(min_new_samples=True))
    def test_duplicate_offer_same_frame(self):
        def change(rs):
            i=next(i for i,(p,x) in enumerate(rs) if p==PREFIX and x["type"]=="approval")
            rs[i+1:i+1]=[copy.deepcopy(rs[i-1]),copy.deepcopy(rs[i])]
        self.bad(change)
    def test_offer_count_cap(self):
        from test_feedback_evidence import next_waiting,annotate
        rows=unapproved()
        extra=next_waiting(rows[-1],rows[-1]["frame"]+1)
        h=extra["advisory"]["hint"]
        annotate(extra,rows[-1],mode="retain",preferred=h,published=h,available=1)
        rows.append(extra)
        rs=fixtures(rows,None)
        def add_offers(records):
            out=[];last=None
            for p,x in records:
                out.append((p,x))
                if p==CORE:last=x
                if p==PREFIX and x["type"]=="step" and last["feedback"]["hint"] is not None:
                    req=from_hint(RUN,last["frame"],last["feedback"]["hint"])
                    out.extend([(PREFIX,dict(schema=1,type="offer",request=req)),
                                (PREFIX,dict(schema=1,type="approval",frame=last["frame"],status="timeout",received=None))])
            return out
        self.check(add_offers(fixtures(rows[:-1],None)),"BLOCKED")
        self.check(add_offers(rs),"FAIL")
    def test_serializer_pairing(self):
        from approval_fixture_check import check,PREFIX as FP
        req=from_hint(RUN,10,fixture()[3]["feedback"]["hint"])
        raw=[request_bytes(req).decode("ascii"),FP+json.dumps(req)]
        self.assertEqual(check(raw)["status"],"PASS")
        self.assertEqual(check(raw[:1])["status"],"FAIL")
        self.assertEqual(check([raw[0],FP+json.dumps({**req,"actor":41})])["status"],"FAIL")
    def test_approval_after_rejected_callback_fails(self):
        def change(rs):
            i=next(i for i,(p,x) in enumerate(rs) if p==PREFIX and x["type"]=="offer")
            rs.insert(i,(PREFIX,dict(schema=1,type="rejected",frame=10,callback=5,seq=4,attempt_count=0)))
        self.bad(change)

class ApprovalFileTests(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.addCleanup(self.tmp.cleanup)
        self.dir=Path(self.tmp.name)
        h=fixture()[3]["feedback"]["hint"];self.request=from_hint(RUN,10,h)
        self.path=self.dir/"offer-10.txt";self.path.write_bytes(request_bytes(self.request))
    def test_roundtrip_and_explicit_creation(self):
        self.assertEqual(parse(self.path.read_bytes()),self.request)
        p=approve(self.path,confirmation(self.request))
        self.assertEqual(p.name,"approval-10.txt");self.assertEqual(parse(p.read_bytes()),self.request)
    def test_wrong_confirmation_no_file(self):
        with self.assertRaises(ValueError):approve(self.path,OTHER+":10:40")
        self.assertFalse((self.dir/"approval-10.txt").exists())
    def test_duplicate_does_not_replace(self):
        p=approve(self.path,confirmation(self.request));before=p.read_bytes()
        with self.assertRaises(FileExistsError):approve(self.path,confirmation(self.request))
        self.assertEqual(p.read_bytes(),before)
        self.assertFalse(list(self.dir.glob(".approval-*")))
    def test_invalid_bytes(self):
        for b in (b"x"*513,b"\xff",self.path.read_bytes()+b" extra",
                self.path.read_bytes().replace(b" 90 ",b" 090 "),self.path.read_bytes().replace(b" 90 ",b" +90 "),
                self.path.read_bytes().replace(b" 90 ",b" 18446744073709551616 "),
                self.path.read_bytes().replace(b" 90 ",b"\x1c90 ")):
            with self.assertRaises(ValueError):parse(b)
    def test_wrong_offer_filename(self):
        p=self.dir/"offer-11.txt";p.write_bytes(self.path.read_bytes())
        with self.assertRaises(ValueError):approve(p,confirmation(self.request))
    def test_symlink_offer_rejected(self):
        p=self.dir/"offer-link.txt";p.symlink_to(self.path)
        with self.assertRaises(ValueError):approve(p,confirmation(self.request))
    def test_no_overwrite_existing_approval(self):
        p=self.dir/"approval-10.txt";p.write_bytes(b"old")
        with self.assertRaises(FileExistsError):approve(self.path,confirmation(self.request))
        self.assertEqual(p.read_bytes(),b"old")

if __name__=="__main__":unittest.main()
