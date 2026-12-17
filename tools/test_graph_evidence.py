"""Synthetic v7 graph audits; independent of native SC2 and Rust execution."""
import copy
import math
import unittest
from test_navigation_evidence import normal_v6,recovered_fixture,add_nav,move,e
from test_trace_audit import lines
from test_trace_v4 import v4_step,combat
import trace_audit as a
from graph_evidence import segment_tiles

def set_graph(row, all_actors=None, tiles=None, opening=()):
    row["v"]=7
    members=row["operation"]["members"]
    actors={m["tag"]:m["pos"] for m in members if m["pos"] is not None}
    if all_actors is not None:
        actors.update(all_actors)
    # Full bounded local tile window around observable Actors, for the
    # synthetic test only. Actual native tiles must be currently visible.
    if tiles is None:
        tiles=sorted({(x,y) for p in actors.values()
                      for x in range(max(0,math.floor(p[0])-7),math.floor(p[0])+8)
                      for y in range(max(0,math.floor(p[1])-7),math.floor(p[1])+8)})
    tick=row["seq"]
    roster=sorted(m["tag"] for m in members)
    if roster:
        k=(tick-1)%len(roster)
        roster=roster[k:]+roster[:k]
        rank={t:i for i,t in enumerate(roster)}
        # Only combat positions in the call sequence are permuted.
        c=iter(sorted([c for c in row["calls"] if c["kind"]=="combat"],key=lambda c:rank[c["actor"]]))
        row["calls"]=[next(c) if v["kind"]=="combat" else v for v in row["calls"]]
    closing=list(opening)+[dict(actor=c["actor"],point=c["point"],source="returned")
          for c in row["calls"] if c["kind"]=="combat" and c["action"]=="move" and c["sdk_returned"]]
    row["graph"]=dict(policy=dict(task=10,team=6,separation=2),tick=tick,frame=row["frame"],
        tiles=[list(t) for t in tiles],actors=[dict(actor=t,point=p) for t,p in sorted(actors.items())],
        opening=list(opening),closing=closing)
    return row

def graph_fixture():
    rows=normal_v6()[:5]
    rows[0].update(v=7,mode="military-raid-coordination")
    for r in rows[1:4]:
        set_graph(r,{40:[10,10]} if r["frame"]==3 else {})
    d=rows[4]["operation"]["decision"]
    attempts=rows[4]["military_attempts"]
    def op(phase,p40,p41,**kw):
        return dict(decision=copy.deepcopy(d),phase=phase,reason=None,outcome=None,
                    launch_frame=4,reached_frame=None,contact=None,returning_frame=None,finished_frame=None,
                    members=[dict(tag=t,pos=list(p),order="idle",status="released" if phase=="finished" else "active")
                             for t,p in [(40,p40),(41,p41)]]) | kw
    def add(f,o,calls=(),effects=(),extra=(),blocks=(),opening=()):
        r=v4_step(f,f,copy.deepcopy(attempts),observed=(40,41),calls=list(calls),effects=list(effects))
        r["operation"]=o
        add_nav(r,[c["point"] for c in calls if c["point"] is not None]+list(extra))
        r["navigation"]["blocks"]=list(blocks)
        rows.append(set_graph(r,opening=opening))
    # Frame 4 rotates 41 first. Each can reach the same forward point [14,10],
    # but 41 reserves it and 40 chooses the alternative [13,12].
    # Distances: p40=(10,10) -> (13,12), p41=(10,10) -> (14,10).
    rows[4].update(operation=op("advancing",(10,10),(10,10)),
                   calls=[move(40,4,(13,12),cursor=1),move(41,4,(14,10),cursor=1)])
    add_nav(rows[4],[(13,12),(14,10)])
    set_graph(rows[4])
    add(5,op("advancing",(13,12),(14,10)),[move(40,5,(17,12)),move(41,5,(18,10))],
        [e(40,4),e(41,4)])
    add(6,op("advancing",(17,12),(18,10)),[move(40,6,(21,12)),move(41,6,(22,10))],
        [e(40,5),e(41,5)])
    add(7,op("advancing",(21,12),(22,10)),[move(40,7,(24,12))],[e(40,6),e(41,6)])
    attack=dict(combat(40,8,"attack"),task=10,claim=10,phase="engaging",target=99,point=None,cursor=0)
    add(8,op("engaging",(24,12),(22,10),reached_frame=8),[attack],[e(40,7)])
    from test_trace_v4 import effect
    contact=dict(actor=40,target=99,frame=9,admitted_frame=8,attribution="UNCONFIRMED")
    common=dict(reached_frame=8,returning_frame=9,reason="contact",contact=contact)
    # Distinct lanes avoid both current positions and returned endpoints.
    add(9,op("returning",(24,12),(22,10),**common),
        [move(40,9,(20,12),"returning"),move(41,9,(18,10),"returning")],
        [dict(effect(40,8,"attack","target_hits_decreased"),task=10)])
    add(10,op("returning",(20,12),(18,10),**common),
        [move(40,10,(16,12),"returning"),move(41,10,(14,10),"returning")],[e(40,9),e(41,9)])
    add(11,op("returning",(16,12),(14,10),**common),[move(40,11,(12,12),"returning")],
        [e(40,10),e(41,10)])
    add(12,op("finished",(12,12),(14,10),finished_frame=12,outcome="completed",**common),
        effects=[e(40,11)])
    rows.append(dict(v=7,type="end",count=12))
    return rows

