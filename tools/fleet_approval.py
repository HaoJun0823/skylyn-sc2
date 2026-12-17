#!/usr/bin/env python3
"""Explicit one-shot local operator action. Review the offered line yourself.
Only a matching confirmation string creates the approval file atomically.
No game action, polling, automatic approval or Session grant issuance here."""
import argparse
import os
import re
import stat
import tempfile
from pathlib import Path

MAGIC="SKYLYN_APPROVAL_V1"
KEYS=("frame","id","actor","from","to","from_team","to_team","epoch","expires","min_new_samples")
RUN=re.compile(r"[0-9a-f]{32}")
UINT=re.compile(r"0|[1-9][0-9]*")
MAX_BYTES=512

def valid_run(s):
    return type(s) is str and RUN.fullmatch(s) is not None

def parse(raw):
    if len(raw)>MAX_BYTES or not raw.isascii():raise ValueError("invalid approval bytes")
    parts=re.split(r"[ \t\n\f\r]+",raw.decode("ascii").strip(" \t\n\f\r"))
    if len(parts)!=12 or parts[0]!=MAGIC or not valid_run(parts[1]):raise ValueError("invalid approval format")
    if any(not UINT.fullmatch(x) or int(x)>=2**64 for x in parts[2:]):raise ValueError("invalid integer")
    return dict(run=parts[1],**dict(zip(KEYS,map(int,parts[2:]))))

def encode(r):
    return (" ".join([MAGIC,r["run"],*(str(r[k]) for k in KEYS)])+"\n").encode("ascii")

def from_hint(run,frame,h):
    return dict(run=run,frame=frame,id=90,actor=h["actor"],**{"from":h["from"],"to":h["to"]},
                from_team=h["from_team"],to_team=h["to_team"],epoch=h["expected_epoch"],
                expires=h["expires"],min_new_samples=h["min_new_samples"])

def read_offer(path):
    path=Path(path)
    if path.is_symlink() or not stat.S_ISREG(path.stat().st_mode):raise ValueError("offer must be regular file")
    with path.open("rb") as f:r=parse(f.read(MAX_BYTES+1))
    if path.name!=f'offer-{r["frame"]}.txt' or r["id"]!=90 or r["epoch"]!=1 or r["min_new_samples"]!=2 or r["expires"]<=r["frame"] or any(r[k]==0 for k in ("actor","from","to","from_team","to_team")) or r["from"]==r["to"] or r["from_team"]==r["to_team"]:
        raise ValueError("not a valid experiment offer")
    return r

def confirmation(r):
    return f'{r["run"]}:{r["frame"]}:{r["actor"]}'

def approve(path,confirm):
    path=Path(path);r=read_offer(path)
    if confirm!=confirmation(r):raise ValueError("confirmation must exactly match run:frame:actor")
    target=path.with_name(f'approval-{r["frame"]}.txt')
    # Same-directory temp, atomic create-if-absent hard link; never overwrite.
    # Requires a local filesystem supporting hard links. No fallback to a
    # partially written mailbox file if publication is unsupported.
    fd,tmp=tempfile.mkstemp(prefix=".approval-",dir=path.parent)
    try:
        with os.fdopen(fd,"wb") as f:
            f.write(encode(r));f.flush();os.fsync(f.fileno())
        os.link(tmp,target)
    finally:
        os.unlink(tmp)
    return target

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--offer",required=True,type=Path)
    p.add_argument("--confirm",required=True,help="exact run:frame:actor from the reviewed offer")
    a=p.parse_args()
    try:out=approve(a.offer,a.confirm)
    except (ValueError,OSError) as exc:p.error(str(exc))
    print(f"Approval file created: {out} (not yet accepted by Session)")

if __name__=="__main__":main()
