#!/usr/bin/env python3
"""Opt-in local native Fleet evaluation pilot. Requires an explicitly selected
map, two objectives and a pinned, independently verified rust-sc2 revision.
No automatic approval, account action, installation or remote match."""
import argparse
import hashlib
import datetime as dt
import json
import math
import re
import shutil
import struct
import tomllib
import uuid
import sys
import fleet_approval as approval
from pathlib import Path
import native_fleet_evidence as evidence
import runtime_timing
import validate

ROOT=Path(__file__).resolve().parents[1]
REV=re.compile(r"[0-9a-f]{40}")

def normalize(objectives):
    if len(objectives)!=2 or any(len(p)!=2 for p in objectives):
        raise ValueError("two objective points required")
    if any(type(v) not in (int,float) or not math.isfinite(v) or not 1<=v<=4095
           for p in objectives for v in p):
        raise ValueError("coordinates must be finite and in [1,4095]")
    result=[[struct.unpack("<f",struct.pack("<f",v))[0] for v in p] for p in objectives]
    if result[0]==result[1]:raise ValueError("distinct objectives required at f32 precision")
    return result

def source_revision(lock):
    packages=tomllib.loads(lock.read_text(encoding="utf-8")).get("package",[])
    sdk=[p.get("source","") for p in packages if p.get("name")=="rust-sc2"]
    if len(sdk)!=1:return None
    s=sdk[0]
    if not isinstance(s,str) or not s.startswith("git+https://github.com/UltraMachine/rust-sc2"):
        return None
    url,sep,revision=s.rpartition("#")
    if not sep or not REV.fullmatch(revision):return None
    # Match the precise repo, with optional Cargo query parameters only.
    if url.split("?")[0] not in ("git+https://github.com/UltraMachine/rust-sc2","git+https://github.com/UltraMachine/rust-sc2.git"):
        return None
    return revision