def uncoordinated_fixture():
    """Complete mission in independent lanes; no recorded coordination opportunity."""
    rows=graph_fixture()
    positions={4:((10,14),(10,6)),5:((14,14),(14,6)),6:((18,14),(18,6)),
               7:((21.5,12.5),(21.5,7.5)),8:((24,12.5),(24,7.5)),
               9:((24,12.5),(24,7.5)),10:((20,12.5),(20,7.5)),
               11:((16,12.5),(16,7.5)),12:((12,12.5),(12,7.5))}
    for f in range(4,13):
        row=rows[f]
        for m,p in zip(row["operation"]["members"],positions[f]):
            m["pos"]=list(p)
        if f in (4,5,6,7,9,10,11):
            phase="advancing" if f<=7 else "returning"
            row["calls"]=[move(t,f,p,phase,cursor=1 if f==4 else 0)
                          for t,p in zip((40,41),positions[f+1])]
        if f in (5,6,7,8,10,11,12):
            row["combat_effects"]=[e(t,f-1) for t in (40,41)]
        add_nav(row,[c["point"] for c in row["calls"] if c["point"] is not None])
        set_graph(row)
    return rows

def wait_fixture():
    rows=graph_fixture()[:5]
    # On frame4 only 41 gets the sole forward point; 40 yields.
    r=rows[4]
    r["calls"]=[c for c in r["calls"] if c["actor"]==41]
    add_nav(r,[(14,10)])
    r["navigation"]["blocks"]=[dict(actor=40,reason="peer_conflict")]
    set_graph(r)
    done=copy.deepcopy(r)
    done.update(seq=5,frame=5,combat_effects=[e(41,4)],calls=[move(40,5,(13,12))],events=[],attempt_before=[],attempt_after=[])
    done["operation"]["members"][1]["pos"]=[14,10]
    add_nav(done,[(13,12)])
    set_graph(done)
    last=copy.deepcopy(done)
    last.update(seq=6,frame=6,combat_effects=[e(40,5)],calls=[])
    last["operation"]["members"][0]["pos"]=[13,12]
    add_nav(last)
    set_graph(last)
    return rows+[done,last,dict(v=7,type="end",count=6)]

def obstructed_recovery_fixture():
    # An endpoint exists ahead, but an intermediate cell on its straight
    # edge is not asserted. A two-hop alternative goes around that gap.
    rows=recovered_fixture()[:5]
    rows[0].update(v=7,mode="military-raid-coordination")
    for r in rows[1:4]:
        set_graph(r,{40:[10,10]} if r["frame"]==3 else {})
    r=rows[4]
    r["navigation"]["sites"].append([14,10])
    set_graph(r)
    for row in rows[1:]:
        row["graph"]["policy"]["separation"]=1
    r["graph"]["tiles"].remove([12,10])
    return rows+[dict(v=7,type="end",count=4)]

def pending_fixture():
    rows=wait_fixture()[:5]
    r=copy.deepcopy(rows[-1])
    r.update(seq=5,frame=5,combat_effects=[],calls=[],events=[],attempt_before=[],attempt_after=[])
    add_nav(r,[(14,10)])
    r["navigation"]["blocks"]=[dict(actor=40,reason="peer_conflict")]
    set_graph(r,opening=[dict(actor=41,point=[14,10],source="pending")])
    return rows+[r,dict(v=7,type="end",count=5)]

