import pathlib
import sys
import tempfile
import unittest
from run_match import run_command

class RunMatchTests(unittest.TestCase):
    def test_exit_code_and_unique_logs(self):
        with tempfile.TemporaryDirectory() as d:
            code,a=run_command([sys.executable,"-c","print('test run'); raise SystemExit(7)"],d,echo=False)
            code2,b=run_command([sys.executable,"-c","print('test run 2')"],d,echo=False)
            self.assertEqual((code,code2),(7,0))
            self.assertNotEqual(a,b)
            self.assertIn("SKYLYN_MATCH_PROCESS exit_code=7",a.read_text())
            self.assertIn("SKYLYN_MATCH_PROCESS exit_code=0",b.read_text())
            self.assertEqual(pathlib.Path(d,"LAST_LOG.txt").read_text(),str(b.resolve()))
    def test_missing_executable_retains_failure(self):
        with tempfile.TemporaryDirectory() as d:
            code,path=run_command([str(pathlib.Path(d,"not-an-executable"))],d,echo=False)
            self.assertEqual(code,125)
            self.assertIn("SKYLYN_MATCH_PROCESS exit_code=125",path.read_text())
