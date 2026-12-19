"""Evaluate complete standard match logs. Calls/intent are not native effects."""
import argparse
import collections
import json
import pathlib
import re
import statistics

FIELDS = re.compile(r"(\w+)=([^\s]*)")
MACRO = re.compile(r"job=(\w+(?:\(\w+\))?) state=(\w+)")
SKILL = re.compile(r"skill=(\w+) evidence=(\w+)")
GOAL = re.compile(r"goal=(\w+)")
SKILL_CALL = re.compile(r"action: Skill\((\w+),")
VERSIONS = {"beta-1.0-candidate", "beta-1.0-rc1", "beta-1.0-rc2", "beta-1.0-rc3","beta-1.0-rc4"}
RECEIPT_VERSIONS = {"beta-1.0-rc1", "beta-1.0-rc2", "beta-1.0-rc3","beta-1.0-rc4"}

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
            "strategy_estimate_peaks": {}, "warnings": []}
    upgrades, callbacks = set(), []
    native_errors = collections.Counter()
    saw_end = False
    stage_samples = collections.defaultdict(list)
    transitions, progress, releases = (collections.Counter() for _ in range(3))
    links, accepted = {}, set()
    objectives=collections.Counter()
    strategy_frames,fact_frames=set(),set()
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
        elif marker == "SKYLYN_MATCH_FACT":
            if data["starts"] != 1 or saw_end: data["protocol_violations"] += 1
            try:
                nums = {k:int(fields[k]) for k in ("frame","workers","bases","minerals","gas","cap","free","army","pending","blocked","native_errors","callback_us")}
                counts = {k:int(n) for k,n in (x.split(":") for x in fields.get("ready", "").split(",") if x)}
                if any(n < 0 for n in [*nums.values(), *counts.values()]): raise ValueError()
            except (KeyError, ValueError):
                data["warnings"].append("Malformed FACT")
                continue
            if data["config"].get("version")=="beta-1.0-rc4" and nums["frame"] in fact_frames: data["protocol_violations"]+=1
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
    config=data["config"]
    standard = config.get("race")==config.get("opponent")=="Protoss" and config.get("difficulty")=="Medium" and config.get("version") in VERSIONS
    # RC1/RC2/RC3/RC4 always use the process-aware launcher. Legacy logs may lack it.
    process_ok = (data["process_markers"]==1 and data["process_exit"]==0) or (
        config.get("version")=="beta-1.0-candidate" and data["process_markers"]==0)
    provenance_ok = config.get("version") not in RECEIPT_VERSIONS or all(
        re.fullmatch(r"[0-9a-f]{64}",data["provenance"].get(k,"")) for k in ("source_sha256","exe_sha256"))
    valid = (standard and provenance_ok and data["config_count"]==1 and data["starts"]==data["ends"]==1
             and data["start_version"]==config.get("version") and data["protocol_violations"]==0
             and data["facts"]>0 and (config.get("version")!="beta-1.0-rc4" or data["strategy_samples"]==data["facts"] and strategy_frames==fact_frames) and data["result"] in ("Victory","Defeat","Tie") and process_ok
             and not data["rejected_observations"])
    if not valid:
        data["warnings"].append("Not one complete Beta Medium PvP match with FACT evidence")
    data["valid_standard_medium"] = valid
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
    return {"submitted_runs":len(games),"results":dict(results),"by_version":by_version,
            "mixed_versions":len(by_version)>1,"by_source":by_source,"mixed_sources":len(by_source)>1,
            "wins_per_all_submitted_runs":wins/len(games) if games and len(by_source)==1 else None,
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