class GraphTests(unittest.TestCase):
    def audit(self,rows):
        return a.audit(lines(rows))
    def reject(self,mutation,fixture=graph_fixture,reason=None):
        rows=fixture();mutation(rows)
        r=self.audit(rows)
        self.assertEqual(r["status"],"FAIL",r)
        if reason:self.assertIn(reason,r["error"]["reason"])
    def test_diagonal_closed_corner(self):
        self.assertEqual(segment_tiles((1.5,1.5),(2.5,2.5),4),{(1,1),(1,2),(2,1),(2,2)})
    def test_boundary_closed_both_sides(self):
        self.assertEqual(segment_tiles((2,2.5),(2,3.5),4),{(1,2),(2,2),(1,3),(2,3)})
    def test_complete_coordinated_mission(self):
        r=self.audit(graph_fixture())
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["raid_completed"],1)
        self.assertEqual(r["counts"]["graph_progress_actors"],2)
        self.assertGreaterEqual(r["counts"]["graph_coordination_progress_actors"],1)
    def test_uncoordinated_complete(self):
        r=self.audit(uncoordinated_fixture())
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["raid_completed"],1)
        self.assertEqual(r["counts"]["graph_coordination_progress_actors"],0)
    def test_peer_wait_then_progress(self):
        r=self.audit(wait_fixture())
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["graph_peer_waits"],1)
        self.assertEqual(r["counts"]["graph_coordination_progress_actors"],1)
    def test_missing_middle_tile(self):
        self.reject(lambda r:r[4]["graph"]["tiles"].remove([11,10]),reason="cell edge")
    def test_reservation_conflict(self):
        def mutation(r):
            c=r[4]["calls"][1]
            c["point"]=[14,10]
            r[4]["graph"]["closing"][1]["point"]=[14,10]
        self.reject(mutation,reason="peer endpoint")
    def test_forged_closing(self):
        self.reject(lambda r:r[4]["graph"]["closing"].clear(),reason="closing reservation")
    def test_forged_opening(self):
        self.reject(lambda r:r[4]["graph"]["opening"].append(dict(actor=40,point=[13,12],source="pending")),
                    reason="opening reservation")
    def test_wrong_rotation_order(self):
        self.reject(lambda r:r[4]["calls"].reverse(),reason="rotation order")
    def test_stale_graph_frame(self):
        self.reject(lambda r:r[5]["graph"].update(frame=4),reason="stale graph")
    def test_graph_policy_change(self):
        self.reject(lambda r:r[5]["graph"]["policy"].update(separation=1),reason="grant changed")
    def test_nonlocal_tile(self):
        self.reject(lambda r:r[4]["graph"]["tiles"].append([100,100]),reason="nonlocal")
    def test_fake_wait_without_peer(self):
        def mutation(r):
            r[4]["calls"]=[]
            r[4]["graph"]["closing"]=[]
        self.reject(mutation,wait_fixture,reason="endpoint conflict")
    def test_graph_detour_when_direct_edge_missing(self):
        r=self.audit(obstructed_recovery_fixture())
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["navigation_no_route"],1)
    def test_graph_recovery_cannot_ignore_available_direct_edge(self):
        self.reject(lambda r:r[4]["graph"]["tiles"].append([12,10]),obstructed_recovery_fixture,
                    reason="terrain-supported direct edge")
    def test_missing_lookahead_cell(self):
        self.reject(lambda r:r[4]["graph"]["tiles"].remove([11,12]),obstructed_recovery_fixture,
                    reason="lookahead cell edge")
    def test_pending_advisory_reservation(self):
        r=self.audit(pending_fixture())
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["counts"]["graph_peer_waits"],2)
    def test_pending_reservation_cannot_be_erased(self):
        self.reject(lambda r:r[5]["graph"].update(opening=[],closing=[]),pending_fixture,
                    reason="opening reservation")
    def test_unknown_actor_position_rejected(self):
        self.reject(lambda r:r[4]["graph"]["actors"][0].update(point=[9,9]),
                    reason="member position mismatch")
    def test_peer_timeout_with_history(self):
        rows=wait_fixture()[:5]
        r=copy.deepcopy(rows[-1])
        r.update(seq=5,frame=19,combat_effects=[],calls=[],events=[],attempt_before=[],attempt_after=[])
        r["operation"]["members"][0]["status"]="paused"
        # 41 still moving to its previous returned endpoint; it is observable.
        r["operation"]["members"][1]["order"]="move"
        add_nav(r,[(14,10)],[(41,(14,10))])
        r["navigation"]["blocks"]=[dict(actor=40,reason="peer_timeout")]
        set_graph(r,opening=[dict(actor=41,point=[14,10],source="observed")])
        rows.extend([r,dict(v=7,type="end",count=5)])
        result=self.audit(rows)
        self.assertEqual(result["status"],"PASS",result)
        self.assertEqual(result["counts"]["graph_peer_timeouts"],1)
if __name__=="__main__":
    unittest.main()
