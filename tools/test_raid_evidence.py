"""Synthetic operation evidence; never assertions about native SC2."""
import copy
import unittest
from test_trace_v4 import combined_trace, v4_step, combat, effect
from test_trace_audit import lines
import trace_audit as a

def raid_fixture():
    rows = combined_trace()[:5]
    rows[0].update(v=5, mode="military-raid")
    decision = dict(id=10, team=6, fixed_base=1, home=[10,10], objective=[25,10],
        home_radius=4, objective_radius=3, corridor=6, step=4, local_radius=8,
        members=2, launch_deadline=50, raid_deadline=100, return_deadline=150,
        contact_timeout=20, min_interval=1, feedback_timeout=15)
    def snapshot(phase, x=None, order="idle", **kwargs):
        m = [] if x is None else [
            dict(tag=t,status="released" if phase=="finished" else "active",pos=[x,10],order=order)
            for t in (40,41)]
        return dict(decision=copy.deepcopy(decision),phase=phase,reason=None,outcome=None,
                    launch_frame=None,reached_frame=None,contact=None,returning_frame=None,
                    finished_frame=None,members=m) | kwargs
    def move(t,f,x,phase,cursor=0):
        return dict(combat(t,f),task=10,claim=10,phase=phase,point=[x,10],target=None,cursor=cursor)
    def moved(frame):
        return [dict(effect(t,frame),task=10) for t in (40,41)]
    for r in rows[1:4]:
        r.update(v=5, operation=snapshot("waiting"), combat_effects=[])
        if r["frame"]==3:
            r["calls"]=[]
        for c in r["calls"]:
            c.update(phase=None,point=None,target=None)
    rows[4].update(v=5,operation=snapshot("advancing",10,launch_frame=4),
                   combat_effects=[],calls=[move(t,4,14,"advancing",1) for t in (40,41)])
    settled=rows[4]["military_attempts"]
    def add(f,op,calls=(),effects=()):
        r=v4_step(f,f,copy.deepcopy(settled),observed=(40,41),calls=list(calls),effects=list(effects))
        r.update(v=5,operation=op)
        rows.append(r)
    for f,x in ((5,14),(6,18)):
        add(f,snapshot("advancing",x,launch_frame=4),
            [move(t,f,x+4,"advancing") for t in (40,41)],moved(f-1))
    attack=dict(combat(40,7,"attack"),task=10,claim=10,phase="engaging",target=99,point=None,cursor=0)
    add(7,snapshot("engaging",22,launch_frame=4,reached_frame=7),[attack],moved(6))
    contact=dict(actor=40,target=99,frame=8,admitted_frame=7,attribution="UNCONFIRMED")
    common=dict(launch_frame=4,reached_frame=7,returning_frame=8,reason="contact",contact=contact)
    add(8,snapshot("returning",22,**common),[move(t,8,18,"returning") for t in (40,41)],
        [dict(effect(40,7,"attack","target_hits_decreased"),task=10)])
    add(9,snapshot("returning",18,**common),[move(t,9,14,"returning") for t in (40,41)],moved(8))
    add(10,snapshot("finished",14,finished_frame=10,outcome="completed",**common),effects=moved(9))
    rows.append(dict(v=5,type="end",count=10))
    return rows

class RaidTest(unittest.TestCase):
    def audit(self, rows):
        return a.audit(lines(rows))
    def test_complete(self):
        r=self.audit(raid_fixture())
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["raid_full_progress"],1)
        self.assertEqual(r["counts"]["raid_completed"],1)
        self.assertEqual(r["counts"]["raid_return_progress_actors"],2)
    def mutate(self, fn):
        rows=raid_fixture()
        fn(rows)
        r=self.audit(rows)
        self.assertEqual(r["status"],"FAIL",r)
    def test_replace_member(self):
        self.mutate(lambda r: r[6]["operation"]["members"][0].update(tag=42))
    def test_changed_decision(self):
        self.mutate(lambda r: r[5]["operation"]["decision"].update(objective=[26,10]))
    def test_false_arrival(self):
        self.mutate(lambda r: r[7]["operation"]["members"][0].update(pos=[18,10]))
    def test_outside_step(self):
        self.mutate(lambda r: r[5]["calls"][0].update(point=[21,10]))
    def test_forged_arrived_effect(self):
        self.mutate(lambda r: r[5]["operation"]["members"][0].update(pos=[12,10]))
    def test_wrong_direction(self):
        self.mutate(lambda r: r[5]["calls"][0].update(point=[11,10]))
    def test_unacquired_member(self):
        self.mutate(lambda r: r[4]["operation"]["members"][0].update(tag=44))
    def test_contact_wrong_target(self):
        self.mutate(lambda r: r[8]["operation"]["contact"].update(target=98))
    def test_contact_without_effect(self):
        self.mutate(lambda r: r[8].update(combat_effects=[]))
    def test_attack_while_returning(self):
        self.mutate(lambda r: r[8]["calls"][0].update(action="attack",target=99,point=None))
    def test_finish_far_from_home(self):
        self.mutate(lambda r: r[10]["operation"]["members"][0].update(pos=[18,10]))
    def test_finish_while_moving(self):
        self.mutate(lambda r: r[10]["operation"]["members"][0].update(order="move"))
    def test_missing_movement_coverage_blocks_gate(self):
        rows=raid_fixture()
        for i in (9,10):
            rows[i]["combat_effects"]=[e for e in rows[i]["combat_effects"] if e["actor"]==41]
        r=self.audit(rows)
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["raid_full_progress"],0)
    def test_incomplete_return_not_completed(self):
        rows=raid_fixture()
        for i in (8,9,10):
            rows[i]["operation"].update(contact=None,reason="recall")
        rows[10]["operation"]["outcome"]="returned_incomplete"
        rows[8]["combat_effects"]=[]
        r=self.audit(rows)
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["raid_returned_incomplete"],1)
        self.assertNotIn("raid_completed",r["counts"])

if __name__=="__main__":
    unittest.main()
