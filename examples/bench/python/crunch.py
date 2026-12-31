"""The same report and the same scan, inside of one Python program. Prints microseconds, best told as medians."""
import itertools
import json
import os
import pathlib
import statistics
import sys
import time

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "build"))
import native  # noqa: E402  Built from native/ by run.sh.

LIMIT = 2e8


def plain(values):
    s = sorted(values)
    n = len(s)
    return [n, sum(s) / n, s[(n - 1) * 50 // 100], s[(n - 1) * 95 // 100], s[(n - 1) * 99 // 100], s[-1]]


def numpy(values):
    s = np.sort(values)
    n = len(s)
    return [n, float(s.mean()), float(s[(n - 1) * 50 // 100]), float(s[(n - 1) * 95 // 100]), float(s[(n - 1) * 99 // 100]), float(s[-1])]


def partition(values):
    """Select exactly the same four order statistics without a full sort."""
    n = len(values)
    i, j, k = (n - 1) * 50 // 100, (n - 1) * 95 // 100, (n - 1) * 99 // 100
    s = np.partition(values, (i, j, k, n - 1))
    return [n, float(s.mean()), float(s[i]), float(s[j]), float(s[k]), float(s[-1])]


def incidents(values):
    count = row = 0
    for v in values:
        row = row + 1 if v > LIMIT else 0
        count += row == 3
    return count


def vector(values):
    """Count the start of each run containing at least three above-limit samples."""
    above = values > LIMIT
    triples = above[:-2] & above[1:-1] & above[2:]
    return int(bool(triples.size) and triples[0]) + int(np.count_nonzero(triples[1:] & ~triples[:-1]))


def scan(path):
    errors = size = 0
    times = []
    with open(path) as f:
        for line in f:
            _, _, _, status, length, ms = line.split(" ")
            errors += int(status) >= 500
            size += int(length)
            times.append(int(ms))
    times.sort()
    return [len(times), errors, size, times[-1], times[(len(times) - 1) * 95 // 100]]


def numbers(n):
    """Shuffled. The same as in src/main.rs."""
    x, out = 1, []
    for _ in range(n):
        x = (x * 1103515245 + 12345) % (1 << 31)
        out.append(x / 7)
    return out


def median(work, runs):
    took = []
    previous = None
    for _ in range(runs):
        start = time.perf_counter_ns()
        result = work()
        took.append((time.perf_counter_ns() - start) / 1000)
        if previous is not None and result != previous:
            raise ValueError("Inconsistent answers across repeated calls")
        previous = result
    return statistics.median(took), result


def check_report(actual, expected):
    # Only the mean depends on summation order.
    if actual[0] != expected[0] or list(actual[2:]) != expected[2:]:
        raise ValueError(f"Report order statistics differ: {actual} and {expected}")
    np.testing.assert_allclose(actual[1], expected[1], rtol=1e-12, atol=0, equal_nan=False)


def compare(methods, runs, offset, check):
    names = list(methods)
    start = offset % len(names)
    samples = {key: median(methods[key], runs) for key in names[start:] + names[:start]}
    expected = samples["plain"][1]
    for key, (_, result) in samples.items():
        if key != "plain":
            check(result, expected)
    return {"result": expected, **{key: t for key, (t, _) in samples.items()}}


def check_count(actual, expected):
    if actual != expected:
        raise ValueError(f"Incident counts differ: {actual} and {expected}")


# Edge cases outside the timing window, including the Python-to-Blood path.
rules = native.Rules()
if rules.judge(0.0, 80.0, 3, False) != ("open", "It failed 3 times."):
    raise ValueError("Unexpected Blood decision")
del rules
for length in range(10):
    for sequence in itertools.product([LIMIT, LIMIT + 1], repeat=length):
        array = np.array(sequence, dtype=np.float64)
        expected = incidents(sequence)
        check_count(vector(array), expected)
        check_count(native.incidents(array, LIMIT), expected)
# Test runs ending, starting and spanning the boundaries of the packed scan.
for n in [31, 32, 33, 34, 63, 64, 65, 66, 97, 129]:
    for cut in range(n + 1):
        values = [LIMIT + 1] * n
        if cut < n:
            values[cut] = LIMIT
        array = np.array(values)
        expected = incidents(values)
        check_count(vector(array), expected)
        check_count(native.incidents(array, LIMIT), expected)
    for sequence in [range(n), reversed(range(n)), (i % 7 for i in range(n))]:
        array = np.array(list(sequence), dtype=np.float64)
        expected = plain(array.tolist())
        check_report(native.report(array), expected)
        check_report(partition(array), expected)
for fixture in [[], [LIMIT], [LIMIT+1] * 4, [LIMIT+1] * 3 + [LIMIT] + [LIMIT+1] * 3, [3, -1, 0, 3, 1]]:
    array = np.array(fixture, dtype=np.float64)
    array.flags.writeable = False
    if native.incidents(array, LIMIT) != incidents(fixture):
        raise ValueError("Incident boundary mismatch")
    expected = plain(fixture) if fixture else [0] * 6
    check_report(native.report(array), expected)
    if fixture:
        check_report(numpy(array), expected)
        check_report(partition(array), expected)
for bad in [np.ones(4, dtype=np.float32), np.ones(4)[::2], np.ones((1, 4))]:
    try:
        native.report(bad)
    except (TypeError, ValueError):
        continue
    raise ValueError("Expected a contiguous one-dimensional float64 input")

log, *sizes = sys.argv[1:]
out = {"python": sys.version.split()[0], "numpy": np.__version__, "report": {}, "incidents": {}}
round_index = int(os.environ.get("RGB_ROUND", "1")) - 1
for index, n in enumerate(map(int, sizes)):
    values = numbers(n)
    array = np.array(values)
    runs = max(5, min(200, 2_000_000 // n))
    # Change which method runs first both between sizes and between rounds.
    offset = round_index + index
    out["report"][str(n)] = compare({
        "plain": lambda: plain(values),
        "numpy": lambda: numpy(array),
        "partition": lambda: partition(array),
        "rust": lambda: native.report(array),
    }, runs, offset, check_report)
    out["incidents"][str(n)] = compare({
        "plain": lambda: incidents(values),
        "vector": lambda: vector(array),
        "rust": lambda: native.incidents(array, LIMIT),
    }, runs, offset, check_count)
out["scan"], out["scan_result"] = median(lambda: scan(log), 5)
print(json.dumps(out))
