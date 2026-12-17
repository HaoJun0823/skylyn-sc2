"""Synthetic schema-2 rows; intentionally distinct from Rust fixture execution."""
import copy
import json
import unittest
from handoff_evidence import PREFIX, audit
from test_portfolio_evidence import row, make_task, candidate, alloc, call


def t(task, seq, frame, pre, post=None, status=None, launch=None, finish=None, count=1):
    roster = [(40, status)] if status else []
    r = make_task(task, task-9, count, seq, frame, pre, post or pre, roster, launch)
    r["operation"]["finished_frame"] = finish
    return r


def epochcall(task, frame, epoch, phase="advancing", returned=True):
    c = call(40, task, frame, returned)
    c.update(task_epoch=epoch, phase=phase)
    return c


def effect(frame, result="arrived"):
    return {"task":10,"actor":40,"admitted_frame":frame,"action":"move","effect":result,"attribution":"UNCONFIRMED"}


def grant(status="pending", ended=None, quiet=None, expires=30):
    return {"id":90,"actor":40,"from":10,"to":11,"expected_epoch":1,"expires":expires,
            "issued_frame":9,"status":status,"ended_frame":ended,"quiet":quiet}


def quiet(frame,count,pos=None):
    return {"frame":frame,"count":count,"pos":[2,2] if pos is None else pos}


def ext(r, before, after, grants=(), effects=()):
    r.update(schema=2,leases_before=list(before),leases_after=list(after),handoffs=list(grants),combat_effects=list(effects))
    return r


def fixture():
    first = [[40,10]]
    lease1 = [[40,10,1]]
    lease2 = [[40,11,2]]
    target = [[40,11]]
    return [
        ext(row(1,7,[candidate(40)],[40],[],first,
                [alloc(10,1,1,[40],[40],[40],"assigned"),alloc(11,2,1,[40],[],[],"insufficient")],
                [t(10,1,7,"waiting","advancing","active",7),t(11,1,7,"waiting")],
                first,first,[epochcall(10,7,1)]),[],lease1),
        ext(row(2,8,[candidate(40,"assigned",10,pos=(5,2))],[],first,first,
                [alloc(11,2,1,[],[],[],"insufficient")],
                [t(10,2,8,"returning",status="active",launch=7),t(11,2,8,"waiting")],
                first,first,[epochcall(10,8,1,"returning")]),lease1,lease1,effects=[effect(7)]),
        ext(row(3,9,[candidate(40)],[],first,first,
                [alloc(11,2,1,[],[],[],"insufficient")],
                [t(10,3,9,"finished",status="released",launch=7,finish=9),t(11,3,9,"waiting")]),
            lease1,lease1,effects=[effect(8)]),
        ext(row(4,10,[candidate(40)],[],first,first,
                [alloc(11,2,1,[],[],[],"insufficient")],
                [t(10,4,10,"finished",status="released",launch=7,finish=9),t(11,4,10,"waiting")]),
            lease1,lease1,[grant(quiet=quiet(10,1))]),
        ext(row(5,11,[candidate(40)],[40],first,first,
                [alloc(11,2,1,[40],[40],[40],"assigned")],
                [t(10,5,11,"finished",status="released",launch=7,finish=9),t(11,5,11,"waiting","advancing","active",11)],
                target,target,[epochcall(11,11,2)]),lease1,lease2,[grant("consumed",11,quiet(11,2))])
    ]


def encode(rows):
    return [PREFIX+json.dumps(r) for r in rows]


def pending(seq,frame,rec,*,actor=None):
    return ext(row(seq,frame,[candidate(40) if actor is None else actor],[],[[40,10]],[[40,10]],
                   [alloc(11,2,1,[],[],[],"insufficient")],
                   [t(10,seq,frame,"finished",status="released",launch=7,finish=9),t(11,seq,frame,"waiting")]),
               [[40,10,1]],[[40,10,1]],[rec])


def transfer(seq,frame,rec):
    return ext(row(seq,frame,[candidate(40)],[40],[[40,10]],[[40,10]],
                   [alloc(11,2,1,[40],[40],[40],"assigned")],
                   [t(10,seq,frame,"finished",status="released",launch=7,finish=9),t(11,seq,frame,"waiting","advancing","active",frame)],
                   [[40,11]],[[40,11]],[epochcall(11,frame,2)]),
               [[40,10,1]],[[40,11,2]],[rec])


