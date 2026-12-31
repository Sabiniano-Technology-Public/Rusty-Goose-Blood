"""Run after rgb build. Use --seconds 2 for a smoke test, omit it for five minutes."""
import argparse
import contextlib
import http.client
import json
import os
import re
import signal
import subprocess
import tempfile
import time
from pathlib import Path


def environment(watch, data):
    return dict(os.environ, RGB_SANDBOX="required", RGB_WORKERS="1", RGB_LIMIT_MS="5000",
                RGB_PARTS=str(watch.parent / "parts"), WATCH_DATA=data,
                WATCH_ADDRESS="127.0.0.1:0", WATCH_MANY="1000000")


def check_health(health, events, calls):
    if health["events"] != events or not re.fullmatch("[a-f0-9]{32}", health["check"]):
        raise ValueError(f"Expected {events} checked events, got {health}")
    for name in ("crunch", "rules"):
        stats = health[name]
        if (stats["starts"], stats["failures"], stats["calls"]) != (1, 0, calls):
            raise ValueError(f"Expected one {name} worker and {calls} successful calls, got {stats}")


def reading(i):
    # A distinct, exactly representable time well below the slow threshold.
    return {"ms": i / 32, "failed": (i - 1) % 8 < 3}


def check_reply(state, i):
    opened = 3 <= i % 8 <= 7
    if (state["incident"] is not None) != opened or state["incidents_so_far"] != (i + 5) // 8:
        raise ValueError(f"Incorrect incident at reading {i}")
    if state["readings"] != [reading(n) for n in range(max(1, i - 19), i + 1)]:
        raise ValueError(f"Wrong history at reading {i}")


def stalled(*_):
    raise TimeoutError("Watch stalled")


@contextlib.contextmanager
def server(watch, data):
    with subprocess.Popen([watch], env=environment(watch, data), stdout=subprocess.PIPE) as child:
        try:
            signal.alarm(15)
            line = child.stdout.readline().decode().strip()
            signal.alarm(0)
            # watch ignores broken pipes, so its incident messages cannot fill the pipe.
            child.stdout.close()
            match = re.fullmatch(r"listening on 127\.0\.0\.1:(\d+)", line)
            if not match:
                raise RuntimeError(f"Strict watch startup failed ({line!r})")
            with contextlib.closing(http.client.HTTPConnection(
                    "127.0.0.1", int(match[1]), timeout=5)) as client:
                def request(path, body=None):
                    signal.alarm(5)
                    client.request("POST" if body else "GET", path,
                                   json.dumps(body) if body else None, {"Content-Type": "application/json"})
                    response = client.getresponse()
                    raw = response.read()
                    signal.alarm(0)
                    if response.status != 200:
                        raise ValueError(f"{path} returned {response.status} {raw[:200]!r}")
                    return json.loads(raw)
                yield request
                if child.poll() is not None:
                    raise RuntimeError("Watch exited unexpectedly")
        finally:
            signal.alarm(0)
            child.kill()


def run(watch, seconds):
    with tempfile.TemporaryDirectory() as data:
        with server(watch, data) as request:
            start = last = time.monotonic()
            report = start + 30
            count = 0
            while True:
                # Complete every three-failure, five-success cycle. Aim for 50 readings/s.
                for _ in range(8):
                    tick = time.monotonic()
                    count += 1
                    state = request("/readings", {"service": "demo", **reading(count)})
                    check_reply(state, count)
                    if tick - last > 5:
                        stalled()
                    last = tick
                    time.sleep(max(0, tick + .020 - time.monotonic()))
                now = time.monotonic()
                if now >= report or now - start >= seconds:
                    health = request("/health")
                    check_health(health, count // 8 * 10, count)
                    print(f"{now-start:.3f}s  {count} readings  {health}", flush=True)
                    report = now + 30
                    if now - start >= seconds:
                        break
        # Reopening the ledger verifies its checksum chain and settles the service once.
        with server(watch, data) as request:
            recovered = request("/health")
            check_health(recovered, health["events"], 1)
            if recovered["check"] != health["check"] or request("/services") != {"demo": state}:
                raise ValueError("Restart changed the ledger checksum or service state")
    print(f"PASS | strict sandbox | {now-start:.3f}s | {count} readings | {count//8} incidents | restart verified")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--watch", type=Path, default=Path(__file__).parent / "build/watch")
    parser.add_argument("--seconds", type=int, default=300, choices=(2, 300))
    args = parser.parse_args()
    signal.signal(signal.SIGALRM, stalled)
    run(args.watch.resolve(), args.seconds)
