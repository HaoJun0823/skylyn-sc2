import json
import pathlib
import tempfile
import unittest
from match_preflight import RECEIPT, VERSION, digest_file, source_digest, verify_receipt, metadata, ROOT

class RC2GateTests(unittest.TestCase):
    def test_current_vendored_metadata(self):
        report=metadata(ROOT)
        self.assertEqual(report["source_status"],"PASS",report["errors"])
        self.assertEqual(len(report["source_sha256"]),64)
    def test_source_and_binary_tampering_invalidates_receipt(self):
        with tempfile.TemporaryDirectory() as d:
            root=pathlib.Path(d)
            for name in ("Cargo.toml","Cargo.lock","host-probe/Cargo.toml","host-probe/Cargo.lock","src/lib.rs"):
                p=root/name;p.parent.mkdir(parents=True,exist_ok=True);p.write_text("test")
            exe=root/"exe";exe.write_bytes(b"example executable")
            receipt=root/RECEIPT;receipt.parent.mkdir(parents=True)
            receipt.write_text(json.dumps({"schema":"skylyn-match-build/2","version":VERSION,
                "source_sha256":source_digest(root),"exe_sha256":digest_file(exe),"test_exit":0,"build_exit":0}))
            self.assertTrue(verify_receipt(root,exe)[0])
            exe.write_bytes(b"changed")
            self.assertFalse(verify_receipt(root,exe)[0])
            exe.write_bytes(b"example executable")
            (root/"src/lib.rs").write_text("changed")
            self.assertFalse(verify_receipt(root,exe)[0])
