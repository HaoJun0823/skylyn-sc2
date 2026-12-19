"""Synthetic process/preflight tests; no SC2 launches."""
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch
import fleet_experiment as exp
import validate
from test_native_fleet_evidence import fixtures,encode,OBJECTIVES,synthetic_rows

REV="a"*40

class ExperimentTests(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.addCleanup(self.tmp.cleanup)
        self.root=Path(self.tmp.name);(self.root/"host-probe").mkdir()
        (self.root/"Cargo.toml").write_text("[package]\nname='fixture'\n")
        self.lock=self.root/"host-probe/Cargo.lock";self.out=self.root/"run"
        self.lock.write_text(f'[[package]]\nname="rust-sc2"\nversion="0.1.0"\nsource="git+https://github.com/UltraMachine/rust-sc2#{REV}"\n')
    def preflight(self,root,out,scope,timeout):
        out.mkdir()
        return dict(overall="PASS",source_sha256=validate.source_manifest(root),locks=validate.lock_evidence(root,out))
    def runtime(self,name,argv,root,out,timeout,records=None,status="PASS"):
        from runtime_timing import PREFIX
        import json
        timing=[{"schema":1,"iteration":i,"frame":100+i*2,"callback_elapsed_us":100+i*5,
                 "callback_interval_us":None if i==0 else 16000+i*100,"frame_delta":None if i==0 else 2}
                for i in range(3)]
        p=out/"native.log";p.write_text("\n".join(encode(fixtures() if records is None else records)+
            [PREFIX+json.dumps(row) for row in timing])+"\n")
        return dict(status=status,log=p.name,sha256=validate.digest(p))
    def run_mock(self,pre=None,runtime=None,revision=REV,wine=False):
        with patch("fleet_experiment.validate.run_validation",side_effect=pre or self.preflight), \
             patch("fleet_experiment.validate.execute",side_effect=runtime or self.runtime) as execute, \
             patch("fleet_experiment.shutil.which",return_value="/fake/cargo"):
            r=exp.run(self.root,self.out,"fixture",OBJECTIVES,revision,wine=wine)
        return r,execute
    def test_locked_launch_and_audit(self):
        r,e=self.run_mock(wine=True)
        self.assertEqual(r["overall"],"PASS",r)
        argv=e.call_args.args[1];self.assertIn("--locked",argv)
        self.assertIn("wine_sc2",argv);self.assertIn("protoss-military",argv)
        self.assertEqual(argv[-6:],["fixture","--military-fleet-evaluation","30.0","2.0","2.0","30.0"])
        self.assertEqual(r["conformance"],"NOT_EVALUATED")
    def test_preflight_block_no_launch(self):
        r,e=self.run_mock(pre=lambda *a:dict(overall="BLOCKED"))
        self.assertEqual(r["overall"],"BLOCKED");self.assertEqual(r["runtime"]["status"],"NOT_RUN")
        e.assert_not_called()
    def test_missing_cargo_real_preflight(self):
        with patch("validate.shutil.which",return_value=None):
            r=exp.run(self.root,self.out,"fixture",OBJECTIVES,REV)
        self.assertEqual(r["overall"],"BLOCKED")
        self.assertEqual(r["runtime"]["status"],"NOT_RUN")
    def test_wrong_revision_blocks(self):
        r,e=self.run_mock(revision="b"*40);self.assertEqual(r["overall"],"BLOCKED");e.assert_not_called()
    def test_wrong_repo_blocks(self):
        self.lock.write_text(self.lock.read_text(encoding="utf-8").replace("UltraMachine","Other"))
        r,e=self.run_mock();self.assertEqual(r["overall"],"BLOCKED");e.assert_not_called()
    def test_ambiguous_revision_blocks(self):
        self.lock.write_text(self.lock.read_text(encoding="utf-8")*2)
        r,e=self.run_mock();self.assertEqual(r["overall"],"BLOCKED");e.assert_not_called()
    def test_missing_lock_blocks(self):
        self.lock.unlink()
        r,e=self.run_mock();self.assertEqual(r["overall"],"BLOCKED");e.assert_not_called()
    def test_changed_lock_after_preflight_blocks(self):
        def pre(*a):
            r=self.preflight(*a);self.lock.write_text(self.lock.read_text(encoding="utf-8")+"# changed\n");return r
        r,e=self.run_mock(pre=pre);self.assertEqual(r["overall"],"BLOCKED");e.assert_not_called()
    def test_source_changed_after_preflight_blocks(self):
        def pre(*a):
            r=self.preflight(*a);(self.root/"Cargo.toml").write_text("changed");return r
        r,e=self.run_mock(pre=pre);self.assertEqual(r["overall"],"BLOCKED");e.assert_not_called()
    def test_incomplete_progress_blocks(self):
        r,_=self.run_mock(runtime=lambda *a:self.runtime(*a,records=fixtures(synthetic_rows()[:2])))
        self.assertEqual(r["overall"],"BLOCKED",r)
    def test_timeout_not_pass_even_good_trace(self):
        r,_=self.run_mock(runtime=lambda *a:self.runtime(*a,status="BLOCKED"))
        self.assertEqual(r["overall"],"BLOCKED",r)
    def test_missing_runtime_timing_blocks_pilot(self):
        def runtime(name,argv,root,out,timeout,records=None,status="PASS"):
            p=out/"native.log";p.write_text("\n".join(encode(fixtures() if records is None else records))+"\n")
            return dict(status=status,log=p.name,sha256=validate.digest(p))
        r,_=self.run_mock(runtime=runtime)
        self.assertEqual(r["overall"],"BLOCKED",r)
        self.assertEqual(r["runtime_timing"]["status"],"BLOCKED")
    def test_process_fail(self):
        r,_=self.run_mock(runtime=lambda *a:self.runtime(*a,status="FAIL"))
        self.assertEqual(r["overall"],"FAIL",r)
    def test_changed_log_blocks(self):
        def runtime(*a):
            r=self.runtime(*a);r["sha256"]="bogus";return r
        r,_=self.run_mock(runtime=runtime);self.assertEqual(r["overall"],"BLOCKED",r)
    def test_changed_source_during_run(self):
        def runtime(*a):
            r=self.runtime(*a);(self.root/"Cargo.toml").write_text("changed");return r
        r,_=self.run_mock(runtime=runtime);self.assertEqual(r["overall"],"BLOCKED",r)
    def test_invalid_coordinates(self):
        for p in ([[1,1],[1,1]],[[0,1],[2,3]],[[float("nan"),2],[3,4]],[[1,2],[1+1e-10,2]]):
            with self.assertRaises(ValueError):exp.normalize(p)
    def test_bad_revision_or_timeout(self):
        with self.assertRaises(ValueError):exp.run(self.root,self.out,"fixture",OBJECTIVES,"abc")
        with self.assertRaises(ValueError):exp.run(self.root,self.out,"fixture",OBJECTIVES,REV,0)
    def test_no_overwrite(self):
        self.out.mkdir()
        with self.assertRaises(FileExistsError):exp.run(self.root,self.out,"fixture",OBJECTIVES,REV)

if __name__=="__main__":unittest.main()