class HandoffTests(unittest.TestCase):
    def check_bad(self, mutation):
        rs=fixture()
        mutation(rs)
        self.assertEqual(audit(encode(rs))["status"],"FAIL")

    def test_transfer_and_historical_roster(self):
        res=audit(encode(fixture()),True)
        self.assertEqual(res["status"],"PASS",res)
        self.assertEqual(res["transfers"],1)
        self.assertEqual(res["epoch2_sdk_returns"],1)

    def test_gate_without_transfer(self):
        r=audit(encode(fixture()[:4]),True)
        self.assertEqual(r["status"],"BLOCKED",r)

    def test_stale_epoch(self):
        self.check_bad(lambda r:r[-1]["calls"][0].update(task_epoch=1))

    def test_stale_task(self):
        self.check_bad(lambda r:r[-1]["calls"][0].update(task=10,claim=10))

    def test_wrong_epoch_map(self):
        self.check_bad(lambda r:r[-1].update(leases_after=[[40,11,1]]))

    def test_missing_source_effect(self):
        self.check_bad(lambda r:r[2].update(combat_effects=[]))

    def test_source_only_moved_closer(self):
        self.check_bad(lambda r:r[2]["combat_effects"][0].update(effect="moved_closer"))

    def test_cancelled_source_not_eligible(self):
        self.check_bad(lambda r:r[2]["tasks"][0].update(phase_before="cancelled",operation={
            **r[2]["tasks"][0]["operation"],"phase":"cancelled"}))

    def test_no_quiet_shortcut(self):
        self.check_bad(lambda r:r[3]["handoffs"][0].update(quiet=quiet(10,2)))

    def test_busy_resets_quiet(self):
        self.check_bad(lambda r:r[-1]["candidates"][0].update(idle=False))

    def test_unknown_ability_resets(self):
        self.check_bad(lambda r:r[-1]["candidates"][0].update(move_available=None))

    def test_position_drift(self):
        self.check_bad(lambda r:r[-1]["candidates"][0].update(pos=[2.5,2]))

    def test_outside_home(self):
        self.check_bad(lambda r:r[-1]["candidates"][0].update(pos=[9,9]))

    def test_expired_grant_cannot_commit(self):
        self.check_bad(lambda r:[x["handoffs"][0].update(expires=11) for x in r[3:]])

    def test_grant_mutation(self):
        self.check_bad(lambda r:r[-1]["handoffs"][0].update(id=999))

    def test_grant_removed(self):
        self.check_bad(lambda r:r[-1].update(handoffs=[]))

    def test_duplicate_grant_for_actor(self):
        self.check_bad(lambda r:r[3]["handoffs"].append({**r[3]["handoffs"][0],"id":91}))

    def test_ungranted_transfer(self):
        self.check_bad(lambda r:r[-1]["candidates"][0].update(granted=False))

    def test_consumed_first_owner_preserved(self):
        self.check_bad(lambda r:r[-1].update(consumed_after=[[40,11]]))

    def test_frozen_source_roster(self):
        self.check_bad(lambda r:r[-1]["tasks"][0]["operation"].update(members=[]))

    def test_foreign_order_reset_then_two_frames(self):
        r=fixture()[:4]
        r.append(pending(5,11,grant(),actor=candidate(40,idle=False)))
        r.append(pending(6,12,grant(quiet=quiet(12,1))))
        r.append(transfer(7,13,grant("consumed",13,quiet(13,2))))
        result=audit(encode(r),True)
        self.assertEqual(result["status"],"PASS",result)

    def test_expiry_is_terminal(self):
        r=fixture()[:4]
        r[3]["handoffs"][0]["expires"]=11
        r.append(pending(5,11,grant("expired",11,quiet(10,1),expires=11)))
        res=audit(encode(r),True)
        self.assertEqual(res["status"],"BLOCKED",res)

    def test_revoke_between_frames(self):
        r=fixture()[:4]
        r.append(pending(5,11,grant("invalidated",10,quiet(10,1)),actor=candidate(40,"revoked")))
        result=audit(encode(r),True)
        self.assertEqual(result["status"],"BLOCKED",result)

    def test_explicit_cancellation_terminal(self):
        r=fixture()[:4]
        r.append(pending(5,11,grant("cancelled",10,quiet(10,1))))
        result=audit(encode(r),True)
        self.assertEqual(result["status"],"BLOCKED",result)
        r.append(transfer(6,12,grant("consumed",12,quiet(12,2))))
        self.assertEqual(audit(encode(r))["status"],"FAIL")

    def test_no_sdk_return_not_evidence(self):
        r=fixture()
        r[-1]["calls"][0]["sdk_returned"]=False
        r[-1]["tasks"][1]["operation"]["members"][0]["status"]="paused"
        r[-1]["claims_after"]=[]
        result=audit(encode(r),True)
        self.assertEqual(result["status"],"BLOCKED",result)

    def test_effect_forged_without_call(self):
        self.check_bad(lambda r:r[2]["combat_effects"][0].update(admitted_frame=6))

    def test_initial_parallel_assignments_remain_independent(self):
        claims=[[40,10],[41,11]]
        b=ext(row(1,7,[candidate(40),candidate(41)],[40,41],[],claims,
              [alloc(10,1,1,[40,41],[40,41],[40],"assigned"),alloc(11,2,1,[40,41],[41],[41],"assigned")],
              [t(10,1,7,"waiting","advancing","active",7),t(11,1,7,"waiting","advancing","active",7)],
              claims,claims,[epochcall(10,7,1),{**epochcall(11,7,1),"actor":41}]),
              [],[[40,10,1],[41,11,1]])
        b["tasks"][1]["operation"]["members"][0]["tag"]=41
        res=audit(encode([b]))
        self.assertEqual(res["status"],"PASS",res)
        self.assertEqual(res["parallel_claim_frames"],1)

    def test_ready_transfer_waits_for_whole_target_group(self):
        rs=fixture()[:4]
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
        for r in rs:
            r["tasks"][1]["operation"]["decision"]["members"]=2
            for a in r["allocations"]:
                if a["task"]==11:a["count"]=2
        res=audit(encode(rs),True)
        self.assertEqual(res["status"],"PASS",res)
        self.assertEqual(res["unique_allocated"],2)

    def test_late_effect_after_source_finish(self):
        self.check_bad(lambda r:r[3].update(combat_effects=[effect(8)]))

    def test_duplicate_effect_on_same_frame(self):
        self.check_bad(lambda r:r[2]["combat_effects"].append(copy.deepcopy(r[2]["combat_effects"][0])))

    def test_legacy_prefix_not_handoff(self):
        self.assertEqual(audit(["SKYLYN_PORTFOLIO "+json.dumps(fixture()[0])])["status"],"FAIL")


if __name__=="__main__":
    unittest.main()
