#!/usr/bin/env python3
"""CI-only Rust Gate envelope serializer -> independent Python fixture pairing.
This is synthetic cross-language shape verification, NEVER native evidence."""
import argparse
import json
from pathlib import Path
from native_fleet_evidence import PREFIX,audit
from test_native_fleet_evidence import fixtures,encode,OBJECTIVES


def check(lines):
    try:
        emitted=[json.loads(l[len(PREFIX):]) for l in lines if l.startswith(PREFIX)]
        actual=iter(emitted)
        records=[]
        for p,r in fixtures():
            records.append((p,next(actual) if p==PREFIX else r))
        sentinel=object()
        if next(actual,sentinel) is not sentinel:raise ValueError("extra Rust envelope")
        result=audit(encode(records),OBJECTIVES)
        result["scope"]="synthetic Rust Gate serializer + independently authored Core facts; not a native run"
        return result
    except (StopIteration,ValueError,TypeError) as exc:
        return dict(status="FAIL",reason=str(exc) or "missing Rust envelope")


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("log",type=Path);a=p.parse_args()
    with a.log.open(encoding="utf-8") as f:r=check(f)
    print(json.dumps(r,indent=2))
    return {"PASS":0,"FAIL":1,"BLOCKED":2}[r["status"]]

if __name__=="__main__":raise SystemExit(main())
