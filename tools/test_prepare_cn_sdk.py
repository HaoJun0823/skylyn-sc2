import unittest
from prepare_cn_sdk import transform

class PatchTests(unittest.TestCase):
    def test_single(self):
        out = transform("    local_map.set_map_path(path.to_string());\n")
        self.assertIn("local_map.set_map_data(skylyn_map_bytes);", out)
        self.assertNotIn("set_map_path", out)
    def test_missing(self):
        with self.assertRaises(ValueError):
            transform("nothing")
    def test_ambiguous(self):
        with self.assertRaises(ValueError):
            transform("a.set_map_path(x);\nb.set_map_path(y);")
