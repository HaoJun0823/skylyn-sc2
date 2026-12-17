"""Trace v7 independent cell-edge and endpoint coordination replay.
Recorded tiles are current L0 assertions, not authenticated native routes.
"""
import math
EPS=1e-5
MAX_TILES=2048
MAX_TILE=4095


def segment_tiles(a,b,step):
    """Closed-cell supercover: exact slab intersection, no diagonal corner cut."""
    if (not 0<=step<=6 or math.dist(a,b)>step+EPS or
            any(v<0 or v>MAX_TILE+1 for v in (*a,*b))):
        return None
    ax,ay=a
    bx,by=b
    out=set()
    for x in range(math.floor(min(ax,bx))-1,math.floor(max(ax,bx))+1):
        for y in range(math.floor(min(ay,by))-1,math.floor(max(ay,by))+1):
            lo,hi=0.,1.
            for cell,src,delta in ((x,ax,bx-ax),(y,ay,by-ay)):
                if delta==0:
                    if not cell<=src<=cell+1:
                        break
                else:
                    t,u=(cell-src)/delta,(cell+1-src)/delta
                    lo,hi=max(lo,min(t,u)),min(hi,max(t,u))
                    if lo>hi+1e-9:
                        break
            else:
                if not (0<=x<=MAX_TILE and 0<=y<=MAX_TILE):
                    return None
                out.add((x,y))
    return out or None


