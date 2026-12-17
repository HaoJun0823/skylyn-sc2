"""Synthetic schema 3 fleet cases, not Rust or SC2 execution."""
import copy
import json
import unittest
from fleet_evidence import PREFIX,audit,reservation
from test_portfolio_evidence import row,make_task,candidate,alloc,call
from test_handoff_evidence import ext

TEAMS=[{"id":70,"parent":6,"priority":1,"max_members":1},
       {"id":80,"parent":6,"priority":2,"max_members":1}]
MEMBERS=[[40,70],[41,80]]
FIRST=[[40,10],[41,11]]
LEASES=[[40,10,1],[41,11,1]]
SITES=[[5,2],[4,4]]
TILES=[[x,y] for x in range(7) for y in range(7)]


def task(tid,tid_team,seq,frame,pre="waiting",post=None,roster=(),launch=None):
    t=make_task(tid,tid-9,1,seq,frame,pre,post or pre,roster,launch)
    d=t["operation"]["decision"]
    d.update(team=tid_team,home=[0,0],objective=[20,0],objective_radius=3,corridor=6,step=4)
    t["operation"]["finished_frame"]=None
    t["navigation"]["policy"]["team"]=tid_team
    t["navigation"]["sites"]=copy.deepcopy(SITES)
    t["graph"]["policy"]["team"]=tid_team
    t["graph"]["tiles"]=copy.deepcopy(TILES)
    return t


def fact(tag,order="idle",move=None,pos=None):
    return {"actor":tag,"pos":[2,2] if pos is None else pos,"order":order,"move_point":move}


def fleet(r,mb,ma,enroll,actors,opening=(),closing=()):
    r.update(schema=3,fleet={"parent":6,"capacity":2,"teams":copy.deepcopy(TEAMS),
                            "members_before":copy.deepcopy(mb),"members_after":copy.deepcopy(ma),
                            "enrollments":copy.deepcopy(enroll),
                            "board":{"frame":r["frame"],"separation":2,"actors":actors,
                                     "opening":list(opening),"closing":list(closing)}})
    return r


def fcall(tag,tid,tid_team,frame,p,returned=True):
    c=call(tag,tid,frame,returned)
    c.update(task_epoch=1,fleet_team=tid_team,point=p)
    return c


def fixture():
    a=fleet(ext(row(1,7,[candidate(40,move=None)],[40],[],[],
        [alloc(10,1,1,[],[],[],"insufficient"),alloc(11,2,1,[],[],[],"insufficient")],
        [task(10,70,1,7),task(11,80,1,7)]),[],[]),
        [],[[40,70]],[[40,70]],[fact(40)])
    b=fleet(ext(row(2,8,[candidate(40),candidate(41)],[40,41],[],FIRST,
        [alloc(10,1,1,[40],[40],[40],"assigned"),alloc(11,2,1,[41],[41],[41],"assigned")],
        [task(10,70,2,8,"waiting","advancing",[(40,"active")],8),
         task(11,80,2,8,"waiting","advancing",[(41,"active")],8)],
        FIRST,FIRST,[fcall(40,10,70,8,[5,2]),fcall(41,11,80,8,[4,4])]),[],LEASES),
        [[40,70]],MEMBERS,[[41,80]],[fact(40),fact(41)],[],
        [reservation(40,[5,2],"returned"),reservation(41,[4,4],"returned")])
    return [a,b]


def continuing():
    opening=[reservation(40,[5,2],"observed"),reservation(41,[4,4],"pending")]
    return fleet(ext(row(3,9,[candidate(40,"assigned",10,idle=False),candidate(41,"assigned",11)],
        [],FIRST,FIRST,[],
        [task(10,70,3,9,"advancing",roster=[(40,"active")],launch=8),
         task(11,80,3,9,"advancing",roster=[(41,"active")],launch=8)],FIRST,FIRST),LEASES,LEASES),
        MEMBERS,MEMBERS,[],[fact(40,"move",[5,2]),fact(41)],opening,opening)


