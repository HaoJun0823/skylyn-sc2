"""Mocked runner tests: no actual native process launched."""
import tempfile
from pathlib import Path
from unittest.mock import patch
import unittest
import fleet_experiment as exp
import validate
from fleet_approval import encode,from_hint
from test_adaptive_native_approval import fixtures,lines,COORDS,record,fixture,unapproved

REV="a"*40

class RunnerTests(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.addCleanup(self.tmp.cleanup)
        self.root=Path(self.tmp.name);(self.root/"host-probe").mkdir()
        (self.root/"Cargo.toml").write_text("[package]\nname='fixture'\n")
        (self.root/"host-probe/Cargo.lock").write_text(
            f'[[package]]\nname="rust-sc2"\nversion="0.1.0"\nsource="git+https://github.com/UltraMachine/rust-sc2#{REV}"\n')
        self.out=self.root/"run"
    def preflight(self,root,out,scope,timeout):
        out.mkdir()
        return dict(overall="PASS",source_sha256=validate.source_manifest(root),locks=validate.lock_evidence(root,out))
    def runtime(self,name,argv,root,out,timeout,artifacts="exact",decision="issued"):
        from runtime_timing import PREFIX
        import json
        run=argv[-3];inbox=Path(argv[-2])
        self.assertEqual(argv[-8],"--military-fleet-adaptive")
        self.assertEqual(argv[-1],"10000")
        rs=fixtures(fixture() if decision=="issued" else unapproved(),decision,run=run)
        request=record(rs,"offer")["request"]
        if artifacts!="missing":
            (inbox/f'offer-{request["frame"]}.txt').write_bytes(encode(request))
            if decision=="issued":
                approved={**request,"actor":41} if artifacts=="tampered" else request
                (inbox/f'approval-{request["frame"]}.txt').write_bytes(encode(approved))
        timing=[{"schema":1,"iteration":i,"frame":100+i*2,"callback_elapsed_us":120+i*7,
                 "callback_interval_us":None if i==0 else 17000+i*100,"frame_delta":None if i==0 else 2}
                for i in range(3)]
        p=out/"native.log";p.write_text("\n".join(lines(rs)+[PREFIX+json.dumps(row) for row in timing])+"\n")
        return dict(status="PASS",log=p.name,sha256=validate.digest(p))
    def run_mock(self,pre=None,runtime=None,wait=10000):
        with patch("fleet_experiment.validate.run_validation",side_effect=pre or self.preflight), \
             patch("fleet_experiment.validate.execute",side_effect=runtime or self.runtime) as execute, \
             patch("fleet_experiment.shutil.which",return_value="/fake/cargo"):
            r=exp.run(self.root,self.out,"fixture",COORDS,REV,adaptive=True,wait_ms=wait)
        return r,execute
    def test_exact_artifact_and_locked_launch(self):
        r,e=self.run_mock();self.assertEqual(r["overall"],"PASS",r)
        self.assertEqual(len(r["run_id"]),32)
        self.assertEqual(len(r["approval_artifacts"]),2)
        self.assertIn("--locked",e.call_args.args[1])
        self.assertEqual(r["conformance"],"NOT_EVALUATED")
    def test_missing_artifact_blocks(self):
        r,_=self.run_mock(runtime=lambda *a:self.runtime(*a,artifacts="missing"))
        self.assertEqual(r["overall"],"BLOCKED",r)
        self.assertIn("approval_artifacts_error",r)
    def test_tampered_artifact_blocks(self):
        r,_=self.run_mock(runtime=lambda *a:self.runtime(*a,artifacts="tampered"))
        self.assertEqual(r["overall"],"BLOCKED",r)
    def test_timeout_no_grant_blocks(self):
        r,_=self.run_mock(runtime=lambda *a:self.runtime(*a,decision="timeout"))
        self.assertEqual(r["overall"],"BLOCKED",r)
    def test_preflight_block_creates_no_inbox(self):
        r,e=self.run_mock(pre=lambda *a:dict(overall="BLOCKED"))
        self.assertEqual(r["runtime"]["status"],"NOT_RUN")
        e.assert_not_called();self.assertFalse((self.out/"approval-inbox").exists())
    def test_bad_wait_rejected(self):
        for w in (0,99,30001,True):
            with self.assertRaises(ValueError):exp.run(self.root,self.out,"fixture",COORDS,REV,adaptive=True,wait_ms=w)

if __name__=="__main__":unittest.main()
