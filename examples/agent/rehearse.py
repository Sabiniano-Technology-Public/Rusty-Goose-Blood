"""Check a longer history with a single writer and fresh, temporary state."""
import json
import random
import subprocess
import tempfile
from pathlib import Path

from check import environment, oracle


def main():
    rng = random.Random(3105)
    jobs = [{"id": f"attempt-{i:05d}", "results": [
        rng.randrange(1 + i % 3) for _ in range(rng.randint(1, 32))
    ]} for i in range(500)]
    with tempfile.TemporaryDirectory() as directory:
        ledger = Path(directory) / "jobs"
        command = [str(Path("build/agent").resolve()), str(ledger)]

        def request(job, offline=False, conflict=False):
            p = subprocess.run(command, input=json.dumps(job).encode(), capture_output=True,
                               env=environment(ledger, offline), timeout=20)
            if conflict:
                if not p.returncode or p.stdout or b"already used" not in p.stderr:
                    raise ValueError(f"Expected a conflict for {job['id']}")
            elif p.returncode or json.loads(p.stdout) != oracle(job):
                raise ValueError(f"Incorrect decision for {job['id']}: {p.stderr!r}")
            return p.stdout

        replies = {job["id"]: request(job) for job in jobs}
        before = ledger.read_bytes()
        ids = [json.loads(line)["event"]["answer"]["id"] for line in before.splitlines()]
        if ids != list(replies):
            raise ValueError("Missing, reordered or duplicate decisions")
        rng.shuffle(jobs)
        for job in jobs:
            if request(job, offline=True) != replies[job["id"]]:
                raise ValueError("Offline replay changed a reply")
        for job in jobs[:50]:
            request({**job, "results": job["results"] + [0]}, offline=True, conflict=True)
        if ledger.read_bytes() != before:
            raise ValueError("Replay or conflict changed the ledger")
        print("500 decisions, 500 offline replays, 50 conflicts rejected. Ledger unchanged.")


if __name__ == "__main__":
    main()
