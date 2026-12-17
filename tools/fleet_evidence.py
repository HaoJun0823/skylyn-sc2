#!/usr/bin/env python3
"""Schema 3 multi-Team allocation, tenure and shared endpoint replay.

Core diagnostic assertions only: not full v7 trajectory, physical collisions,
native order drainage, independent production Teams or SC2 acceptance.
"""
import argparse
import copy
import json
import math
import struct
from pathlib import Path
from portfolio_evidence import require,uid,mapping,point,f32
from handoff_evidence import HandoffReplay,dist2,guard
from graph_evidence import segment_tiles

PREFIX="SKYLYN_FLEET "


def team(task):
    return task["operation"]["decision"]["team"]


def reservation(actor,p,source):
    return {"actor":actor,"point":p,"source":source}


def inside(p,d):
    a=point(d["home"]);b=point(d["objective"]);p=point(p)
    dx,dy=b[0]-a[0],b[1]-a[1]
    denom=dx*dx+dy*dy
    if denom<=0:return False
    q=max(0,min(1,((p[0]-a[0])*dx+(p[1]-a[1])*dy)/denom))
    return (p[0]-a[0]-q*dx)**2+(p[1]-a[1]-q*dy)**2<=f32(d["corridor"])**2


class FleetReplay(HandoffReplay):
    schema=3

    def __init__(self):
        super().__init__()
        self.members={}
        self.fleet_policy=None
        self.parallel_team_frames=0
        self.cross_team_alternative_moves=0

    def validate_team_policies(self,policies):
        require(len({p[1]["fixed_base"] for p in policies.values()})==1,
                "fleet spans different fixed bases")
        require(2<=len({p[1]["team"] for p in policies.values()})<=4,"invalid number of Teams")

    def partition(self,task,tasks):
        return team(tasks[task])

    # Fixed schema 3 behavior. Schema 4 overrides these narrow hooks while
    # retaining the same shared endpoint and scope replay.
    def team_limits(self,row,teams,tasks):
        require("rebalance" not in row,"adaptive trace in fixed fleet")
        return {tid:g["max_members"] for tid,g in teams.items()}

    def check_enrolled(self,row,enroll):
        data=row["fleet"]
        require(data["enrollments"]==enroll and mapping(data["members_after"])==self.members,
                "Team quota/identity enrollment mismatch")

    def check_handoff_teams(self,row,tasks):
        for r in row["handoffs"]:
            require(team(tasks[r["from"]])==team(tasks[r["to"]])==self.members.get(r["actor"]),
                    "cross-Team transfer not authorized")

    def prepare_pool(self,row,tasks,candidates,pool):
        data=row["fleet"];parent=uid(data["parent"]);capacity=uid(data["capacity"]);board=data["board"]
        require(board["frame"]==row["frame"] and 1<=f32(board["separation"])<=3,"stale/invalid fleet board")
        teams={}
        for g in data["teams"]:
            tid=uid(g["id"])
            require(tid!=parent and tid not in tasks and tid not in teams and g["parent"]==parent
                    and type(g["priority"]) is int and 0<=g["priority"]<=65535
                    and type(g["max_members"]) is int and 1<=g["max_members"]<=8,"invalid Team grant")
            teams[tid]=g
        require(2<=len(teams)<=4 and sum(g["max_members"] for g in teams.values())<=capacity
                and set(teams)=={team(t) for t in tasks.values()},"fleet capacity/scope mismatch")
        for t in tasks.values():
            d=t["operation"]["decision"]
            require(d["members"]<=teams[team(t)]["max_members"] and f32(d["step"])>=f32(board["separation"]),
                    "task exceeds Team scope")
        policy=(parent,capacity,teams,board["separation"])
        require(self.fleet_policy is None or self.fleet_policy==policy,"fleet policy changed")
        self.fleet_policy=copy.deepcopy(policy)
        require(mapping(data["members_before"])==self.members,"Team enrollment history mismatch")
        limits=self.team_limits(row,teams,tasks)
        reserve=pool-set(self.members)
        enroll=[]
        for tid,g in sorted(teams.items(), key=lambda item:(item[1]["priority"],item[0])):
            count=sum(v==tid for v in self.members.values())
            require(count<=limits[tid],"enrollment exceeds current quota")
            for tag in sorted(reserve)[:limits[tid]-count]:
                self.members[tag]=tid
                reserve.remove(tag)
                enroll.append([tag,tid])
        self.check_enrolled(row,enroll)
        self.check_handoff_teams(row,tasks)
        require(all(c["state"]!="assigned" or self.members.get(tag)==team(tasks[c["assigned"]])
                    for tag,c in candidates.items()),"existing claim belongs to wrong Team")
        pool=super().prepare_pool(row,tasks,candidates,pool)&set(self.members)
        self.tasks=tasks
        self.board=board
        self.sep=f32(board["separation"])
        self.positions={}
        facts={}
        for a in board["actors"]:
            tag=uid(a["actor"]);c=candidates.get(tag)
            require(tag not in facts and tag in self.members and c is not None
                    and c["pos"] is not None and point(c["pos"])==point(a["pos"])
                    and a["order"] in {"idle","move","attack","hold","other"}
                    and (a["order"]=="idle")==c["idle"],"board observation mismatch")
            require((a["order"]=="move")== (a["move_point"] is not None),"invalid observed Move endpoint")
            if a["move_point"] is not None:point(a["move_point"])
            facts[tag]=a;self.positions[tag]=a["pos"]
        require(set(facts)=={tag for tag in self.members if tag in candidates and candidates[tag]["pos"] is not None},
                "enrolled visible member missing from board")
        # At observation time, latest effects are already recorded on old
        # attempts. Validate their authenticity/categories in finish_extension.
        current_effects={ (e["task"],e["actor"],e["admitted_frame"]):e["effect"] for e in row["combat_effects"] }
        opening=[]
        for tag,a in sorted(facts.items()):
            if a["order"]=="move":
                opening.append(reservation(tag,a["move_point"],"observed"))
            elif a["order"]=="idle" and tag in self.leases:
                task,_=self.leases[tag]
                keys=[k for k in self.commands if k[:2]==(task,tag)]
                if keys:
                    key=max(keys,key=lambda k:k[2]);c=self.commands[key]
                    effect=current_effects.get(key,self.effects.get(key,(None,None))[0])
                    if c["sdk_returned"] and c["action"]=="move" and effect!="arrived" and dist2(a["pos"],c["point"])>1:
                        opening.append(reservation(tag,c["point"],"pending"))
        require(board["opening"]==opening,"fleet opening reservation mismatch")
        self.reservations=opening
        self.returned_teams=set()
        self.alternatives=0
        return pool

    def eligible_for(self,tag,task):
        return super().eligible_for(tag,task) and self.members.get(tag)==team(self.tasks[task])

    def commit_actor(self,tag,task,consumed,claims,frame):
        require(self.members.get(tag)==team(self.tasks[task]),"actor assigned to wrong Team")
        super().commit_actor(tag,task,consumed,claims,frame)

    def valid_member(self,tag,task,consumed,expected):
        return self.members.get(tag)==team(self.tasks[task]) and super().valid_member(tag,task,consumed,expected)

    def independent_edge(self, t, actor, endpoint, phase):
        """Narrow positive witness: legal-progress direct edge alternative,
        not proof of full L3 candidate search or causal coordination."""
        d=t["operation"]["decision"]
        a=self.positions[actor]
        if phase not in {"advancing","returning"}:return False
        if tuple(point(endpoint)) not in {tuple(point(p)) for p in t["navigation"]["sites"]}:return False
        goal=d["home"] if phase=="returning" else d["objective"]
        radius=d["home_radius"] if phase=="returning" else d["objective_radius"]
        if not inside(a,d) or not inside(endpoint,d) or dist2(a,goal)<=f32(radius)**2:return False
        if dist2(a,endpoint)<=1 or math.sqrt(dist2(endpoint,goal))+0.25>=math.sqrt(dist2(a,goal)):return False
        tiles=segment_tiles(point(a),point(endpoint),f32(d["step"]))
        return tiles is not None and tiles<=set(map(tuple,t["graph"]["tiles"]))

    def check_call_scope(self,c):
        super().check_call_scope(c)
        tag=c["actor"];tid=team(self.tasks[c["task"]])
        require(c["fleet_team"]==tid and self.members.get(tag)==tid and tag in self.positions,
                "wrong Team-scoped command")
        if c["action"]=="move":
            p=c["point"];point(p)
            t=self.tasks[c["task"]];d=t["operation"]["decision"]
            cells=set(map(tuple,t["graph"]["tiles"]))
            edge=segment_tiles(point(self.positions[tag]),point(p),f32(d["step"]))
            require(edge is not None and edge<=cells and inside(self.positions[tag],d) and inside(p,d),
                    "fleet Move lacks supported local edge")
            if c.get("recovery") is not None:
                look=c["recovery"]["lookahead"]
                edge2=segment_tiles(point(p),point(look),f32(d["step"]))
                require(edge2 is not None and edge2<=cells and inside(look,d),"fleet recovery lookahead unsupported")
            require(all(other==tag or dist2(pos,p)>=self.sep**2 for other,pos in self.positions.items())
                    and all(r["actor"]==tag or dist2(r["point"],p)>=self.sep**2 for r in self.reservations),
                    "shared endpoint conflict")
            if c["sdk_returned"]:
                # Require an earlier *other Team* returned endpoint that is
                # also a direct legal alternative for this actor, not merely
                # two unrelated moves on opposite sides of the map.
                if any(r["source"]=="returned" and self.members.get(r["actor"])!=tid
                       and dist2(r["point"],p)>=self.sep**2
                       and self.independent_edge(self.tasks[c["task"]],tag,r["point"],c["phase"])
                       for r in self.reservations):
                    self.alternatives+=1
                self.reservations.append(reservation(tag,p,"returned"))
        if c["sdk_returned"]:self.returned_teams.add(tid)

    def finish_extension(self,row,tasks,candidates):
        super().finish_extension(row,tasks,candidates)
        require(self.board["closing"]==self.reservations,"fleet closing reservation mismatch")
        self.parallel_team_frames+=int(len(self.returned_teams)>=2)
        self.cross_team_alternative_moves+=self.alternatives

    def summary(self):
        result=super().summary()
        result.update(teams=len(self.fleet_policy[2]),enrolled=len(self.members),
                      parallel_team_frames=self.parallel_team_frames,
                      cross_team_alternative_moves=self.cross_team_alternative_moves,
                      scope="Team partitions, tenure and endpoint evidence only; not native collision or causal proof")
        return result


def audit(lines,require_coordination=False):
    r=FleetReplay()
    try:
        for line in lines:
            if line.startswith(PREFIX):r.check(json.loads(line[len(PREFIX):]))
        result=r.summary()
        if require_coordination and (not r.parallel_team_frames or not r.cross_team_alternative_moves):
            result.update(status="BLOCKED",reason="no parallel Team-return evidence with cross-Team direct-edge alternative")
        return result
    except (ValueError,KeyError,TypeError,OverflowError,struct.error,AttributeError,IndexError) as exc:
        return {"status":"FAIL","reason":str(exc),"accepted_frames":r.seq}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("log",type=Path)
    p.add_argument("--require-coordination",action="store_true")
    args=p.parse_args()
    with args.log.open(encoding="utf-8") as src:result=audit(src,args.require_coordination)
    print(json.dumps(result,indent=2))
    return {"PASS":0,"FAIL":1,"BLOCKED":2}[result["status"]]


if __name__=="__main__":
    raise SystemExit(main())
