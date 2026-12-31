"""Exercise the real renderer in a temporary checkout with the archived fixture."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


class Page(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        root = Path(work.name)
        here = Path(__file__).resolve().parent
        self.rows = json.loads((here.parents[2] / "docs/performance/results.json").read_text())
        self.page = root / "examples/bench/python/page.py"
        self.page.parent.mkdir(parents=True)
        self.page.write_bytes((here / "page.py").read_bytes())
        self.data = root / "examples/bench/results/latest.json"
        self.data.parent.mkdir()
        self.doc = root / "docs/PERFORMANCE.md"
        self.doc.parent.mkdir()
        self.doc.write_text("<!-- numbers -->\n<!-- /numbers -->")

    def render(self, rows, publish=True, valid=True):
        self.data.write_text(json.dumps(rows))
        command = [sys.executable, "-B", "-O", str(self.page)]
        result = subprocess.run(command + (["--publish"] if publish else []), capture_output=True, text=True)
        self.assertEqual(result.returncode == 0, valid, result.stderr)
        self.assertEqual((self.doc.parent / "performance").exists(), valid and publish)
        return result.stdout

    def test_refresh_needs_five_rounds(self):
        # An archived label cannot stand in for a fresh checkout's Git identity.
        for row in self.rows:
            row["computer"].pop("commit", None)
            row["computer"].pop("tree", None)
            row["computer"]["source_label"] = "example fixture"
        self.render(self.rows, valid=False)
        for row in self.rows:
            row["computer"].pop("source_label", None)
            row["computer"].update(commit="a" * 40, tree="b" * 40)
        self.render([], publish=False, valid=False)
        self.render(self.rows[:1], valid=False)
        self.render(self.rows + [dict(self.rows[0], round=6, python_first=True)], valid=False)
        self.render(self.rows)
        self.assertIn("Median of 5 rounds", self.doc.read_text())

    def test_verify_archive(self):
        archive = self.doc.parent / "performance"
        archive.mkdir()
        (archive / "results.json").write_text(json.dumps(self.rows))
        command = [sys.executable, "-B", "-O", str(self.page), "--verify"]
        # The temporary document has no matching table or figures.
        result = subprocess.run(command, capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("does not match", result.stderr)

    def test_dirty_build_is_for_local_use_only(self):
        for row in self.rows:
            row["computer"]["dirty"] = True
        self.render(self.rows, valid=False)
        self.render(self.rows, publish=False)

    def test_local_runs_without_pinning_or_rss(self):
        for row in self.rows:
            row.pop("one_processor", None)
            row["rule"]["blood"].pop("memory_kib", None)
        for n in (1, 2):
            self.assertNotIn("Peak RSS", self.render(self.rows[:n], publish=False))

    def test_incomplete_or_inconsistent_results(self):
        row = self.rows[2]
        for obj, key, value in [
            (row, "round", 1), (row["computer"], "processors", 12345),
            (row, "incidents", row["incidents"][:-1]), (row["report"][0], "numbers", 9),
            (row["scan"], "goose_ms", float("nan")), (row["report"][1], "rust_us", 0),
            (row["ledger"]["record_us"], "p99", float("inf")),
        ]:
            with self.subTest(key=key):
                saved, obj[key] = obj[key], value
                self.render(self.rows, valid=False)
                obj[key] = saved


if __name__ == "__main__":
    unittest.main()
