#!/usr/bin/env python3
"""Run a preregistered RC9 full-match matrix, preserving every attempted run.

No synthetic or missing result is converted into a win. This is a target-host
runner; it does not claim to validate the architecture on its own.
"""
import argparse
import json
import pathlib
import sys
import uuid
from evaluate_match import parse
from match_preflight import ROOT, RECEIPT, VERSION, verify_receipt
from run_match import run_command


def build_schedule(maps, repeats, difficulties=("medium", "harder")):
    maps=list(dict.fromkeys(maps))
    if not maps or any(not x.strip() for x in maps) or not 1 <= repeats <= 20:
        raise ValueError("provide at least one map and 1–20 repeats")
    return [{"id":i+1,"map":m,"difficulty":diff,"repeat":n+1,"status":"Scheduled"}
            for i,(n,m,diff) in enumerate((n,m,diff) for n in range(repeats)
                for m in maps for diff in difficulties)]


def expected_result(log, attempt, receipt):
    result=parse(log);config=result["config"];provenance=result["provenance"]
    correct=(result["valid_standard_pvp"] and config.get("version")==VERSION.removeprefix("skylyn-sc2 ")
             and config.get("map")==attempt["map"] and config.get("difficulty","").lower()==attempt["difficulty"]
             and all(provenance.get(k)==receipt.get(k) for k in ("source_sha256","exe_sha256")))
    return result["result"] if correct else "InvalidOrIncomplete"


def summarize(attempts):
    groups={}
    for a in attempts:
        key=a["map"]+"/"+a["difficulty"]
        group=groups.setdefault(key,{"scheduled":0,"attempted":0,"valid_completed":0,"wins":0,"defeats":0,"ties":0,"invalid_or_incomplete":0,"unattempted":0})
        group["scheduled"]+=1
        if a["status"] in ("Running","Submitted"):
            group["attempted"]+=1
            result=a.get("result","InvalidOrIncomplete")
            if result in ("Victory","Defeat","Tie"):
                group["valid_completed"]+=1
                group[{"Victory":"wins","Defeat":"defeats","Tie":"ties"}[result]]+=1
            else:group["invalid_or_incomplete"]+=1
        else:group["unattempted"]+=1
    for group in groups.values():
        group["wins_per_scheduled"]=group["wins"]/group["scheduled"]
        group["wins_per_attempted"]=group["wins"]/group["attempted"] if group["attempted"] else None
        group["win_rate_completed"]=group["wins"]/group["valid_completed"] if group["valid_completed"] else None
    return groups


def persist(path, manifest):
    manifest["summary"]=summarize(manifest["attempts"])
    tmp=path.with_suffix(".tmp")
    tmp.write_text(json.dumps(manifest,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")
    tmp.replace(path)


def main(argv=None):
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe",type=pathlib.Path,required=True)
    parser.add_argument("--map",action="append",required=True,help="Repeat for a multi-map matrix")
    parser.add_argument("--repeats",type=int,default=3)
    parser.add_argument("--out",type=pathlib.Path)
    parser.add_argument("--dry-run",action="store_true",help="Print schedule without a game or write")
    parser.add_argument("--quiet",action="store_true")
    args=parser.parse_args(argv)
    try: attempts=build_schedule(args.map,args.repeats)
    except ValueError as exc:parser.error(str(exc))
    if args.dry_run:
        print(json.dumps(attempts,indent=2,ensure_ascii=False));return 0
    exe=args.exe.resolve();ok,why=verify_receipt(ROOT,exe)
    if not ok:
        print(f"RC9 build gate blocked: {why}",file=sys.stderr);return 2
    receipt=json.loads((ROOT/RECEIPT).read_text(encoding="utf-8"))
    folder=(args.out or ROOT/"runs"/f"rc9-matrix-{uuid.uuid4().hex[:12]}").resolve()
    # Never reuse a previous acceptance directory or mutate prior results.
    folder.mkdir(parents=True,exist_ok=False)
    path=folder/"manifest.json"
    manifest={"schema":"skylyn-rc9-acceptance/1","version":VERSION,"receipt":receipt,"attempts":attempts,
              "note":"No automatic retries. All scheduled and attempted matches remain in the manifest. Valid logs are not proof of architecture generality."}
    persist(path,manifest)
    for a in attempts:
        valid,why=verify_receipt(ROOT,exe)
        try: same_receipt=json.loads((ROOT/RECEIPT).read_text(encoding="utf-8"))==receipt
        except (OSError,ValueError):same_receipt=False
        if not valid or not same_receipt:
            a["status"]="BlockedBuild";a["reason"]=why if not valid else "receipt changed";persist(path,manifest);break
        a["status"]="Running";persist(path,manifest)
        print(f"[{a['id']}/{len(attempts)}] {a['map']} {a['difficulty']} repeat {a['repeat']}",flush=True)
        try:
            code,log=run_command([str(exe),a["map"],a["difficulty"]],folder/"logs",echo=not args.quiet,provenance=receipt)
            a.update(status="Submitted",exit_code=code,log=str(log.resolve()))
            a["result"]=expected_result(log,a,receipt) if code==0 else "InvalidOrIncomplete"
        except (OSError,ValueError,KeyboardInterrupt) as exc:
            a.update(status="Submitted",result="InvalidOrIncomplete",error=type(exc).__name__)
            persist(path,manifest);break
        persist(path,manifest)
        if code==130:break
    print(path)
    # Result is a complete evidence matrix, not a win-rate or release gate.
    return 0 if all(a["status"]=="Submitted" and a.get("result") in ("Victory","Defeat","Tie") for a in attempts) else 1

if __name__=="__main__":
    sys.exit(main())