def run(root,out,map_name,objectives,sdk_revision,timeout=1800,wine=False,adaptive=False,wait_ms=10000):
    root,out=Path(root).resolve(),Path(out).resolve()
    coords=normalize(objectives)
    if not map_name.strip() or not REV.fullmatch(sdk_revision) or type(timeout) is not int or timeout<=0:
        raise ValueError("map, exact 40-hex SDK revision and positive integer timeout required")
    if adaptive and (type(wait_ms) is not int or not 100<=wait_ms<=30000):
        raise ValueError("approval wait must be 100..30000 milliseconds")
    run_id=uuid.uuid4().hex if adaptive else None
    out.mkdir(parents=True,exist_ok=False)
    report=dict(schema="skylyn-sc2-native-fleet-experiment/1",created_utc=dt.datetime.now(dt.timezone.utc).isoformat(),
                mode="adaptive_external_approval" if adaptive else "evaluation_no_approval",map=map_name,objectives=coords,expected_sdk_revision=sdk_revision,
                wine_sc2=wine,runtime={"status":"NOT_RUN"},audit=None,conformance="NOT_EVALUATED")
    if adaptive:report.update(run_id=run_id,approval_wait_ms=wait_ms)
    def finish(status,reason):
        report.update(overall=status,reason=reason,exit_code={"PASS":0,"FAIL":1,"BLOCKED":2}[status])
        (out/"experiment.json").write_text(json.dumps(report,indent=2)+"\n")
        return report
    pre=validate.run_validation(root,out/"validation","all",min(600,timeout))
    report["preflight_status"]=pre["overall"]
    if pre["overall"]!="PASS":return finish(pre["overall"],"preflight did not pass; SC2 not launched")
    lock=root/"host-probe/Cargo.lock";info=pre["locks"]["native"];manifest=pre["source_sha256"]
    try:
        actual=source_revision(lock)
        unchanged=(manifest==validate.source_manifest(root) and info.get("present") is True
                   and validate.digest(lock)==info.get("sha256"))
    except (OSError,ValueError,TypeError) as exc:
        return finish("BLOCKED","native dependency identity unavailable: "+str(exc))
    report["actual_sdk_revision"]=actual
    if not unchanged or actual!=sdk_revision:
        return finish("BLOCKED","source/lock changed or SDK revision mismatch; SC2 not launched")
    cargo=shutil.which("cargo")
    if cargo is None:return finish("BLOCKED","Cargo unavailable; SC2 not launched")
    argv=[cargo,"run","--locked","--manifest-path","host-probe/Cargo.toml","--bin","protoss-military"]
    if wine:argv+=["--features","wine_sc2"]
    argv+=["--",map_name,"--military-fleet-adaptive" if adaptive else "--military-fleet-evaluation",*[str(x) for p in coords for x in p]]
    if adaptive:
        inbox=out/"approval-inbox";inbox.mkdir(mode=0o700)
        report["approval_inbox"]=inbox.name
        argv += [run_id,str(inbox),str(wait_ms)]
        print(f"Review offer files in {inbox} in a separate terminal. Run ID: {run_id}. No automatic approval.",file=sys.stderr,flush=True)
    runtime=validate.execute("native_run",argv,root,out,timeout);report["runtime"]=runtime
    timing=runtime_timing.audit((out/runtime["log"]).read_text(encoding="utf-8",errors="replace").splitlines())
    (out/"runtime-timing.json").write_text(json.dumps(timing,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")
    report["runtime_timing"]={"status":timing["status"],"file":"runtime-timing.json"}
    with (out/runtime["log"]).open(encoding="utf-8",errors="replace") as f:a=evidence.audit(f,coords,run_id)
    (out/"fleet-audit.json").write_text(json.dumps(a,indent=2)+"\n")
    report["audit"]={"status":a["status"],"file":"fleet-audit.json"}
    unchanged=(manifest==validate.source_manifest(root) and lock.is_file() and validate.digest(lock)==info["sha256"]
               and validate.digest(out/runtime["log"])==runtime["sha256"])
    report["inputs_and_log_unchanged"]=unchanged
    if adaptive and a.get("issued_request") is not None:
        request=a["issued_request"];frame=request["frame"]
        # Match the actual local files to the exact issued receipt. This is
        # consistency evidence, not authentication of the human operator.
        try:
            offer=inbox/f"offer-{frame}.txt";accepted=inbox/f"approval-{frame}.txt"
            require_files=all(not p.is_symlink() and p.is_file() for p in (offer,accepted))
            if not require_files:raise ValueError("missing/non-regular approval artifact")
            with offer.open("rb") as f:offer_raw=f.read(approval.MAX_BYTES+1)
            with accepted.open("rb") as f:accepted_raw=f.read(approval.MAX_BYTES+1)
            if approval.parse(offer_raw)!=request or approval.parse(accepted_raw)!=request:
                raise ValueError("approval artifact differs from receipt")
            report["approval_artifacts"]={offer.name:hashlib.sha256(offer_raw).hexdigest(),accepted.name:hashlib.sha256(accepted_raw).hexdigest()}
        except (ValueError,OSError) as exc:
            report["approval_artifacts_error"]=str(exc)
            unchanged=False
    report["inputs_and_log_unchanged"]=unchanged
    if runtime["status"]=="FAIL" or a["status"]=="FAIL":return finish("FAIL","process or paired trace failed")
    if not unchanged or runtime["status"]!="PASS" or a["status"]!="PASS" or timing["status"]!="PASS":
        return finish("BLOCKED","incomplete runtime, trace coverage or changed inputs")
    return finish("PASS","native pilot process and paired descriptive evidence passed; no strategic or conformance claim")

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--map",required=True);p.add_argument("--objectives",nargs=4,type=float,required=True)
    p.add_argument("--sdk-revision",required=True)
    p.add_argument("--out",type=Path,required=True);p.add_argument("--timeout",type=int,default=1800)
    p.add_argument("--wine",action="store_true")
    p.add_argument("--adaptive",action="store_true",help="external one-shot approval pilot, no auto-approval")
    p.add_argument("--approval-wait-ms",type=int,default=10000)
    a=p.parse_args()
    try:r=run(ROOT,a.out,a.map,[a.objectives[:2],a.objectives[2:]],a.sdk_revision,a.timeout,a.wine,a.adaptive,a.approval_wait_ms)
    except (ValueError,OSError) as exc:p.error(str(exc))
    print(json.dumps(r,indent=2));return r["exit_code"]

if __name__=="__main__":raise SystemExit(main())
