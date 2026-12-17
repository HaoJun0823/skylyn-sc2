import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import native_readiness


SDK_REV = "0123456789abcdef0123456789abcdef01234567"


class NativeReadinessTests(unittest.TestCase):
    def make_root(self, root, *, channel="1.88.0", lock_source=None, lock=True):
        (root / "rust-toolchain.toml").write_text(
            f'[toolchain]\nchannel = "{channel}"\n', encoding="utf-8")
        host = root / "host-probe"
        host.mkdir()
        (host / "Cargo.toml").write_text(
            '[package]\nname="probe"\nversion="0.1.0"\n'
            '[dependencies]\nrust-sc2 = { git = "https://github.com/UltraMachine/rust-sc2" }\n',
            encoding="utf-8")
        if lock:
            source = lock_source or (
                "git+https://github.com/UltraMachine/rust-sc2#" + SDK_REV)
            (host / "Cargo.lock").write_text(
                'version = 4\n\n[[package]]\nname = "rust-sc2"\nversion = "1.1.2"\n'
                f'source = "{source}"\n', encoding="utf-8")

    def test_missing_lock_is_blocked(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d); self.make_root(root, lock=False)
            with patch.object(native_readiness.shutil, "which", return_value=None):
                result = native_readiness.check(root)
            self.assertEqual(result["status"], "BLOCKED")
            self.assertTrue(any("Cargo.lock missing" in e for e in result["errors"]))

    def test_floating_stable_toolchain_is_blocked(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d); self.make_root(root, channel="stable")
            with patch.object(native_readiness.shutil, "which", return_value=None):
                result = native_readiness.check(root)
            self.assertTrue(any("exact x.y.z" in e for e in result["errors"]))

    def test_bad_sdk_revision_is_blocked(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            self.make_root(root, lock_source="git+https://github.com/UltraMachine/rust-sc2#main")
            with patch.object(native_readiness.shutil, "which", return_value=None):
                result = native_readiness.check(root)
            self.assertTrue(any("40-hex commit" in e for e in result["errors"]))

    def test_wrong_sdk_repository_is_blocked(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            self.make_root(root, lock_source="git+https://example.com/fork/rust-sc2#" + SDK_REV)
            with patch.object(native_readiness.shutil, "which", return_value=None):
                result = native_readiness.check(root)
            self.assertTrue(any("40-hex commit" in e for e in result["errors"]))

    def test_missing_toolchain_file_is_blocked(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d); self.make_root(root)
            (root / "rust-toolchain.toml").unlink()
            with patch.object(native_readiness.shutil, "which", return_value=None):
                result = native_readiness.check(root)
            self.assertTrue(any("rust-toolchain.toml missing" in e for e in result["errors"]))

    def test_correct_metadata_still_requires_tools(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d); self.make_root(root)
            with patch.object(native_readiness.shutil, "which", return_value=None):
                result = native_readiness.check(root)
            self.assertEqual(result["status"], "BLOCKED")
            self.assertEqual(result["rust_sc2"][0]["revision"], SDK_REV)
            self.assertTrue(any("cargo executable unavailable" in e for e in result["errors"]))

    def test_fully_pinned_metadata_and_available_tools_pass_readiness(self):
        class Result:
            returncode = 0
            stdout = "cargo 1.88.0" 
        with tempfile.TemporaryDirectory() as d:
            root = Path(d); self.make_root(root)
            with patch.object(native_readiness.shutil, "which", side_effect=lambda name: f"/fake/{name}"):
                with patch.object(native_readiness.subprocess, "run", return_value=Result()):
                    result = native_readiness.check(root)
            self.assertEqual(result["status"], "PASS")
            self.assertEqual(result["rust_sc2"][0]["revision"], SDK_REV)


if __name__ == "__main__":
    unittest.main()