class GraphReplay:
    def __init__(self):
        self.policy=None
        self.tick=0
        self.last={}
        self.effects={}
        self.waits={}
        self.previous_phase=None
        self.moves=set()
        self.progress=set()
        self.coordination_candidates=set()
        self.coordination_progress=set()

    def check(self,row,counts,history,*,require,fields,uint,array):
        g=row["graph"]
        a=row["operation"]
        n=row["navigation"]
        d=a["decision"]
        frame,phase=row["frame"],a["phase"]
        fields(g,"policy","tick","frame","tiles","actors","opening","closing")
        policy=g["policy"]
        fields(policy,"task","team","separation")
        sep=policy["separation"]
        require(uint(policy["task"],"graph task",minimum=1)==d["id"]
                and uint(policy["team"],"graph team",minimum=1)==d["team"]
                and type(sep) in (int,float) and math.isfinite(sep)
                and 1<=sep<=3 and sep<=d["step"],"invalid graph grant")
        require(self.policy is None or self.policy==policy,"graph grant changed")
        self.policy=policy
        self.tick+=1
        require(uint(g["tick"],"graph tick")==self.tick and uint(g["frame"],"graph frame")==frame,
                "stale graph snapshot or rotation tick")

        def point(p):
            require(type(p) is list and len(p)==2 and all(type(v) in (int,float)
                and math.isfinite(v) and abs(v)<=3.4028235e38 for v in p),"invalid graph point")
            return tuple(p)

        home,obj=point(d["home"]),point(d["objective"])
        stride=d["step"]
        goal=home if phase=="returning" else obj
        radius=d["home_radius"] if phase=="returning" else d["objective_radius"]
        leg="return" if phase=="returning" else "out"

        def scope(p):
            dx,dy=obj[0]-home[0],obj[1]-home[1]
            t=max(0,min(1,((p[0]-home[0])*dx+(p[1]-home[1])*dy)/(dx*dx+dy*dy)))
            return math.dist(p,(home[0]+t*dx,home[1]+t*dy))<=d["corridor"]+EPS

        actors={}
        for m in array(g["actors"]):
            fields(m,"actor","point")
            tag=uint(m["actor"],"graph Actor",minimum=1)
            require(tag not in actors,"duplicate graph Actor")
            actors[tag]=point(m["point"])
        require(set(actors)==set(row["observed_zealots"]),"graph Actor observations mismatch")
        members={m["tag"]:m for m in a["members"]}
        for t,m in members.items():
            require((m["pos"] is not None)==(t in actors) and
                    (m["pos"] is None or point(m["pos"])==actors[t]),"graph member position mismatch")

        tiles=set()
        legal_positions=[p for p in actors.values() if scope(p)]
        require(len(array(g["tiles"]))<=MAX_TILES,"graph tile cap exceeded")
        for tile in g["tiles"]:
            require(type(tile) is list and len(tile)==2,"invalid graph tile")
            x,y=(uint(v,"graph tile",maximum=MAX_TILE) for v in tile)
            require((x,y) not in tiles and any(abs(x+.5-p[0])<=stride*2+3+EPS
                    and abs(y+.5-p[1])<=stride*2+3+EPS for p in legal_positions),
                    "duplicate or nonlocal graph tile")
            tiles.add((x,y))

        def edge(p,q):
            cells=segment_tiles(p,q,stride)
            return cells is not None and cells<=tiles

        def res(t,p,source):
            return dict(actor=t,point=list(p),source=source)

        def reservations(v):
            result=[]
            for r in array(v):
                fields(r,"actor","point","source")
                t=uint(r["actor"],"reservation Actor",minimum=1)
                require(t in members and r["source"] in ("observed","pending","returned"),
                        "invalid endpoint reservation")
                result.append(res(t,point(r["point"]),r["source"]))
            return result

        # Recompute opening on this observation, including observable foreign
        # Move endpoints (advisory only) and unresolved returned Move on Idle.
        for e in row["combat_effects"]:
            key=(e["actor"],e["admitted_frame"])
            self.effects[key]=e["effect"]
            if key in self.moves and e["action"]=="move":
                self.progress.add(key[0])
                if key in self.coordination_candidates:
                    self.coordination_progress.add(key[0])
        orders={r["actor"]:point(r["point"]) for r in n["move_orders"]}
        opening=[]
        for t,m in sorted(members.items()):
            if t not in actors:
                continue
            if m["order"]=="move":
                require(t in orders,"graph observed Move lacks endpoint")
                opening.append(res(t,orders[t],"observed"))
            elif m["order"]=="idle":
                old=self.last.get(t)
                if (old and old["sdk_returned"] and old["action"]=="move"
                        and self.effects.get((t,old["frame"]))!="arrived"
                        and math.dist(actors[t],point(old["point"]))>1+EPS):
                    opening.append(res(t,point(old["point"]),"pending"))
        require(reservations(g["opening"])==opening,"opening reservation mismatch")
        closing=opening.copy()
        roster=sorted(members)
        if roster:
            k=(self.tick-1)%len(roster)
            roster=roster[k:]+roster[:k]
        calls=[c for c in row["calls"] if c["kind"]=="combat"]
        require([c["actor"] for c in calls]==[t for t in roster if any(c["actor"]==t for c in calls)],
                "graph Actor rotation order contradicted")
        sites=[point(p) for p in n["sites"]]

        def free(t,p):
            return (not any(t!=u and u in actors and math.dist(p,actors[u])<sep-EPS for u in members)
                    and not any(t!=r["actor"] and math.dist(p,point(r["point"]))<sep-EPS for r in closing))

        def excluded(t,p):
            return any(math.dist(p,via)<=1+EPS or
                        (blocked is not None and math.dist(p,blocked)<=1+EPS)
                        for via,blocked in history[(t,leg)])

        def direct(t,p):
            src=actors[t]
            return (math.dist(src,goal)>radius and math.dist(src,p)>1+EPS and scope(p)
                    and math.dist(p,goal)+.25<math.dist(src,goal)-EPS
                    and not excluded(t,p) and edge(src,p))

        # Include no-command Actors in rotated order when verifying waits:
        # a later actor cannot use a reservation emitted by a later call.
        blocks={b["actor"]:b["reason"] for b in n["blocks"]}
        by_actor={c["actor"]:c for c in calls}
        waits={}
        for t in roster:
            c=by_actor.get(t)
            reason=blocks.get(t)
            if reason in ("peer_conflict","peer_timeout"):
                require(t in actors and c is None and phase in ("advancing","engaging","returning")
                        and any(math.dist(actors[t],p)>1+EPS and edge(actors[t],p)
                                and not free(t,p) for p in sites),"peer wait lacks observed endpoint conflict")
                old=self.waits.get(t)
                since=old[1] if old and old[0]==phase else frame
                if reason=="peer_timeout":
                    require(old is not None and old[0]==phase and frame-since>=d["feedback_timeout"]
                            and members[t]["status"]=="paused","peer timeout lacks consecutive wait history")
                    counts["graph_peer_timeouts"]+=1
                else:
                    require(frame-since<d["feedback_timeout"] and members[t]["status"]=="active",
                            "peer wait exceeded timeout or inactive")
                    waits[t]=(phase,since)
                    counts["graph_peer_waits"]+=1
            if c is None:
                continue
            if c["action"]=="move":
                src,p=actors[t],point(c["point"])
                require(edge(src,p),"graph Move lacks complete cell edge")
                require(free(t,p),"graph Move conflicts with peer endpoint")
                rec=c["recovery"]
                if rec is not None:
                    look=point(rec["lookahead"])
                    require(p==look or edge(p,look),"graph recovery lacks lookahead cell edge")
                    if rec["trigger"]=="no_route":
                        require(not any(direct(t,q) for q in sites),
                                "graph no-route recovery had a terrain-supported direct edge")
                # A visible coordination opportunity, not causal proof of
                # avoidance: a rejected-by-reservation terrain alternative,
                # or a preceding consecutive peer wait in this phase.
                opportunity=(c["target"] is None and rec is None and phase in ("advancing","returning")
                             and any(direct(t,q) and not free(t,q) for q in sites))
                prior=self.waits.get(t)
                opportunity=opportunity or (prior is not None and prior[0]==phase)
                if c["sdk_returned"]:
                    self.moves.add((t,frame))
                    closing.append(res(t,p,"returned"))
                    if opportunity:
                        self.coordination_candidates.add((t,frame))
                        counts["graph_coordination_calls"]+=1
                counts["graph_move_calls"]+=1
            self.last[t]=c
        require(reservations(g["closing"])==closing,"closing reservation mismatch")
        self.waits=waits
        self.previous_phase=phase
        counts["graph_progress_actors"]=len(self.progress)
        counts["graph_coordination_progress_actors"]=len(self.coordination_progress)
