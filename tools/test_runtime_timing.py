import unittest
from runtime_timing import audit, PREFIX


def rec(i, frame, elapsed, interval, delta):
    import json
    return PREFIX + json.dumps({"schema": 1, "iteration": i, "frame": frame,
        "callback_elapsed_us": elapsed, "callback_interval_us": interval,
        "frame_delta": delta})


class RuntimeTimingTests(unittest.TestCase):
    def test_valid_wall_clock_series(self):
        result = audit([rec(0, 10, 100, None, None), rec(1, 12, 250, 16000, 2),
                        rec(2, 14, 200, 17000, 2)])
        self.assertEqual(result["status"], "PASS")
        self.assertEqual(result["samples"], 3)
        self.assertEqual(result["callback_elapsed_us"]["max"], 250)
        self.assertEqual(result["game_frame_delta"]["median"], 2)

    def test_insufficient_samples_is_blocked(self):
        result = audit([rec(0, 10, 100, None, None)])
        self.assertEqual(result["status"], "BLOCKED")

    def test_rejects_frame_regression(self):
        result = audit([rec(0, 10, 100, None, None), rec(1, 9, 200, 10, -1)])
        self.assertEqual(result["status"], "FAIL")

    def test_rejects_non_monotonic_iteration(self):
        result = audit([rec(1, 10, 100, None, None), rec(1, 11, 200, 10, 1)])
        self.assertEqual(result["status"], "FAIL")

    def test_rejects_missing_callback_record(self):
        result = audit([rec(10, 100, 100, None, None), rec(12, 104, 200, 10, 4)])
        self.assertEqual(result["status"], "FAIL")
        self.assertIn("iteration gap", result["reason"])

    def test_accepts_repeated_game_frame_when_callbacks_are_contiguous(self):
        result = audit([rec(4, 100, 100, None, None), rec(5, 100, 200, 10, 0)])
        self.assertEqual(result["status"], "PASS")
        self.assertEqual(result["game_frame_delta"]["zero_delta_samples"], 1)

    def test_rejects_missing_interval(self):
        result = audit([rec(0, 10, 100, None, None), rec(1, 11, 200, None, 1)])
        self.assertEqual(result["status"], "FAIL")


if __name__ == "__main__":
    unittest.main()
