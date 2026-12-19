#!/usr/bin/env python3
"""RC9 local-vendor source gate, optional locked test/build and fresh receipt."""
import argparse
import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[1]
VERSION = "skylyn-sc2 beta-1.0-rc9"
RECEIPT = pathlib.Path("runs/rc9-build-receipt.json")
ACTIVE_TOOLS=("tools/match_preflight.py","tools/check_binary_version.py","tools/run_match.py",
              "tools/evaluate_match.py","tools/acceptance_rc9.py","快速查看效果.bat")

def digest_file(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def source_digest(root):
    root=pathlib.Path(root)
    files=[root/x for x in ("Cargo.toml","Cargo.lock","host-probe/Cargo.toml","host-probe/Cargo.lock")]
    files.extend(root/name for name in ACTIVE_TOOLS if (root/name).is_file())
    files.extend(path for path in (root/"tools").glob("*.py") if path.is_file())
    for folder in ("src","tests","host-probe/src","vendor"):
        for path in (root/folder).rglob("*"):
            if path.is_file() and not any(x in ("target",".git","__pycache__") for x in path.relative_to(root).parts):
                files.append(path)
    h=hashlib.sha256()
    for path in sorted(set(files),key=lambda x:x.relative_to(root).as_posix()):
        name=path.relative_to(root).as_posix().encode()
        h.update(len(name).to_bytes(4,"big"));h.update(name);h.update(bytes.fromhex(digest_file(path)))
    return h.hexdigest()

def metadata(root):
    root=pathlib.Path(root)
    errors=[]
    try:
        manifests={f:tomllib.loads((root/f).read_text(encoding="utf-8")) for f in (
            "Cargo.toml","host-probe/Cargo.toml","vendor/rust-sc2/Cargo.toml","vendor/sc2-proto/Cargo.toml")}
        lock=tomllib.loads((root/"host-probe/Cargo.lock").read_text(encoding="utf-8"))["package"]
        rootlock=tomllib.loads((root/"Cargo.lock").read_text(encoding="utf-8"))["package"]
        for name,folder in (("rust-sc2","rust-sc2"),("sc2-proto","sc2-proto")):
            dep=manifests["host-probe/Cargo.toml"]["dependencies"][name]
            expected=(root/"vendor"/folder).resolve()
            if (root/"host-probe"/dep["path"]).resolve()!=expected: errors.append(f"{name} is not local vendor")
            entries=[p for p in lock if p["name"]==name]
            wanted=manifests[f"vendor/{folder}/Cargo.toml"]["package"]["version"]
            if len(entries)!=1 or entries[0].get("source") or entries[0]["version"]!=wanted:
                errors.append(f"{name} lock identity is not the matching path crate")
        for manifest,packages in (("Cargo.toml",rootlock),("Cargo.toml",lock),("host-probe/Cargo.toml",lock)):
            package=manifests[manifest]["package"]
            if package["version"]!="1.0.0-rc.9" or not any(p["name"]==package["name"] and p["version"]==package["version"] and not p.get("source") for p in packages):
                errors.append(f"RC9 manifest/lock mismatch: {manifest}")
        for name in ACTIVE_TOOLS:
            if not (root/name).is_file():errors.append(f"missing RC9 gate tool: {name}")
        fingerprint=source_digest(root)
    except (OSError,KeyError,ValueError,TypeError) as exc:
        errors.append(f"source metadata error: {exc}");fingerprint=None
    versions={}
    for tool in ("cargo","rustc"):
        exe=shutil.which(tool)
        if not exe:
            versions[tool]=None;continue
        try:
            result=subprocess.run([exe,"--version"],capture_output=True,text=True,timeout=20)
            versions[tool]=result.stdout.strip() if result.returncode==0 else None
        except (OSError,subprocess.TimeoutExpired):
            versions[tool]=None
    return {"schema":"skylyn-match-preflight/2","source_status":"PASS" if not errors else "BLOCKED",
            "source_sha256":fingerprint,"errors":errors,"tool_versions":versions,
            "build_status":"UNTESTED" if all(versions.values()) else "BLOCKED_MISSING_TOOLCHAIN",
            "scope":"local metadata/fingerprint only; no SC2 gameplay validation"}

def verify_receipt(root,exe):
    root=pathlib.Path(root);exe=pathlib.Path(exe)
    try:
        receipt=json.loads((root/RECEIPT).read_text(encoding="utf-8"))
        if receipt.get("schema")!="skylyn-match-build/3" or receipt.get("version")!=VERSION:
            return False,"wrong receipt version"
        if receipt.get("source_sha256")!=source_digest(root): return False,"source changed since build"
        if receipt.get("exe_sha256")!=digest_file(exe): return False,"binary changed since build"
        if receipt.get("python_test_exit")!=0 or receipt.get("test_exit")!=0 or receipt.get("build_exit")!=0: return False,"tests/build not successful"
        return True,"verified"
    except (OSError,ValueError,TypeError) as exc:
        return False,str(exc)

def build(root,report):
    root=pathlib.Path(root)
    receipt_path=root/RECEIPT
    receipt_path.unlink(missing_ok=True)
    if report["source_status"]!="PASS" or not all(report["tool_versions"].values()):
        return False
    source=report["source_sha256"]
    target=root/"host-probe/target"
    exe=target/"release"/("protoss-match.exe" if os.name=="nt" else "protoss-match")
    for cmd in ([sys.executable,"-m","unittest","discover","-s","tools","-p","test_*.py"],["cargo","test","--locked"],["cargo","build","--locked","--release",
                  "--manifest-path","host-probe/Cargo.toml","--bin","protoss-match","--target-dir",str(target)]):
        if subprocess.run(cmd,cwd=root).returncode!=0:
            report["build_status"]="FAILED";return False
    result=subprocess.run([str(exe),"--version"],capture_output=True,text=True,cwd=root)
    if result.returncode or result.stdout.strip()!=VERSION or source_digest(root)!=source:
        report["build_status"]="FAILED_IDENTITY";return False
    receipt={"schema":"skylyn-match-build/3","version":VERSION,"source_sha256":source,
             "exe_sha256":digest_file(exe),"python_test_exit":0,"test_exit":0,"build_exit":0,"tool_versions":report["tool_versions"]}
    receipt_path.parent.mkdir(parents=True,exist_ok=True)
    receipt_path.write_text(json.dumps(receipt,indent=2)+"\n",encoding="utf-8")
    report["build_status"]="PASS";return True

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build",action="store_true")
    parser.add_argument("--out",type=pathlib.Path)
    args=parser.parse_args()
    report=metadata(ROOT)
    ok=report["source_status"]=="PASS" and all(report["tool_versions"].values())
    if args.build: ok=build(ROOT,report)
    text=json.dumps(report,indent=2)
    if args.out:
        args.out.parent.mkdir(parents=True,exist_ok=True);args.out.write_text(text+"\n",encoding="utf-8")
    print(text)
    return 0 if ok else 1
if __name__=="__main__":
    sys.exit(main())
