#!/usr/bin/env python3
"""CI synthetic Rust approval serializer -> independent Python paired fixture.
No actual operator or SDK call represented."""
import argparse
import json
from pathlib import Path
from fleet_approval import MAGIC,parse,from_hint
from native_fleet_evidence import audit
from advisory_evidence import same
from test_adaptive_native_approval import fixtures,fixture,lines,RUN,COORDS,record

PREFIX="SKYLYN_APPROVAL_FIXTURE "

def check(src):
    try:
        src=list(src)
        requests=[parse(l.encode("ascii")) for l in src if l.startswith(MAGIC+" ")]
        receipts=[json.loads(l[len(PREFIX):]) for l in src if l.startswith(PREFIX)]
        expected=from_hint(RUN,10,fixture()[3]["feedback"]["hint"])
        if len(requests)!=1 or len(receipts)!=1 or not same(requests[0],expected) or not same(receipts[0],expected):
            raise ValueError("Rust approval fixture text/JSON differs from independently expected exact offer")
        rs=fixtures();record(rs,"offer")["request"]=receipts[0];record(rs,"approval")["received"]=requests[0]
        r=audit(lines(rs),COORDS,RUN)
        r["scope"]="synthetic serializer check only; not real external approval or native execution"
        return r
    except (ValueError,TypeError,KeyError,UnicodeError) as exc:
        return dict(status="FAIL",reason=str(exc))

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("log",type=Path);a=p.parse_args()
    with a.log.open(encoding="utf-8") as f:r=check(f)
    print(json.dumps(r,indent=2));return {"PASS":0,"BLOCKED":2,"FAIL":1}[r["status"]]

if __name__=="__main__":raise SystemExit(main())
