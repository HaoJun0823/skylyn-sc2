"""Trace v6: replay limited local recovery, separate from mission success.
Site eligibility is a recorded L0 assertion, not authenticated host geometry.
"""
import math
from collections import defaultdict
EPS = 1e-5


class NavigationReplay:
    def __init__(self):
        self.policy = None
        self.history = defaultdict(list)
        self.latest = {}
        self.progress = {}
        self.last_effect = {}
        self.pending = {}
        self.recovered = set()
        self.previous_phase = None
        self.wait_since = {}

    def check(self, row, counts, *, require, fields, uint, array):
        n = row["navigation"]
        a = row["operation"]
        d = a["decision"]
        frame, phase = row["frame"], a["phase"]
        fields(n, "policy", "sites", "move_orders", "blocks")
        policy = n["policy"]
        fields(policy, "task", "team", "max_attempts", "max_backtrack")
        require(uint(policy["task"], "navigation task", minimum=1) == d["id"]
                and uint(policy["team"], "navigation team", minimum=1) == d["team"],
                "navigation grant task/team mismatch")
        limit = uint(policy["max_attempts"], "navigation attempt cap", minimum=1, maximum=4)
        back = policy["max_backtrack"]
        require(type(back) in (int,float) and math.isfinite(back) and 0 <= back <= d["step"],
                "invalid recovery backtrack grant")
        require(self.policy is None or self.policy == policy, "navigation grant changed")
        self.policy = policy

        def point(p):
            require(type(p) is list and len(p) == 2 and all(
                type(v) in (int,float) and math.isfinite(v) and abs(v) <= 3.4028235e38 for v in p),
                "invalid navigation point")
            return tuple(p)

        def near(p,q):
            return math.dist(p,q) <= 1+EPS

        home,obj = point(d["home"]),point(d["objective"])
        stride = d["step"]
        goal = home if phase == "returning" else obj
        radius = d["home_radius"] if phase == "returning" else d["objective_radius"]

        def scope(p):
            dx,dy=obj[0]-home[0],obj[1]-home[1]
            t=max(0,min(1,((p[0]-home[0])*dx+(p[1]-home[1])*dy)/(dx*dx+dy*dy)))
            return math.dist(p,(home[0]+t*dx,home[1]+t*dy)) <= d["corridor"]+EPS

        sites = {point(p) for p in array(n["sites"])}
        require(len(n["sites"]) <= 256 and all(scope(p) for p in sites), "invalid navigation site window")
        members={m["tag"]:m for m in a["members"]}
        orders={}
        for order in array(n["move_orders"]):
            fields(order,"actor","point")
            actor=uint(order["actor"],"navigation order Actor",minimum=1)
            require(actor in members and actor not in orders and members[actor]["order"]=="move",
                    "navigation move order mismatch")
            orders[actor]=point(order["point"])
        require(set(orders)=={t for t,m in members.items() if m["order"]=="move"},
                "navigation move order point missing")

        # The v4/v5 replayers separately validate effect identity and geometry.
        for e in row["combat_effects"]:
            key=(e["actor"],e["admitted_frame"])
            self.progress[key]=frame
            self.last_effect[key]=e["effect"]
            if key in self.pending and e["action"]=="move":
                self.pending[key]["effect"]=True
        # Observation of progress beyond the starting distance can occur on
        # the arrival/phase transition frame; never after terminal retirement.
        for key, r in self.pending.items():
            if key in self.recovered or not r["effect"] or self.previous_phase in ("finished","paused","cancelled"):
                continue
            m=members.get(key[0],{})
            if (m.get("pos") is not None and m.get("status") in ("active","released")
                    and ((r["leg"]=="out" and phase in ("advancing","engaging"))
                         or (r["leg"]=="return" and phase in ("returning","finished")))
                    and math.dist(point(m["pos"]),r["goal"])+0.25 < r["start"]+EPS):
                self.recovered.add(key)

        leg="return" if phase=="returning" else "out"
        def excluded(actor,p):
            return any(near(p,via) or (blocked is not None and near(p,blocked))
                       for via,blocked in self.history[(actor,leg)])
        for c in array(row["calls"]):
            rec=c["recovery"]
            if c["kind"]!="combat":
                require(rec is None, "noncombat recovery witness")
                continue
            actor=c["actor"]
            require(actor in members, "navigation call lacks member")
            m=members[actor]
            last=self.latest.get(actor)
            key=(actor,frame)
            if c["action"]=="move":
                via=point(c["point"])
                require(via in sites, "move missing current visible endpoint assertion")
                if c["target"] is None:
                    require(not excluded(actor,via), "move reused quarantined navigation endpoint")
            if rec is not None:
                fields(rec,"trigger","lookahead","prior_frame","blocked")
                require(c["action"]=="move" and c["target"] is None and
                        phase in ("advancing","returning"), "recovery outside navigation phase")
                src=point(m["pos"])
                look=point(rec["lookahead"])
                require(scope(src) and scope(via) and scope(look) and look in sites
                        and not excluded(actor,look)
                        and not near(src,via) and math.dist(src,via)<=stride+EPS
                        and math.dist(via,look)<=stride+EPS
                        and (via==look or not near(via,look))
                        and math.dist(src,goal)>radius-EPS
                        and math.dist(via,goal)<=math.dist(src,goal)+back+EPS
                        and math.dist(look,goal)+0.25<=math.dist(src,goal)+EPS,
                        "recovery geometry or lookahead invalid")
                prior_key=(actor,last["frame"]) if last else None
                if last:
                    require(frame-last["frame"]>=d["min_interval"], "recovery interval violated")
                blocked=None
                if rec["trigger"]=="no_route":
                    require(rec["prior_frame"] is None and rec["blocked"] is None and via!=look
                            and m["order"]=="idle" and
                            (not last or prior_key in self.last_effect),
                            "no-route recovery bypassed unresolved or foreign order")
                    require(row["v"]==7 or not any(not excluded(actor,p) and not near(src,p)
                                    and math.dist(src,p)<=stride+EPS
                                    and math.dist(p,goal)+0.25<math.dist(src,goal)-EPS
                                    for p in sites), "no-route recovery had a direct endpoint")
                elif rec["trigger"]=="stalled":
                    blocked=point(rec["blocked"])
                    require(last is not None and last["action"]=="move"
                            and uint(rec["prior_frame"],"prior recovery frame")==last["frame"]
                            and blocked==point(last["point"]) and not near(src,blocked)
                            and self.last_effect.get(prior_key)!="arrived"
                            and frame-self.progress.get(prior_key,last["frame"])>=d["feedback_timeout"]
                            and (m["order"]=="idle" or m["order"]=="move"
                                 and math.dist(orders[actor],blocked)<=0.125+EPS)
                            and not near(via,blocked) and not near(look,blocked),
                            "stalled recovery lacks expired associated move")
                else:
                    raise ValueError("invalid recovery trigger")
                h=self.history[(actor,leg)]
                require(len(h)<limit, "recovery budget exceeded")
                h.append((via,blocked))
                counts["navigation_calls"]+=1
                counts["navigation_"+rec["trigger"]]+=1
                if c["sdk_returned"]:
                    counts["navigation_returned"]+=1
                    self.pending[key]={"leg":leg,"goal":goal,"start":math.dist(src,goal),"effect":False}
            if c["sdk_returned"]:
                self.latest[actor]=c
        waits={}
        seen_blocks=set()
        returned={c["actor"] for c in row["calls"] if c["kind"]=="combat" and c["sdk_returned"]}
        no_calls={c["actor"] for c in row["calls"] if c["kind"]=="combat" and not c["sdk_returned"]}
        for block in array(n["blocks"]):
            fields(block,"actor","reason")
            actor=uint(block["actor"],"blocked navigation Actor",minimum=1)
            reason=block["reason"]
            require(actor in members and actor not in seen_blocks and actor not in returned
                    and reason in ("invalid_decision","unauthorized","stale","inactive","base_unavailable",
                        "no_members","deadline","unknown_ability","ability_unavailable","foreign_order",
                        "no_site","target_unavailable","outside_scope","awaiting_feedback","effect_unconfirmed",
                        "attempt_limit","sdk_not_called","recovery_budget","route_timeout",
                        *(("peer_conflict","peer_timeout") if row["v"]==7 else ())),
                    "invalid navigation block observation")
            seen_blocks.add(actor)
            require((reason=="sdk_not_called")== (actor in no_calls), "navigation no-call block mismatch")
            old_wait=self.wait_since.get(actor)
            if reason=="no_site" and phase in ("advancing","returning"):
                since=old_wait[1] if old_wait and old_wait[0]==phase else frame
                require(frame-since<d["feedback_timeout"],"navigation no-site wait exceeded timeout")
                waits[actor]=(phase,since)
            if reason=="route_timeout":
                require(old_wait is not None and old_wait[0]==phase and
                        phase in ("advancing","returning") and frame-old_wait[1]>=d["feedback_timeout"]
                        and members[actor]["status"]=="paused", "route timeout lacks observed waiting history")
                counts["navigation_route_timeouts"]+=1
            if reason=="recovery_budget":
                require(phase in ("advancing","returning") and len(self.history[(actor,leg)])>=limit
                        and members[actor]["status"]=="paused", "recovery budget exhaustion lacks history")
                counts["navigation_budget_exhaustions"]+=1
        require(no_calls <= seen_blocks,"missing navigation no-call block")
        self.wait_since=waits
        counts["navigation_observed_effects"]=sum(r["effect"] for r in self.pending.values())
        counts["navigation_recovered"]=len(self.recovered)
        counts["navigation_recovered_actors"]=len({k[0] for k in self.recovered})
        self.previous_phase=phase
