"""Run from examples/agent after rgb gen and rgb build. Standard library only."""
import itertools
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


def oracle(job):
    results = job["results"]
    route = "stop" if 2 in results else "fix" if 1 in results else "review"
    return {"id": job["id"], "route": route, "total": len(results),
            "failed": results.count(1), "blocked": results.count(2)}


def environment(ledger, offline=False):
    env = os.environ.copy()
    env.pop("RGB_PARTS", None)
    if offline:
        env["RGB_PARTS"] = str(ledger.parent / "absent")
    return env


def show(message):
    if sys.argv[1:] == ["--demo"]:
        print(message, flush=True)


class Replay(unittest.TestCase):
    def test_tool(self):
        with tempfile.TemporaryDirectory() as folder:
            ledger = Path(folder) / "jobs"
            cmd = [str(Path("build/agent").resolve()), str(ledger)]

            def run(job, *, offline=False, error=False):
                data = job if isinstance(job, bytes) else json.dumps(job).encode()
                env = environment(ledger, offline)
                p = subprocess.run(cmd, input=data, capture_output=True, env=env, timeout=20)
                if error:
                    self.assertNotEqual(p.returncode, 0)
                    self.assertEqual(p.stdout, b"")
                else:
                    self.assertEqual(p.returncode, 0, p.stderr)
                    self.assertEqual(json.loads(p.stdout), oracle(job))
                    return json.loads(p.stdout)

            # Closing the only reader before sending the job forces a real delivery failure.
            job = {"id": "ci-17", "results": [0, 1, 2]}
            show("1. Submit ci-17 with one pass, one failure and one blocker. Close the reply pipe.")
            with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, env=environment(ledger)) as p:
                p.stdout.close()
                try:
                    p.stdin.write(json.dumps(job).encode())
                    p.stdin.close()
                    self.assertNotEqual(p.wait(timeout=20), 0)
                except BaseException:
                    p.kill()
                    raise
                self.assertIn(b"BrokenPipe", p.stderr.read())
            saved = ledger.read_bytes()
            self.assertEqual(len(saved.splitlines()), 1)
            self.assertEqual(json.loads(saved)["event"], {"results": job["results"], "answer": oracle(job)})
            show("2. Delivery failed. The ledger holds one decision. Retry with both workers offline.")
            reply = run(job, offline=True)
            self.assertEqual(ledger.read_bytes(), saved)
            show("3. Recovered " + json.dumps(reply, sort_keys=True))
            run({**job, "id": "unknown"}, offline=True, error=True)
            run({**job, "results": [2, 1, 0]}, error=True)
            self.assertEqual(ledger.read_bytes(), saved)
            show("4. Same ID with changed inputs refused. Still one event, ledger bytes unchanged.")
            for bad in (b'["ci-17",[0,1,2]]', b"{", b" " * 8193, {}, {**job, "id": ""}, {**job, "command": "merge"},
                        *({**job, "results": r} for r in ([], [-1], [3], [True], [0] * 257))):
                run(bad, error=True)
            self.assertEqual(ledger.read_bytes(), saved)

            for i, results in enumerate(itertools.product(range(3), repeat=3)):
                run({"id": f"job-{i}", "results": results})
            run({"id": "max", "results": [0] * 256})
            run(job, offline=True)
            self.assertEqual(len(ledger.read_bytes().splitlines()), 29)


if __name__ == "__main__":
    if sys.argv[1:] == ["--demo"]:
        result = unittest.TestResult()
        Replay("test_tool").run(result)
        if not result.wasSuccessful() or result.testsRun != 1:
            raise SystemExit(str(result.failures + result.errors))
        show("Verified 27 routes against Python. Passing checks go to human review. No external action.")
    else:
        unittest.main()
