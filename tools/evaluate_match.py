"""Evaluate complete standard match logs. Calls/intent are not native effects."""
import argparse
import collections
import json
import pathlib
import re
import statistics
import math

FIELDS = re.compile(r"(\w+)=([^\s]*)")
MACRO = re.compile(r"job=(\w+(?:\(\w+\))?) state=(\w+)")
SKILL = re.compile(r"skill=(\w+) evidence=(\w+)")
GOAL = re.compile(r"goal=(\w+)")
SKILL_CALL = re.compile(r"action: Skill\((\w+),")
VERSIONS = {"beta-1.0-candidate", "beta-1.0-rc1", "beta-1.0-rc2", "beta-1.0-rc3","beta-1.0-rc4","beta-1.0-rc5","beta-1.0-rc6","beta-1.0-rc7","beta-1.0-rc8","beta-1.0-rc9"}
RECEIPT_VERSIONS = {"beta-1.0-rc1", "beta-1.0-rc2", "beta-1.0-rc3","beta-1.0-rc4","beta-1.0-rc5","beta-1.0-rc6","beta-1.0-rc7","beta-1.0-rc8","beta-1.0-rc9"}

PAIRED_STRATEGY={"beta-1.0-rc4","beta-1.0-rc5","beta-1.0-rc6","beta-1.0-rc7","beta-1.0-rc8","beta-1.0-rc9"}
PAIRED_ECON={"beta-1.0-rc5","beta-1.0-rc6","beta-1.0-rc7","beta-1.0-rc8","beta-1.0-rc9"}
PAIRED_COMPOSITION={"beta-1.0-rc6","beta-1.0-rc7","beta-1.0-rc8","beta-1.0-rc9"}
PAIRED_TACTICAL={"beta-1.0-rc7","beta-1.0-rc8","beta-1.0-rc9"}
PAIRED_INTEL={"beta-1.0-rc8","beta-1.0-rc9"}
PAIRED_CAMPAIGN={"beta-1.0-rc9"}
CAMPAIGN_NUMS=("control_cells","home_ground","home_support","expansion_ground","scout_air_risk","target_ground","target_air","target_support","raid_ground","raid_air","threatened_bases","direct_risk","selected_risk","searched","deferred_targets","deferred_scouts","scout_age","defensive_fighters","ready_fighters","delegated_fighters","delegated_defense","delegated_main","delegated_raid","delegated_scout_fighters","delegated_other","scout_actors")
CAMPAIGN_FLAGS=("local_threat","emergency","detour","target_deferred","scout_deferred")
INTEL_NUMS=("terrain_tiles","bases_current","bases_stale","base_credit","production_current","production_stale","tech_current","tech_stale","air_signal","robotics_signal","gateway_signal","templar_signal","cloak_signal","surveyed","surveyed_complete","narrow","uphill","secondary_quota")
INTEL_FLAGS=("enemy_growth","expansion_active","survey_complete","scout_air","target_current","hold","defensive_terrain")
TACTICAL_COUNTERS=("shot_calls","maneuver_calls","skill_calls","focus_preferences","skill_conflicts")
TACTICAL_FIELDS=("assessed","threatened","withdrawing","recovering","field_engaged","field_isolated","missing","missing_weight","workers_missing","bases_missing","ambiguous")+TACTICAL_COUNTERS
COMPOSITION_FIELDS=("current","stale","air_weight","ground_weight","route_m","route_g","budget_m","budget_g","budget_supply","planned_supply","routes","ground_ready","air_ready")
DIFFICULTIES={"VeryEasy","Easy","Medium","MediumHard","Hard","Harder","VeryHard"}
ECON_FIELDS=("income_m","income_g","productive","mineral_slots","gas_slots","gas_assigned","gas_target",
             "worker_target","production_ready","production_idle","gas_transfers","mineral_transfers",
             "budget_m","budget_g","enemy_air","enemy_armored_ground","enemy_light_ground","enemy_cloak_seen","gas_buffer","unknown_order_sentinels")

