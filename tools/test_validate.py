"""Tests of the evidence collector, not Rust or SC2 conformance tests."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import validate

class ValidationTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        (self.root / "Cargo.toml").write_text("[package]\nname='fixture'\n", encoding="utf-8")
        self.out = self.root / "evidence"

    def test_missing_tools_are_blocked_not_pass(self):
        with patch("validate.shutil.which", return_value=None):
            r = validate.run_validation(self.root, self.out, "all")
        self.assertEqual(r["overall"], "BLOCKED")
        self.assertEqual(r["exit_code"], 2)
        self.assertEqual(len(r["checks"]), 3)
        self.assertTrue(all(c["status"] == "BLOCKED" for c in r["checks"].values()))
        self.assertEqual(r["runtime"]["status"], "NOT_RUN")
        self.assertEqual(r["conformance"], "NOT_EVALUATED")
        self.assertEqual(json.loads((self.out / "report.json").read_text(encoding="utf-8")), r)

    def test_nonzero_exit_is_fail(self):
        with patch("validate.shutil.which", return_value="fake-cargo"), \
             patch("validate.subprocess.run", return_value=subprocess.CompletedProcess([], 101)):
            r = validate.run_validation(self.root, self.out, "native")
        self.assertEqual(r["overall"], "FAIL")
        self.assertEqual(r["checks"]["native_compile"]["exit_code"], 101)

    def test_timeout_is_blocked(self):
        with patch("validate.shutil.which", return_value="fake-cargo"), \
             patch("validate.subprocess.run", side_effect=subprocess.TimeoutExpired([], 1)):
            r = validate.run_validation(self.root, self.out, "core", 1)
        self.assertEqual(r["overall"], "BLOCKED")
        self.assertEqual(r["checks"]["core_tests"]["reason"], "timeout")

    def test_zero_exit_is_only_check_pass(self):
        with patch("validate.shutil.which", return_value="fake-cargo"), \
             patch("validate.subprocess.run", return_value=subprocess.CompletedProcess([], 0)):
            r = validate.run_validation(self.root, self.out, "core")
        self.assertEqual(r["overall"], "PASS")
        self.assertEqual(set(r["checks"]), {"core_tests", "core_demo"})
        self.assertEqual(r["runtime"]["status"], "NOT_RUN")
        self.assertEqual(r["conformance"], "NOT_EVALUATED")
        for check in r["checks"].values():
            self.assertEqual(check["sha256"], validate.digest(self.out / check["log"]))

    def test_lock_is_copied_and_source_recorded(self):
        host = self.root / "host-probe"
        host.mkdir()
        lock = host / "Cargo.lock"
        lock.write_text('version = 3\n[[package]]\nname = "rust-sc2"\nversion = "0.1.0"\n'
                        'source = "git+https://example.invalid/repo#fixture"\n', encoding="utf-8")
        self.out.mkdir()
        r = validate.lock_evidence(self.root, self.out)
        self.assertEqual(r["native"]["rust_sc2_sources"][0]["source"],
                         "git+https://example.invalid/repo#fixture")
        self.assertEqual((self.out / r["native"]["file"]).read_bytes(), lock.read_bytes())

    def test_real_child_process_log_and_exit_code(self):
        self.out.mkdir()
        r = validate.execute("fixture", [sys.executable, "-S", "-c",
            "print('evidence marker'); raise SystemExit(3)"], self.root, self.out, 30)
        self.assertEqual(r["status"], "FAIL")
        self.assertEqual(r["exit_code"], 3)
        self.assertIn("evidence marker", (self.out / r["log"]).read_text(encoding="utf-8"))
        self.assertEqual(r["sha256"], validate.digest(self.out / r["log"]))

    def test_existing_report_directory_is_not_overwritten(self):
        self.out.mkdir()
        with self.assertRaises(FileExistsError):
            validate.run_validation(self.root, self.out)

    def test_changed_source_invalidates_pass(self):
        def mutate(*args, **kwargs):
            (self.root / "Cargo.toml").write_text("changed", encoding="utf-8")
            return subprocess.CompletedProcess([], 0)
        with patch("validate.shutil.which", return_value="fake-cargo"), \
             patch("validate.subprocess.run", side_effect=mutate):
            r = validate.run_validation(self.root, self.out, "core")
        self.assertFalse(r["source_unchanged_during_run"])
        self.assertEqual(r["overall"], "BLOCKED")

if __name__ == "__main__":
    unittest.main()
