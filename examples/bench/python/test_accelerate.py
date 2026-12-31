import contextlib
import io
import unittest

import numpy as np

import accelerate as demo


class LiveDemo(unittest.TestCase):
    def test_slower_rust_is_visible(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            demo.display("Demo", {"Rust": [2] * demo.ROUNDS, "NumPy": [1] * demo.ROUNDS})
        self.assertIn("0.50x", out.getvalue())
        self.assertIn(f"0/{demo.ROUNDS}", out.getvalue())

    def test_threshold_crossing_and_exact_ranks(self):
        a = np.array([0.9] * 33 + [demo.LIMIT] + [0.9] * 3 + [-1.0])
        self.assertEqual(demo.vector(a), 2)
        self.assertEqual(demo.native.incidents(a, demo.LIMIT), 2)
        for fn in (demo.sort, demo.partition, demo.native.report):
            demo.check(fn(a), (38, a.mean(), 0.9, 0.9, 0.9, 0.9))

    def test_mismatch_stops_a_timed_run(self):
        wrong = iter([2, 1])
        with self.assertRaises(ValueError):
            demo.measure({"wrong": lambda: next(wrong)}, 2, 1)

    def test_reject_wrong_ranks_and_nonfinite_means(self):
        for index, value in [(3, 1.0000000000001), (1, np.inf), (1, np.nan)]:
            wrong = [1] * 6
            wrong[index] = value
            with self.assertRaises(ValueError):
                demo.check(wrong, [1] * 6)


if __name__ == "__main__":
    unittest.main()