def parse(path):
    p = pathlib.Path(path)
    data = {"file": str(p), "config": {}, "config_count": 0, "starts": 0, "ends": 0,
            "start_version": None, "process_markers": 0, "process_exit": None, "provenance": {},
            "native_errors": {}, "protocol_violations": 0,
            "result": "Incomplete", "facts": 0, "last_frame": 0,
            "peaks_ready": {}, "first_ready_frame": {}, "upgrades": [],
            "peaks_temporary": {}, "first_temporary_frame": {},
            "peaks": {}, "phase_samples": {}, "tasks": {}, "skills": {},
            "skill_calls": {}, "goals_assigned": {}, "sdk_returned": 0,
            "sdk_denied": 0, "rejected_observations": 0,
            "supply_block_samples": 0, "native_error_samples": 0,
            "callback_us": {}, "stage_us": {}, "commitments": {}, "commitment_transitions": {},
            "order_progress": {}, "assignment_releases": {}, "macro_links": 0,
            "strategy_samples": 0, "objective_samples": {}, "cohort_assembling_samples": 0,
            "strategy_estimate_peaks": {}, "economy_samples":0,"economy_income_known_samples":0,"economy_peaks":{},
            "economy_focus_samples":{},"composition_samples":0,"composition_active_samples":0,
            "coverage_known_samples":0,"coverage_min_current":None,"nominal_known_samples":0,"composition_peaks":{},
            "campaign_samples":0,"campaign_peaks":{},"campaign_flags":{},"spend_posture_samples":{},"intel_samples":0,"intel_peaks":{},"intel_flags":{},"scout_samples":{},"approach_samples":{},"target_role_samples":{},"tactical_samples":0,"tactical_peaks":{},"tactical_counters":{},"tactical_final":{},"combat_recovery_samples":0,"economy_recovery_samples":0,
            "specialist_samples":{},"composition_target_peaks":{},"composition_gap_peaks":{},
            "expansion_projects":{},"area_conflicts":0,"transfer_allocations":{"to_gas":0,"to_minerals":0}, "warnings": []}
    upgrades, callbacks = set(), []
    native_errors = collections.Counter()
    saw_end = False
    stage_samples = collections.defaultdict(list)
    transitions, progress, releases = (collections.Counter() for _ in range(3))
    links, accepted = {}, set()
    objectives=collections.Counter()
    strategy_frames,fact_frames,econ_frames,transfer_frames,composition_frames,tactical_frames=set(),set(),set(),set(),set(),set()
    intel_frames=set(); intel_flags=collections.Counter(); scout_samples=collections.Counter(); approach_samples=collections.Counter(); target_roles=collections.Counter()
    campaign_frames=set(); campaign_flags=collections.Counter(); posture_samples=collections.Counter(); intel_scopes={}; campaign_scopes={}
    last_tactical_frame=-1
    specialists=collections.Counter()
    focus_samples=collections.Counter()
    phases, goals, calls, skills, tasks = (collections.Counter() for _ in range(5))
    def peak(key, value):
        data["peaks"][key] = max(data["peaks"].get(key, 0), value)
    for line in p.read_text(encoding="utf-8", errors="replace").splitlines():
        if "SKYLYN_MATCH_" not in line:
            continue
        line = line[line.index("SKYLYN_MATCH_"):]
        marker, _, rest = line.partition(" ")
        fields = dict(FIELDS.findall(rest))
        if fields.get("frame", "").isdigit():
            data["last_frame"] = max(data["last_frame"], int(fields["frame"]))
        if marker == "SKYLYN_MATCH_PROVENANCE":
            if data["provenance"] or data["config_count"]: data["protocol_violations"] += 1
            data["provenance"] = fields
        elif marker == "SKYLYN_MATCH_CONFIG":
            data["config_count"] += 1
            if data["starts"] or saw_end: data["protocol_violations"] += 1
            data["config"] = fields
            if " map=" in rest: data["config"]["map"] = rest.split(" map=", 1)[1]
        elif marker == "SKYLYN_MATCH_START":
            data["starts"] += 1
            data["start_version"] = fields.get("version")
            if data["config_count"] != 1 or saw_end: data["protocol_violations"] += 1
        elif marker == "SKYLYN_MATCH_END":
            if data["starts"] != 1 or saw_end: data["protocol_violations"] += 1
            data["ends"] += 1
            saw_end = True
            data["result"] = fields.get("result", "Undecided")
            data["end_unresolved"] = fields.get("unresolved")
            if data["start_version"] in PAIRED_TACTICAL:
                try:
                    totals={k:int(fields[k]) for k in TACTICAL_COUNTERS}
                    if any(totals[k]<data["tactical_counters"].get(k,0) for k in TACTICAL_COUNTERS):raise ValueError()
                    data["tactical_final"]=totals
                except (KeyError,ValueError):data["protocol_violations"]+=1
        elif marker == "SKYLYN_MATCH_PROCESS":
            data["process_markers"] += 1
            try: data["process_exit"] = int(fields["exit_code"])
            except (KeyError, ValueError): data["protocol_violations"] += 1
        elif marker == "SKYLYN_MATCH_NATIVE_ERROR":
            native_errors[fields.get("result","Unknown")] += 1
        elif marker == "SKYLYN_MATCH_STRATEGY":
            try:
                if data["starts"]!=1 or saw_end: raise ValueError()
                kind=fields["objective"]
                if kind not in ("None","VisibleStructure","RememberedStructure","VisibleContact","MapStart","MapExpansion","MapSweep"): raise ValueError()
                nums={k:int(fields[k]) for k in ("force","visible_force","air_pressure","dry_confirmed","productive_target","search_points","cohort_main","cohort_near","cohort_quorum")}
                if min(nums.values())<0: raise ValueError()
                if nums["cohort_near"]>nums["cohort_main"] or nums["cohort_quorum"]>nums["cohort_main"] or (nums["cohort_main"]>0 and nums["cohort_quorum"]==0): raise ValueError()
                assembling=fields["assembling"]
                if assembling not in ("true","false") or (assembling=="true")!=(nums["cohort_near"]<nums["cohort_quorum"]): raise ValueError()
                frame=int(fields["frame"])
                if frame<0 or frame in strategy_frames: raise ValueError()
                strategy_frames.add(frame)
                data["strategy_samples"]+=1;objectives[kind]+=1
                if assembling=="true": data["cohort_assembling_samples"]+=1
                for k,n in nums.items():
                    data["strategy_estimate_peaks"][k]=max(n,data["strategy_estimate_peaks"].get(k,0))
            except (KeyError,ValueError): data["protocol_violations"]+=1
        elif marker == "SKYLYN_MATCH_ECON":
            try:
                if data["starts"]!=1 or saw_end: raise ValueError()
                frame=int(fields["frame"])
                nums={k:int(fields[k]) for k in ECON_FIELDS}
                if frame<0 or frame in econ_frames or min(nums.values())<0: raise ValueError()
                if nums["production_idle"]>nums["production_ready"]: raise ValueError()
                known=fields["income_known"]
                if known not in ("true","false") or known=="false" and (nums["income_m"] or nums["income_g"]): raise ValueError()
                for k in ("mineral_remaining","gas_remaining"):
                    value=fields[k]
                    if value!="None":
                        match=re.fullmatch(r"Some\(([0-9]+)\)",value)
                        if not match:raise ValueError()
                        nums[k]=int(match[1])
                focus=fields["focus"]
                if focus not in ("General","Robotics","Air","Templar"): raise ValueError()
                econ_frames.add(frame)
                data["economy_samples"]+=1
                data["economy_income_known_samples"]+=int(known=="true")
                focus_samples[focus]+=1
                for k,n in nums.items():
                    if k.startswith("income_") and known=="false":continue
                    data["economy_peaks"][k]=max(data["economy_peaks"].get(k,0),n)
            except (KeyError,ValueError):data["protocol_violations"]+=1
        elif marker == "SKYLYN_MATCH_INTEL":
            try:
                if data["starts"]!=1 or saw_end:raise ValueError()
                frame=int(fields["frame"])
                nums={k:int(fields[k]) for k in INTEL_NUMS}
                score=int(fields["expansion_score"])
                if frame<0 or frame in intel_frames or min(nums.values())<0:raise ValueError()
                if nums["terrain_tiles"]>512*512 or nums["base_credit"]>100*(nums["bases_current"]+nums["bases_stale"]) or nums["surveyed_complete"]>nums["surveyed"]:raise ValueError()
                flags={k:fields[k] for k in INTEL_FLAGS}
                if any(v not in ("true","false") for v in flags.values()):raise ValueError()
                def optional(k):
                    value=fields[k]
                    if value=="None":return None
                    match=re.fullmatch(r"Some\(([0-9]+)\)",value)
                    if not match:raise ValueError()
                    return int(match[1])
                survey_age=optional("survey_age"); survey_minerals=optional("survey_minerals")
                expansion_route=optional("expansion_route"); route_cost=optional("approach_cost")
                if (survey_age is None)!=(survey_minerals is None) or flags["survey_complete"]=="true" and survey_age is None:raise ValueError()
                if flags["expansion_active"]=="false" and (survey_age is not None or expansion_route is not None or score!=0):raise ValueError()
                if flags["enemy_growth"]=="true" and not nums["bases_current"]:raise ValueError()
                scout=fields["scout"]; approach=fields["approach"]; role=fields["target_role"]
                if scout not in ("None","OwnExpansion","EnemyStart","RefreshBase","RefreshProduction","EnemyExpansion","Sweep"):raise ValueError()
                if approach not in ("Unknown","Ground","Disconnected","AirOnly"):raise ValueError()
                if role not in ("Other","Base","Gateway","Robotics","Air","Templar","Cloak","Tech","Defense"):raise ValueError()
                if (approach=="Ground")!=(route_cost is not None) or nums["narrow"]>21 or nums["uphill"]>20:raise ValueError()
                if approach!="Ground" and (nums["narrow"] or nums["uphill"] or flags["hold"]=="true"):raise ValueError()
                if scout=="None" and flags["scout_air"]=="true":raise ValueError()
                intel_frames.add(frame);data["intel_samples"]+=1
                intel_scopes[frame]=(approach,flags["hold"],scout,flags["expansion_active"],nums["secondary_quota"])
                scout_samples[scout]+=1;approach_samples[approach]+=1;target_roles[role]+=1
                for k,v in flags.items():intel_flags[k]+=int(v=="true")
                for k,n in nums.items():data["intel_peaks"][k]=max(n,data["intel_peaks"].get(k,0))
            except (KeyError,ValueError):data["protocol_violations"]+=1
        elif marker == "SKYLYN_MATCH_CAMPAIGN":
            try:
                if data["starts"]!=1 or saw_end:raise ValueError()
                frame=int(fields["frame"]);nums={k:int(fields[k]) for k in CAMPAIGN_NUMS}
                if frame<0 or frame in campaign_frames or min(nums.values())<0:raise ValueError()
                flags={k:fields[k] for k in CAMPAIGN_FLAGS}
                if any(v not in ("true","false") for v in flags.values()):raise ValueError()
                posture=fields["posture"]
                if posture not in ("Balanced","Growth","Technology","Reinforce","Recovery","Emergency"):raise ValueError()
                if flags["local_threat"]=="true" and (flags["emergency"]=="true" or nums["threatened_bases"]!=1 or posture!="Reinforce"):raise ValueError()
                if posture=="Emergency" and flags["emergency"]!="true":raise ValueError()
                if nums["control_cells"]>1025**2 or nums["searched"]>1800 or nums["deferred_targets"]>64 or nums["deferred_scouts"]>64 or nums["scout_age"]>1792:raise ValueError()
                if any(nums[k]>65535 for k in ("home_ground","home_support","expansion_ground","scout_air_risk","target_ground","target_air","target_support","raid_ground","raid_air")):raise ValueError()
                if flags["detour"]=="true":
                    if nums["searched"]==0 or nums["direct_risk"]<40 or nums["selected_risk"]*5>nums["direct_risk"]*4 or nums["selected_risk"]+12>=nums["direct_risk"]:raise ValueError()
                elif nums["selected_risk"]!=nums["direct_risk"]:raise ValueError()
                if flags["target_deferred"]=="true" and not nums["deferred_targets"] or flags["scout_deferred"]=="true" and not nums["deferred_scouts"]:raise ValueError()
                if nums["defensive_fighters"]>nums["ready_fighters"] or nums["delegated_fighters"]>nums["ready_fighters"]:raise ValueError()
                if sum(nums[k] for k in ("delegated_defense","delegated_main","delegated_raid","delegated_scout_fighters","delegated_other"))!=nums["delegated_fighters"]:raise ValueError()
                if nums["scout_actors"]<nums["delegated_scout_fighters"]:raise ValueError()
                campaign_frames.add(frame);data["campaign_samples"]+=1;posture_samples[posture]+=1
                campaign_scopes[frame]=(flags,nums)
                for k,v in flags.items():campaign_flags[k]+=int(v=="true")
                for k,n in nums.items():data["campaign_peaks"][k]=max(n,data["campaign_peaks"].get(k,0))
            except (KeyError,ValueError):data["protocol_violations"]+=1
        elif marker == "SKYLYN_MATCH_TACTICS":
            try:
                if data["starts"]!=1 or saw_end:raise ValueError()
                frame=int(fields["frame"])
                nums={k:int(fields[k]) for k in TACTICAL_FIELDS}
                if frame<=last_tactical_frame or min(nums.values())<0:raise ValueError()
                if nums["withdrawing"]+nums["recovering"]>nums["assessed"] or nums["threatened"]>nums["assessed"] or nums["field_isolated"]>nums["field_engaged"]:raise ValueError()
                if any(nums[k]<data["tactical_counters"].get(k,0) for k in TACTICAL_COUNTERS):raise ValueError()
                combat,economy=fields["combat_recovery"],fields["economy_recovery"]
                if combat not in ("true","false") or economy not in ("true","false"):raise ValueError()
                if (combat=="true")!=(nums["missing"]>=2 and nums["missing_weight"]>=8):raise ValueError()
                if (economy=="true")!=(nums["workers_missing"]>=3 or nums["bases_missing"]>0):raise ValueError()
                last_tactical_frame=frame;tactical_frames.add(frame)
                data["tactical_samples"]+=1
                data["combat_recovery_samples"]+=int(combat=="true")
                data["economy_recovery_samples"]+=int(economy=="true")
                data["tactical_counters"]={k:nums[k] for k in TACTICAL_COUNTERS}
                for k in TACTICAL_FIELDS:
                    if k not in TACTICAL_COUNTERS:data["tactical_peaks"][k]=max(nums[k],data["tactical_peaks"].get(k,0))
            except (KeyError,ValueError):data["protocol_violations"]+=1
        elif marker == "SKYLYN_MATCH_COMPOSITION":
            try:
                if data["starts"]!=1 or saw_end:raise ValueError()
                frame=int(fields["frame"])
                nums={k:int(fields[k]) for k in COMPOSITION_FIELDS}
                if frame<0 or frame in composition_frames or min(nums.values())<0:raise ValueError()
                if nums["planned_supply"]>nums["budget_supply"] or nums["stale"]>512:raise ValueError()
                weight=nums["air_weight"]+nums["ground_weight"]
                if not nums["current"]*100<=weight<=nums["current"]*100+nums["stale"]*60:raise ValueError()
                active,waiting=fields["active"],fields["waiting"]
                if active not in ("true","false") or waiting not in ("true","false"):raise ValueError()
                if active=="true" and nums["routes"]==0:raise ValueError()
                coverage=fields["coverage"]
                cov=None
                if coverage!="None":
                    m=re.fullmatch(r"Some\(([0-9]+)\)",coverage)
                    if not m or not nums["current"]:raise ValueError()
                    cov=int(m[1])
                    if cov>100:raise ValueError()
                nominal=[]
                for k in ("nominal_own","nominal_enemy"):
                    v=fields[k]
                    if v=="None":nominal.append(None)
                    else:
                        m=re.fullmatch(r"Some\(([0-9]+)\)",v)
                        if not m:raise ValueError()
                        nominal.append(int(m[1]))
                if (nominal[0] is None)!=(nominal[1] is None) or nominal[0] is not None and not nums["current"]:raise ValueError()
                focus=fields["specialist"]
                if focus!="None" and not re.fullmatch(r"Some\([A-Z][A-Za-z]+\)",focus):raise ValueError()
                next_step=fields["next"]
                if next_step!="None" and not re.fullmatch(r"Some\((?:Build|Train|Warp|Research)\([A-Za-z0-9]+\)\)",next_step):raise ValueError()
                duration=fields["duration"]
                if duration!="None" and not re.fullmatch(r"Some\([0-9]+\)",duration):raise ValueError()
                wave={}
                for item in fields["wave"].split(","):
                    if not item:continue
                    kind,target,observed,ready,queued,outstanding=item.split(":")
                    if kind in wave or not re.fullmatch(r"[A-Z][A-Za-z]+",kind):raise ValueError()
                    target,observed,ready,queued,outstanding=map(int,(target,observed,ready,queued,outstanding))
                    if min(target,observed,ready,queued,outstanding)<0 or target==0 or ready>observed or outstanding<observed+queued:raise ValueError()
                    wave[kind]=(target,max(0,target-outstanding))
                if active=="false" and (wave or nums["planned_supply"] or focus!="None" or next_step!="None"):raise ValueError()
                composition_frames.add(frame)
                data["composition_samples"]+=1
                data["composition_active_samples"]+=int(active=="true")
                specialists[focus]+=1
                if nominal[0] is not None:data["nominal_known_samples"]+=1
                if cov is not None:
                    data["coverage_known_samples"]+=1
                    previous=data["coverage_min_current"]
                    data["coverage_min_current"]=cov if previous is None else min(previous,cov)
                for k,n in nums.items():data["composition_peaks"][k]=max(data["composition_peaks"].get(k,0),n)
                for k,(target,gap) in wave.items():
                    data["composition_target_peaks"][k]=max(data["composition_target_peaks"].get(k,0),target)
                    data["composition_gap_peaks"][k]=max(data["composition_gap_peaks"].get(k,0),gap)
            except (KeyError,ValueError):data["protocol_violations"]+=1
        elif marker == "SKYLYN_MATCH_EXPANSION":
            try:
                frame,id=int(fields["frame"]),int(fields["id"])
                x,y=float(fields["x"]),float(fields["y"])
                state,nexus=fields["state"],fields["nexus"]
                if data["starts"]!=1 or saw_end or frame<0 or id<=0 or not all(math.isfinite(n) and n>=0 for n in (x,y)):raise ValueError()
                if state not in ("Scout","VisibleCandidate","AwaitingEvidence","Observed","Ready","Staffed","Paused","Released"):raise ValueError()
                if state in ("Observed","Ready","Staffed") and not re.fullmatch(r"Some\([1-9][0-9]*\)",nexus):raise ValueError()
                project=data["expansion_projects"].setdefault(str(id),{"x":x,"y":y,"events":[]})
                events=project["events"]
                if (project["x"],project["y"])!=(x,y) or events and (frame<events[-1]["frame"] or events[-1]["state"] in ("Staffed","Released") or events[-1]["state"]==state):raise ValueError()
                if not events and state not in ("Scout","VisibleCandidate","AwaitingEvidence"):raise ValueError()
                events.append({"frame":frame,"state":state,"nexus":nexus})
            except (KeyError,ValueError):data["protocol_violations"]+=1
        elif marker == "SKYLYN_MATCH_MICRO":
            try:
                n=int(fields["area_conflicts"])
                if data["starts"]!=1 or saw_end or n<=0:raise ValueError()
                data["area_conflicts"]+=n
            except (KeyError,ValueError):data["protocol_violations"]+=1
        elif marker == "SKYLYN_MATCH_TRANSFER":
            try:
                frame=int(fields["frame"])
                g,m=int(fields["to_gas"]),int(fields["to_minerals"])
                if data["starts"]!=1 or saw_end or frame<0 or frame in transfer_frames or min(g,m)<0 or not (g or m):raise ValueError()
                transfer_frames.add(frame)
                data["transfer_allocations"]["to_gas"]+=g;data["transfer_allocations"]["to_minerals"]+=m
            except (KeyError,ValueError):data["protocol_violations"]+=1
        elif marker == "SKYLYN_MATCH_FACT":
            if data["starts"] != 1 or saw_end: data["protocol_violations"] += 1
            try:
                nums = {k:int(fields[k]) for k in ("frame","workers","bases","minerals","gas","cap","free","army","pending","blocked","native_errors","callback_us")}
                counts = {k:int(n) for k,n in (x.split(":") for x in fields.get("ready", "").split(",") if x)}
                if any(n < 0 for n in [*nums.values(), *counts.values()]): raise ValueError()
            except (KeyError, ValueError):
                data["warnings"].append("Malformed FACT")
                continue
            if data["config"].get("version") in PAIRED_STRATEGY and nums["frame"] in fact_frames: data["protocol_violations"]+=1
            fact_frames.add(nums["frame"])
            data["facts"] += 1
            for k in ("workers","bases","minerals","gas","cap","army","pending","blocked"):
                peak(k, nums[k])
            phases[fields.get("phase","Unknown")] += 1
            if nums["free"] == 0 and nums["cap"] < 200: data["supply_block_samples"] += 1
            if nums["native_errors"] > 0: data["native_error_samples"] += 1
            callbacks.append(nums["callback_us"])
            if fields.get("savings","").isdigit(): peak("savings",int(fields["savings"]))
            if fields.get("cargo","").isdigit(): peak("cargo",int(fields["cargo"]))
            for k in ("commitments","accepted"):
                if fields.get(k,"").isdigit(): peak(k,int(fields[k]))
            for k in ("observation_us","strategy_us","offers_us","runtime_us"):
                if fields.get(k,"").isdigit(): stage_samples[k].append(int(fields[k]))
            if "temporary" in fields:
                try:
                    temporary = {k:int(n) for k,n in (x.split(":") for x in fields["temporary"].split(",") if x)}
                    if any(n<0 for n in temporary.values()): raise ValueError()
                    for k,n in temporary.items():
                        data["peaks_temporary"][k]=max(data["peaks_temporary"].get(k,0),n)
                        if n>0:data["first_temporary_frame"].setdefault(k,nums["frame"])
                except ValueError:
                    data["warnings"].append("Malformed temporary observation")
            for k,n in counts.items():
                data["peaks_ready"][k] = max(data["peaks_ready"].get(k,0),n)
                if n>0: data["first_ready_frame"].setdefault(k,nums["frame"])
            upgrades.update(u for u in fields.get("upgrades","").split(",") if u)
        elif marker == "SKYLYN_MATCH_COMMITMENT":
            try:
                cid, job, state = fields["id"], fields["job"], fields["state"]
                if not cid.isdigit() or state not in ("Open","Covered","Paused"): raise ValueError()
                nums = {k:int(fields[k]) for k in ("desired","observed","outstanding")}
                if min(nums.values())<0 or nums["observed"]>nums["outstanding"]: raise ValueError()
                old = data["commitments"].get(cid)
                if old and old["job"]!=job: raise ValueError()
                if state == "Covered" and nums["outstanding"]<nums["desired"]: raise ValueError()
                if state == "Open" and nums["outstanding"]>=nums["desired"]: raise ValueError()
                data["commitments"][cid] = {"job":job,"state":state,**nums}
                transitions[state] += 1
            except (KeyError,ValueError): data["protocol_violations"] += 1
        elif marker == "SKYLYN_MATCH_LINK":
            task, cid = fields.get("task"), fields.get("commitment")
            if not task or not task.isdigit() or task in links or cid not in data["commitments"]: data["protocol_violations"] += 1
            else: links[task]=cid
        elif marker == "SKYLYN_MATCH_ORDER":
            task, cid, event = fields.get("task"), fields.get("commitment"), fields.get("progress")
            if links.get(task)!=cid or task not in links or event not in ("QueueObserved","UpgradeObserved","OrderEndedUnconfirmed","ActorUnavailable","TrackingExpired"):
                data["protocol_violations"] += 1
            elif event=="QueueObserved":
                if task in accepted: data["protocol_violations"] += 1
                else: accepted.add(task);progress[event]+=1
            elif task not in accepted: data["protocol_violations"] += 1
            else: accepted.remove(task);progress[event]+=1
        elif marker == "SKYLYN_MATCH_RELEASE":
            reason=fields.get("reason")
            if reason not in ("Reassigned","MacroClaim","Carried","Unavailable","NoRole"): data["protocol_violations"] += 1
            else: releases[reason]+=1
        elif marker == "SKYLYN_MATCH_TASK":
            m = MACRO.search(rest)
            if m: tasks[f"{m[1]}/{m[2]}"] += 1
        elif marker == "SKYLYN_MATCH_SKILL":
            m = SKILL.search(rest)
            if m: skills[f"{m[1]}/{m[2]}"] += 1
        elif marker == "SKYLYN_MATCH_ASSIGN":
            m = GOAL.search(rest)
            if m: goals[m[1]] += 1
        elif marker == "SKYLYN_MATCH_CALL":
            returned = fields.get("sdk_returned")
            if returned == "true": data["sdk_returned"] += 1
            elif returned == "false": data["sdk_denied"] += 1
            m = SKILL_CALL.search(rest)
            if m: calls[f"{m[1]}/{returned}"] += 1
        elif marker == "SKYLYN_MATCH_REJECT":
            data["rejected_observations"] += 1
    def timing(samples):
        ordered=sorted(samples)
        return {"median":statistics.median(ordered),"p95":ordered[(95*len(ordered)+99)//100-1],"max":max(ordered)}
    if callbacks: data["callback_us"]=timing(callbacks)
    data["stage_us"]={k:timing(v) for k,v in stage_samples.items()}
    data.update(commitment_transitions=dict(transitions),order_progress=dict(progress),
                assignment_releases=dict(releases),macro_links=len(links),accepted_unresolved=len(accepted),objective_samples=dict(objectives))
    data.update(upgrades=sorted(upgrades), phase_samples=dict(phases), tasks=dict(tasks), skills=dict(skills),
                skill_calls=dict(calls), goals_assigned=dict(goals), native_errors=dict(native_errors))
    data["economy_focus_samples"]=dict(focus_samples)
    data["specialist_samples"]=dict(specialists)
    config=data["config"]
    standard = config.get("race")==config.get("opponent")=="Protoss" and config.get("difficulty") in DIFFICULTIES and config.get("version") in VERSIONS
    # RC1/RC2/RC3/RC4 always use the process-aware launcher. Legacy logs may lack it.
    process_ok = (data["process_markers"]==1 and data["process_exit"]==0) or (
        config.get("version")=="beta-1.0-candidate" and data["process_markers"]==0)
    provenance_ok = config.get("version") not in RECEIPT_VERSIONS or all(
        re.fullmatch(r"[0-9a-f]{64}",data["provenance"].get(k,"")) for k in ("source_sha256","exe_sha256"))
    if config.get("version") in PAIRED_CAMPAIGN:
        for frame,(flags,nums) in campaign_scopes.items():
            if frame not in intel_scopes:continue
            route,hold,scout,expansion,secondary=intel_scopes[frame]
            if (route!="Ground" and (flags["detour"]=="true" or nums["direct_risk"] or nums["searched"])
                    or flags["target_deferred"]=="true" and hold!="true" and route!="Disconnected"
                    or scout=="None" and (nums["scout_age"] or nums["scout_air_risk"])
                    or expansion=="false" and nums["expansion_ground"]
                    or secondary>nums["defensive_fighters"]):
                data["protocol_violations"]+=1
    valid = (standard and provenance_ok and data["config_count"]==1 and data["starts"]==data["ends"]==1
             and data["start_version"]==config.get("version") and data["protocol_violations"]==0
             and data["facts"]>0 and (config.get("version") not in PAIRED_STRATEGY or data["strategy_samples"]==data["facts"] and strategy_frames==fact_frames) and (config.get("version") not in PAIRED_ECON or data["economy_samples"]==data["facts"] and econ_frames==fact_frames) and (config.get("version") not in PAIRED_COMPOSITION or data["composition_samples"]==data["facts"] and composition_frames==fact_frames) and (config.get("version") not in PAIRED_TACTICAL or data["tactical_samples"]==data["facts"] and tactical_frames==fact_frames and len(data["tactical_final"])==len(TACTICAL_COUNTERS)) and (config.get("version") not in PAIRED_INTEL or data["intel_samples"]==data["facts"] and intel_frames==fact_frames) and (config.get("version") not in PAIRED_CAMPAIGN or data["campaign_samples"]==data["facts"] and campaign_frames==fact_frames) and data["result"] in ("Victory","Defeat","Tie") and process_ok
             and not data["rejected_observations"])
    if not valid:
        data["warnings"].append("Not one complete Beta PvP match with required evidence")
    data["valid_standard_pvp"] = valid
    data["valid_standard_medium"] = valid and config.get("difficulty")=="Medium"
    data["observed_capabilities"] = {
        "expansion":data["peaks"].get("bases",0)>=2,
        "warp_gate":data["peaks_ready"].get("WarpGate",0)>0 and "WarpGate" in data["upgrades"],
        "warp_unit":any(k.startswith("Warp(") and k.endswith("/ObservedWorld") for k in tasks),
        "colossus":data["peaks_ready"].get("Colossus",0)>0,
        "carrier":data["peaks_ready"].get("Carrier",0)>0,
        "skills_with_evidence":sorted({k.split("/")[0] for k in skills if k.endswith(("/OrderObserved","/StateChanged"))}),
        "skills_with_state_change":sorted({k.split("/")[0] for k in skills if k.endswith("/StateChanged")}),
        "temporary_entities_seen":sorted(k for k,n in data["peaks_temporary"].items() if n>0),
        "cargo_seen":data["peaks"].get("cargo",0)>0,
        "prism_load_state":skills.get("PrismLoad/StateChanged",0)>0,
        "prism_unload_state":skills.get("PrismUnload/StateChanged",0)>0,
        "recall_state":skills.get("MassRecall/StateChanged",0)>0,
        "carrier_rearm_order":tasks.get("RearmCarrier/ObservedOrder",0)>0,
    }
    data["intel_flags"]=dict(intel_flags);data["scout_samples"]=dict(scout_samples)
    data["approach_samples"]=dict(approach_samples);data["target_role_samples"]=dict(target_roles)
    data["campaign_flags"]=dict(campaign_flags);data["spend_posture_samples"]=dict(posture_samples)
    return data

def summarize(paths):
    games=[parse(p) for p in paths]
    # A repeated path is not an independent match. Count it in the supplied
    # denominator but never give it an additional win.
    seen=set()
    for game in games:
        key=str(pathlib.Path(game["file"]).resolve())
        if key in seen:
            game["valid_standard_medium"]=False
            game["valid_standard_pvp"]=False
            game["warnings"].append("Duplicate log path")
        seen.add(key)
    results=collections.Counter(g["result"] if g["valid_standard_medium"] else "InvalidOrIncomplete" for g in games)
    wins=results["Victory"]
    by_version={}
    by_source={}
    for game in games:
        version=game["config"].get("version","Unknown")
        source=version+"/"+game["provenance"].get("source_sha256","Unknown")
        for group in (by_version.setdefault(version,{"submitted_runs":0,"wins":0,"valid_completed":0}),
                      by_source.setdefault(source,{"submitted_runs":0,"wins":0,"valid_completed":0})):
            group["submitted_runs"]+=1
            group["wins"]+=int(game["valid_standard_medium"] and game["result"]=="Victory")
            group["valid_completed"]+=int(game["valid_standard_medium"])
    for group in [*by_version.values(),*by_source.values()]: group["win_rate"]=group["wins"]/group["submitted_runs"]
    # Legacy Medium metrics stay backwards compatible. Current studies
    # explicitly separate difficulty and build identity; never pool wins.
    by_difficulty_source={}
    by_map_build={}
    for game in games:
        c=game["config"]
        key="/".join((c.get("difficulty","Unknown"),c.get("version","Unknown"),game["provenance"].get("source_sha256","Unknown")))
        map_key="/".join((c.get("map","Unknown"),key,game["provenance"].get("exe_sha256","Unknown")))
        for group in (by_difficulty_source.setdefault(key,{"submitted_runs":0,"valid_completed":0,"wins":0,"defeats":0,"ties":0,"invalid_or_incomplete":0}),
                      by_map_build.setdefault(map_key,{"submitted_runs":0,"valid_completed":0,"wins":0,"defeats":0,"ties":0,"invalid_or_incomplete":0})):
            group["submitted_runs"]+=1
            if game["valid_standard_pvp"]:
                group["valid_completed"]+=1
                group[{"Victory":"wins","Defeat":"defeats","Tie":"ties"}[game["result"]]]+=1
            else:group["invalid_or_incomplete"]+=1
    for group in [*by_difficulty_source.values(),*by_map_build.values()]:
        group["wins_per_submitted_run"]=group["wins"]/group["submitted_runs"]
        group["win_rate_completed"]=group["wins"]/group["valid_completed"] if group["valid_completed"] else None
    return {"submitted_runs":len(games),"results":dict(results),"by_version":by_version,"by_difficulty_source":by_difficulty_source,
            "by_map_build":by_map_build,"mixed_versions":len(by_version)>1,"by_source":by_source,"mixed_sources":len(by_source)>1,
            "wins_per_all_submitted_runs":wins/len(games) if games and len(by_source)==1 and all(g["config"].get("difficulty")=="Medium" for g in games) else None,
            "observed_wins":wins,
            "note":"Include all attempted runs; omitted logs cannot be detected. Samples are periodic; not durations. SDK returned is not host acceptance. Observed order/state is not proven causality. No synthetic fixture establishes live gameplay.",
            "games":games}

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs="+",type=pathlib.Path)
    parser.add_argument("--out",type=pathlib.Path)
    args=parser.parse_args()
    report=summarize(args.logs)
    payload=json.dumps(report,ensure_ascii=False,indent=2)
    if args.out:
        args.out.parent.mkdir(parents=True,exist_ok=True)
        args.out.write_text(payload+"\n",encoding="utf-8")
    print(payload)
if __name__=="__main__": main()
