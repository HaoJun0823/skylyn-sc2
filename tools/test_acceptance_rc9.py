import pathlib
import tempfile
import unittest
from acceptance_rc9 import build_schedule,summarize,expected_result,persist
import test_evaluate_match as fixtures

class AcceptanceRC9Tests(unittest.TestCase):
    def test_schedule_interleaves_difficulties_and_deduplicates_maps(self):
        attempts=build_schedule(["A","B","A"],3)
        self.assertEqual(len(attempts),12)
        self.assertEqual([(a["map"],a["difficulty"]) for a in attempts[:4]],
                         [("A","medium"),("A","harder"),("B","medium"),("B","harder")])
        self.assertEqual([a["id"] for a in attempts],list(range(1,13)))
        self.assertTrue(all(a["status"]=="Scheduled" for a in attempts))
        with self.assertRaises(ValueError):build_schedule([],1)
        with self.assertRaises(ValueError):build_schedule(["A"],0)

    def test_matrix_keeps_unrun_and_invalid_in_denominators(self):
        attempts=build_schedule(["A"],3)
        attempts[0].update(status="Submitted",result="Victory")
        attempts[2].update(status="Submitted",result="InvalidOrIncomplete")
        attempts[4].update(status="Running")
        attempts[1].update(status="BlockedBuild")
        m=summarize(attempts)
        self.assertEqual(m["A/medium"]["attempted"],3)
        self.assertEqual(m["A/medium"]["valid_completed"],1)
        self.assertEqual(m["A/medium"]["invalid_or_incomplete"],2)
        self.assertEqual(m["A/medium"]["wins_per_scheduled"],1/3)
        self.assertEqual(m["A/harder"]["unattempted"],3)
        self.assertIsNone(m["A/harder"]["wins_per_attempted"])

    def test_result_requires_exact_config_and_build_identity(self):
        with tempfile.TemporaryDirectory() as d:
            log=pathlib.Path(d)/"one.log"
            parts=fixtures.MatchEvaluationTests()._rc9_log()
            log.write_text("".join(parts),encoding="utf-8")
            receipt={"source_sha256":"a"*64,"exe_sha256":"b"*64}
            expected={"map":"Test Map","difficulty":"harder"}
            self.assertEqual(expected_result(log,expected,receipt),"Defeat")
            self.assertEqual(expected_result(log,dict(expected,map="Other"),receipt),"InvalidOrIncomplete")
            self.assertEqual(expected_result(log,expected,dict(receipt,exe_sha256="c"*64)),"InvalidOrIncomplete")

    def test_manifest_preserves_running_attempt_as_incomplete(self):
        with tempfile.TemporaryDirectory() as d:
            path=pathlib.Path(d)/"manifest.json"
            m={"attempts":build_schedule(["A"],1)}
            m["attempts"][0]["status"]="Running";persist(path,m)
            import json
            saved=json.loads(path.read_text(encoding="utf-8"))
            self.assertEqual(saved["summary"]["A/medium"]["invalid_or_incomplete"],1)
            self.assertEqual(saved["summary"]["A/harder"]["unattempted"],1)
            self.assertFalse(path.with_suffix(".tmp").exists())
