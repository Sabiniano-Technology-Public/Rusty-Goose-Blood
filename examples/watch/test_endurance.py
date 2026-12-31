import unittest
from pathlib import Path
from unittest.mock import patch

import endurance as run


class Endurance(unittest.TestCase):
    def test_requires_strict_local_workers(self):
        with patch.dict("os.environ", RGB_SANDBOX="off", RGB_PARTS="/stale"):
            env = run.environment(Path("/test/watch"), "/tmp/fresh")
        self.assertEqual(env["RGB_SANDBOX"], "required")
        self.assertEqual(env["RGB_PARTS"], "/test/parts")
        self.assertEqual(env["WATCH_ADDRESS"], "127.0.0.1:0")

    def test_reject_bad_health(self):
        good = dict(starts=1, failures=0, calls=8)
        health = dict(events=10, check="b" * 32, rules=good, crunch=good)
        run.check_health(health, 10, 8)
        for bad in [dict(starts=2), dict(failures=1), dict(calls=7)]:
            for part in ["rules", "crunch"]:
                with self.assertRaises(ValueError):
                    run.check_health(health | {part: good | bad}, 10, 8)
        for bad in [dict(events=9), dict(check="")]:
            with self.assertRaises(ValueError):
                run.check_health(health | bad, 10, 8)

    def test_checks_the_whole_incident_cycle(self):
        for i in range(1, 17):
            opened = i in (3, 4, 5, 6, 7, 11, 12, 13, 14, 15)
            state = dict(incident={"since": 1} if opened else None,
                         incidents_so_far=(i >= 3) + (i >= 11), readings=[run.reading(j) for j in range(1, i + 1)])
            run.check_reply(state, i)
            with self.assertRaises(ValueError):
                run.check_reply(state | {"incident": None if opened else {"since": 1}}, i)


if __name__ == "__main__":
    unittest.main()