def encode(rows):
    return [PREFIX+json.dumps(r) for r in rows]


class FleetTests(unittest.TestCase):
    def bad(self,change):
        rows=fixture();change(rows)
        self.assertEqual(audit(encode(rows))["status"],"FAIL")

    def test_parallel_cross_team_alternative(self):
        r=audit(encode(fixture()),True)
        self.assertEqual(r["status"],"PASS",r)
        self.assertEqual(r["parallel_team_frames"],1)
        self.assertEqual(r["cross_team_alternative_moves"],1)

    def test_insufficient_evidence_blocks_gate(self):
        r=audit(encode(fixture()[:1]),True)
        self.assertEqual(r["status"],"BLOCKED",r)

    def test_duplicate_enrollment(self):
        self.bad(lambda r:r[1]["fleet"]["members_after"].append([40,80]))

    def test_wrong_enrollment_order(self):
        self.bad(lambda r:r[0]["fleet"].update(members_after=[[40,80]],enrollments=[[40,80]]))

    def test_capacity_exceeded(self):
        self.bad(lambda r:r[0]["fleet"]["teams"][0].update(max_members=2))

    def test_policy_mutation(self):
        self.bad(lambda r:r[1]["fleet"]["teams"][0].update(priority=3))

    def test_team_id_task_collision(self):
        self.bad(lambda r:r[0]["fleet"]["teams"][0].update(id=10))

    def test_actor_stolen_by_other_team(self):
        self.bad(lambda r:r[1]["allocations"][0].update(eligible=[41],available=[41],selected=[41]))

    def test_forged_team_permit(self):
        self.bad(lambda r:r[1]["calls"][1].update(fleet_team=70))

    def test_stale_epoch(self):
        self.bad(lambda r:r[1]["calls"][1].update(task_epoch=2))

    def test_same_endpoint(self):
        def mutate(r):
            r[1]["calls"][1]["point"]=[5,2]
            r[1]["fleet"]["board"]["closing"][1]["point"]=[5,2]
        self.bad(mutate)

    def test_endpoint_near_peer_position(self):
        self.bad(lambda r:r[1]["calls"][1].update(point=[2.5,2]))

    def test_missing_board_member(self):
        self.bad(lambda r:r[1]["fleet"]["board"]["actors"].pop())

    def test_stale_board(self):
        self.bad(lambda r:r[1]["fleet"]["board"].update(frame=7))

    def test_board_pos_disagrees(self):
        self.bad(lambda r:r[1]["fleet"]["board"]["actors"][1].update(pos=[0,0]))

    def test_wrong_closing(self):
        self.bad(lambda r:r[1]["fleet"]["board"]["closing"].pop())

    def test_no_call_does_not_reserve(self):
        r=fixture();r[1]["calls"][0]["sdk_returned"]=False
        r[1]["calls"][1]["point"]=[5,2]
        r[1]["tasks"][0]["operation"]["members"][0]["status"]="paused"
        r[1]["claims_after"]=[[41,11]]
        r[1]["fleet"]["board"]["closing"]=[reservation(41,[5,2],"returned")]
        self.assertEqual(audit(encode(r),True)["status"],"BLOCKED")
        r[1]["fleet"]["board"]["closing"].insert(0,reservation(40,[5,2],"returned"))
        self.assertEqual(audit(encode(r))["status"],"FAIL")

    def test_observed_move_and_pending_opening(self):
        r=fixture()+[continuing()]
        res=audit(encode(r),True)
        self.assertEqual(res["status"],"PASS",res)
        r[-1]["fleet"]["board"]["opening"].pop()
        self.assertEqual(audit(encode(r))["status"],"FAIL")

    def test_forged_observed_move(self):
        r=fixture()+[continuing()]
        r[-1]["fleet"]["board"]["actors"][0].update(order="idle",move_point=None)
        self.assertEqual(audit(encode(r))["status"],"FAIL")

    def test_cross_team_handoff_denied(self):
        self.bad(lambda r:r[1].update(handoffs=[{"actor":40,"from":10,"to":11}]))

    def test_team_wait_is_local(self):
        r=fixture()[:1]
        b=fleet(ext(row(2,8,[candidate(40,move=None),candidate(41)],[40,41],[],[[41,11]],
            [alloc(10,1,1,[],[],[],"insufficient"),alloc(11,2,1,[41],[41],[41],"assigned")],
            [task(10,70,2,8),task(11,80,2,8,"waiting","advancing",[(41,"active")],8)],
            [[41,11]],[[41,11]],[fcall(41,11,80,8,[5,2])]),[],[[41,11,1]]),
            [[40,70]],MEMBERS,[[41,80]],[fact(40),fact(41)],[],[reservation(41,[5,2],"returned")])
        result=audit(encode(r+[b]))
        self.assertEqual(result["status"],"PASS",result)
        b["allocations"][1].update(result="higher_priority",selected=[])
        self.assertEqual(audit(encode(r+[b]))["status"],"FAIL")

    def test_no_cumulative_quota_replenishment(self):
        r=fixture()
        c=fleet(ext(row(3,9,[candidate(40,"revoked",pos=None),candidate(41,"assigned",11),candidate(42)],
            [],FIRST,FIRST,[],
            [task(10,70,3,9,"paused",roster=[(40,"revoked")],launch=8),
             task(11,80,3,9,"advancing",roster=[(41,"active")],launch=8)],
            [[41,11]],[[41,11]]),LEASES,LEASES),
            MEMBERS,MEMBERS,[],[fact(41)],[reservation(41,[4,4],"pending")],[reservation(41,[4,4],"pending")])
        result=audit(encode(r+[c]))
        self.assertEqual(result["status"],"PASS",result)
        c["fleet"]["members_after"].append([42,70])
        c["fleet"]["enrollments"]=[[42,70]]
        self.assertEqual(audit(encode(r+[c]))["status"],"FAIL")

    def test_move_missing_required_cell(self):
        self.bad(lambda r:r[1]["tasks"][0]["graph"]["tiles"].remove([4,2]))

    def test_same_team_handoff_replays_without_reenrollment(self):
        from test_handoff_evidence import fixture as handoff_fixture
        rs=handoff_fixture()
        for i,r in enumerate(rs):
            frame=r["frame"]
            for t in r["tasks"]:
                d=t["operation"]["decision"]
                d.update(team=70,objective=[20,0],objective_radius=3,corridor=6,step=4)
                t["navigation"]["policy"]["team"]=70
                t["navigation"]["sites"]=copy.deepcopy(SITES)+[[2,2]]
                t["graph"]["policy"]["team"]=70
                t["graph"]["tiles"]=copy.deepcopy(TILES)
            r["tasks"].append(task(12,80,r["seq"],frame))
            r["allocations"].append(alloc(12,3,1,[],[],[],"insufficient"))
            closing=[]
            for c in r["calls"]:
                p=[2,2] if c["phase"]=="returning" else [5,2]
                c.update(fleet_team=70,point=p)
                closing.append(reservation(c["actor"],p,"returned"))
            fleet(r,[] if i==0 else [[40,70]],[[40,70]],[[40,70]] if i==0 else [],
                  [fact(40,pos=r["candidates"][0]["pos"])],[],closing)
        res=audit(encode(rs))
        self.assertEqual(res["status"],"PASS",res)
        self.assertEqual(res["transfers"],1)
        self.assertEqual(res["enrolled"],1)

    def test_non_progress_alternative_not_counted(self):
        r=fixture()
        r[1]["tasks"][1]["navigation"]["sites"]=[[4,4]]
        result=audit(encode(r),True)
        self.assertEqual(result["status"],"BLOCKED",result)

    def test_missing_intermediate_tile_blocks_opportunity(self):
        r=fixture();r[1]["tasks"][1]["graph"]["tiles"].remove([4,2])
        self.assertEqual(audit(encode(r),True)["status"],"BLOCKED")


if __name__=="__main__":unittest.main()
