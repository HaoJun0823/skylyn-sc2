import pathlib
import sys
import tempfile
import unittest
from run_match import run_command

# run_match.py writes logs with encoding="utf-8". Read them back explicitly as
# UTF-8 too: on Chinese Windows the locale default is GBK and would raise
# UnicodeDecodeError whenever a log contains non-ASCII bytes (e.g. a localized
# system error message). -- skylyn-cn-compat
class RunMatchTests(unittest.TestCase):
    def test_exit_code_and_unique_logs(self):
        with tempfile.TemporaryDirectory() as d:
            code,a=run_command([sys.executable,"-c","print('test run'); raise SystemExit(7)"],d,echo=False)
            code2,b=run_command([sys.executable,"-c","print('test run 2')"],d,echo=False)
            self.assertEqual((code,code2),(7,0))
            self.assertNotEqual(a,b)
            self.assertIn("SKYLYN_MATCH_PROCESS exit_code=7",a.read_text(encoding="utf-8"))
            self.assertIn("SKYLYN_MATCH_PROCESS exit_code=0",b.read_text(encoding="utf-8"))
            self.assertEqual(pathlib.Path(d,"LAST_LOG.txt").read_text(encoding="utf-8"),str(b.resolve()))
    def test_missing_executable_retains_failure(self):
        with tempfile.TemporaryDirectory() as d:
            code,path=run_command([str(pathlib.Path(d,"not-an-executable"))],d,echo=False)
            self.assertEqual(code,125)
            self.assertIn("SKYLYN_MATCH_PROCESS exit_code=125",path.read_text(encoding="utf-8"))
