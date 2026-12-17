"""Synthetic v6 recovery traces, separate from actual SC2 execution."""
import copy
import unittest
from test_raid_evidence import raid_fixture
from test_trace_audit import lines
from test_trace_v4 import v4_step,combat,effect
import trace_audit as a

def add_nav(r, sites=(), orders=()):
    r["v"]=6
    r["navigation"]={"policy":{"task":10,"team":6,"max_attempts":3,"max_backtrack":2},
                     "sites":[list(p) for p in sites],
                     "move_orders":[{"actor":t,"point":list(p)} for t,p in orders],"blocks":[]}
    for c in r["calls"]:
        c.setdefault("recovery",None)
    return r

def move(t,f,p,phase="advancing",cursor=0,rec=None):
    return dict(combat(t,f),task=10,claim=10,phase=phase,point=list(p),target=None,cursor=cursor,recovery=rec)

def e(t,f):
    return dict(effect(t,f),task=10)

def normal_v6():
    """Successful mission without exercising recovery; must not pass recovery gate."""
    rows=raid_fixture()
    rows[0].update(v=6,mode="military-raid-recovery")
    rows[-1]["v"]=6
    for r in rows[1:-1]:
        add_nav(r,[c["point"] for c in r["calls"] if c["point"] is not None])
    return rows

def recovered_fixture():
    rows=normal_v6()[:5]
    d=rows[4]["operation"]["decision"]
    attempts=rows[4]["military_attempts"]
    def op(phase,p40,p41,**kw):
        return dict(decision=copy.deepcopy(d),phase=phase,reason=None,outcome=None,
                    launch_frame=4,reached_frame=None,contact=None,returning_frame=None,
                    finished_frame=None,members=[dict(tag=t,pos=list(p),order="idle",
                        status="released" if phase=="finished" else "active")
                        for t,p in [(40,p40),(41,p41)]]) | kw
    def add(f,o,calls=(),effects=(),extra=()):
        r=v4_step(f,f,copy.deepcopy(attempts),observed=(40,41),calls=list(calls),effects=list(effects))
        r["operation"]=o
        rows.append(add_nav(r,[c["point"] for c in calls if c["point"] is not None]+list(extra)))
    rec=dict(trigger="no_route",lookahead=[13,13],prior_frame=None,blocked=None)
    rows[4].update(operation=op("advancing",(10,10),(10,14)),
                   calls=[move(40,4,(10,13),cursor=1,rec=rec),move(41,4,(14,14),cursor=1)])
    add_nav(rows[4],[(10,13),(13,13),(14,14)])
    add(5,op("advancing",(10,13),(14,14)),[move(40,5,(13,13)),move(41,5,(17,13))],[e(40,4),e(41,4)])
    add(6,op("advancing",(13,13),(17,13)),[move(40,6,(17,13)),move(41,6,(20,11))],[e(40,5),e(41,5)])
    add(7,op("advancing",(17,13),(20,11)),[move(40,7,(20,11)),move(41,7,(23,10))],[e(40,6),e(41,6)])
    add(8,op("advancing",(20,11),(23,10)),[move(40,8,(23,10))],[e(40,7),e(41,7)])
    add(9,op("engaging",(23,10),(23,10),reached_frame=9),
        [dict(combat(40,9,"attack"),task=10,claim=10,phase="engaging",target=99,point=None,cursor=0)],
        [e(40,8)])
    contact=dict(actor=40,target=99,frame=10,admitted_frame=9,attribution="UNCONFIRMED")
    common=dict(reached_frame=9,returning_frame=10,reason="contact",contact=contact)
    add(10,op("returning",(23,10),(23,10),**common),[move(t,10,(19,10),"returning") for t in (40,41)],
        [dict(effect(40,9,"attack","target_hits_decreased"),task=10)])
    add(11,op("returning",(19,10),(19,10),**common),[move(t,11,(15,10),"returning") for t in (40,41)],[e(40,10),e(41,10)])
    add(12,op("returning",(15,10),(15,10),**common),[move(t,12,(11,10),"returning") for t in (40,41)],[e(40,11),e(41,11)])
    add(13,op("finished",(11,10),(11,10),finished_frame=13,outcome="completed",**common),effects=[e(40,12),e(41,12)])
    rows.append(dict(v=6,type="end",count=13))
    return rows

def stalled_fixture():
    rows=normal_v6()[:6]
    r=rows[5]
    r["frame"]=20
    r["operation"]["members"][0].update(pos=[10,10],order="move")
    r["calls"]=[move(40,20,(13,12),rec=dict(trigger="stalled",lookahead=[16,12],
                    prior_frame=4,blocked=[14,10]))]
    r["combat_effects"]=[e(41,4)]
    add_nav(r,[(13,12),(16,12)],[(40,(14,10))])
    done=copy.deepcopy(r)
    done.update(frame=21,seq=6,calls=[],combat_effects=[e(40,20)])
    done["operation"]["members"][0].update(pos=[13,12],order="idle")
    add_nav(done)
    rows.extend([done,dict(v=6,type="end",count=6)])
    return rows

def timeout_fixture():
    rows=normal_v6()[:6]
    r=rows[5]
    r["calls"]=[]
    add_nav(r)
    r["navigation"]["blocks"]=[dict(actor=t,reason="no_site") for t in (40,41)]
    timed=copy.deepcopy(r)
    timed.update(frame=20,seq=6,combat_effects=[])
    for m in timed["operation"]["members"]:
        m["status"]="paused"
    timed["navigation"]["blocks"]=[dict(actor=t,reason="route_timeout") for t in (40,41)]
    return rows+[timed,dict(v=6,type="end",count=6)]

def budget_fixture():
    rows=recovered_fixture()[:6]
    for row in rows[1:]:
        row["navigation"]["policy"]["max_attempts"]=1
    r=rows[5]
    r["calls"]=[c for c in r["calls"] if c["actor"]==41]
    r["operation"]["members"][0]["status"]="paused"
    r["navigation"]["sites"]=[[17,13]]
    r["navigation"]["blocks"]=[dict(actor=40,reason="recovery_budget")]
    return rows+[dict(v=6,type="end",count=5)]

class NavigationTests(unittest.TestCase):
    def audit(self,rows):
        return a.audit(lines(rows))
    def reject(self,fn,fixture=recovered_fixture):
        rows=fixture()
        fn(rows)
        result=self.audit(rows)
        self.assertEqual(result["status"],"FAIL",result)
    def test_full_lateral_recovery_and_mission(self):
        r=self.audit(recovered_fixture())
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["navigation_no_route"],1)
        self.assertEqual(r["counts"]["navigation_recovered"],1)
        self.assertEqual(r["counts"]["raid_completed"],1)
    def test_stalled_recovery(self):
        r=self.audit(stalled_fixture())
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["navigation_stalled"],1)
        self.assertEqual(r["counts"]["navigation_recovered"],1)
    def test_normal_mission_no_recovery(self):
        r=self.audit(normal_v6())
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["navigation_recovered"],0)
    def test_no_route_when_direct_exists(self):
        self.reject(lambda r:r[4]["navigation"]["sites"].append([14,10]))
    def test_hidden_lookahead(self):
        self.reject(lambda r:r[4]["navigation"]["sites"].remove([13,13]))
    def test_ungranted_backtrack(self):
        def mutate(r):
            for row in r[1:-1]:
                row["navigation"]["policy"]["max_backtrack"]=0
        self.reject(mutate)
    def test_grant_changes(self):
        self.reject(lambda r:r[4]["navigation"]["policy"].update(max_attempts=4))
    def test_lookahead_not_local(self):
        def mutate(r):
            r[4]["calls"][0]["recovery"]["lookahead"]=[20,13]
            r[4]["navigation"]["sites"].append([20,13])
        self.reject(mutate)
    def test_stall_premature(self):
        def mutate(r):
            r[5]["frame"]=5
            r[5]["calls"][0]["frame"]=5
        self.reject(mutate,stalled_fixture)
    def test_stall_foreign_move(self):
        self.reject(lambda r:r[5]["navigation"]["move_orders"][0].update(point=[12,10]),stalled_fixture)
    def test_stall_wrong_prior(self):
        self.reject(lambda r:r[5]["calls"][0]["recovery"].update(prior_frame=3),stalled_fixture)
    def test_stall_reuses_blocked_point(self):
        def mutation(r):
            r[5]["calls"][0]["point"]=[14,10]
            r[5]["navigation"]["sites"].append([14,10])
        self.reject(mutation,stalled_fixture)
    def test_quarantined_point_reused_in_normal_move(self):
        # This Move is legal under old monotone geometry; v6 must reject
        # because [14,10] is precisely the previously stalled endpoint.
        rows=stalled_fixture()
        rows[6]["calls"]=[move(40,21,(14,10))]
        rows[6]["navigation"]["sites"]=[[14,10]]
        result=self.audit(rows)
        self.assertEqual(result["status"],"FAIL",result)
        self.assertIn("quarantined",result["error"]["reason"])
    def test_no_recovery_effect_never_counts(self):
        r=stalled_fixture()
        r[6]["combat_effects"]=[]
        result=self.audit(r)
        self.assertEqual(result["status"],"PASS",result)
        self.assertEqual(result["counts"]["navigation_recovered"],0)
    def test_route_timeout_evidence(self):
        r=self.audit(timeout_fixture())
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["navigation_route_timeouts"],2)
    def test_early_route_timeout_rejected(self):
        self.reject(lambda r:r[6].update(frame=19),timeout_fixture)
    def test_missing_no_site_history(self):
        self.reject(lambda r:r[5]["navigation"].update(blocks=[]),timeout_fixture)
    def test_budget_exhaustion_evidence(self):
        r=self.audit(budget_fixture())
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["navigation_budget_exhaustions"],1)
    def test_budget_exhaustion_without_limit(self):
        def mutate(rows):
            for r in rows[1:-1]:
                r["navigation"]["policy"]["max_attempts"]=2
        self.reject(mutate,budget_fixture)
    def test_recovery_no_call_requires_block(self):
        def mutate(rows):
            rows[4]["calls"][0]["sdk_returned"]=False
            rows[4]["operation"]["members"][0]["status"]="paused"
            rows[5:]=[dict(v=6,type="end",count=4)]
        self.reject(mutate)
    def test_not_v5(self):
        self.reject(lambda r:r[0].update(mode="military-raid"))
if __name__=="__main__":
    unittest.main()
