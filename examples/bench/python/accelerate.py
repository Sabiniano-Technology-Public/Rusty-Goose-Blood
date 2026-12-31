"""Time in-process Rust and NumPy on the same synthetic samples."""
import math
import statistics
import sys
from pathlib import Path
from time import perf_counter_ns

import numpy as np

build = Path(__file__).resolve().parents[1] / "build"
if not (build / "native.so").is_file():
    raise SystemExit("Build the local Rust extension in examples/bench/build/native.so first.")
sys.path.insert(0, str(build))
import native  # noqa: E402

LIMIT = 0.7
ROUNDS = 6


def ranks(n):
    return ((n - 1) * 50 // 100, (n - 1) * 95 // 100, (n - 1) * 99 // 100, n - 1)


def sort(values):
    n = len(values)
    s = np.sort(values)
    i, j, k, last = ranks(n)
    return n, float(s.mean()), float(s[i]), float(s[j]), float(s[k]), float(s[last])


def partition(values):
    n = len(values)
    i, j, k, last = ranks(n)
    s = np.partition(values, (i, j, k, last))
    return n, float(s.mean()), float(s[i]), float(s[j]), float(s[k]), float(s[last])


def vector(values):
    high = values > LIMIT
    triples = high[:-2] & high[1:-1] & high[2:]
    return int(bool(triples.size) and triples[0]) + int(np.count_nonzero(triples[1:] & ~triples[:-1]))


def check(actual, expected):
    if isinstance(expected, int):
        if actual != expected:
            raise ValueError(f"Incident mismatch {actual} vs {expected}")
    elif (actual[0] != expected[0] or tuple(actual[2:]) != tuple(expected[2:])
          or not math.isfinite(actual[1]) or not math.isclose(actual[1], expected[1], rel_tol=1e-12)):
        raise ValueError(f"Report mismatch {actual} vs {expected}")


def measure(methods, expected, repeats):
    names = list(methods)
    samples = {name: [] for name in names}
    for fn in methods.values():
        check(fn(), expected)  # warm each before timing any
    for r in range(ROUNDS):
        offset = r % len(names)
        for name in names[offset:] + names[:offset]:
            fn = methods[name]
            times = []
            for _ in range(repeats):
                start = perf_counter_ns()
                answer = fn()
                times.append((perf_counter_ns() - start) / 1000)
                check(answer, expected)
            samples[name].append(statistics.median(times))
    return samples


def display(task, samples):
    rust = samples["Rust"]
    baseline = statistics.median(rust)
    for name, times in samples.items():
        if name == "Rust":
            continue
        wins = sum(x < y for x, y in zip(rust, times))
        comparison = statistics.median(times)
        print(f"{task:<10} {name:<16} {baseline:10.3f} {comparison:12.3f} "
              f"{comparison / baseline:8.2f}x {wins:4}/{ROUNDS}")


def main():
    print(f"Python {sys.version.split()[0]}   NumPy {np.__version__}   Rust in Python, no sandbox")
    print("Synthetic float64 arrays already built. Median microseconds after warmup.")
    print("Ratio = NumPy / Rust. Below 1 favors NumPy. Wins count faster Rust rounds.")
    rng = np.random.default_rng(365)
    for n, repeats in [(100, 101), (10_000, 11), (1_000_000, 1)]:
        a = rng.random(n)
        a.flags.writeable = False
        # Reference answers outside the timed region.
        values = a.tolist()
        ordered = sorted(values)
        expected = (n, math.fsum(values) / n, *(ordered[i] for i in ranks(n)))
        row = count = 0
        for value in values:
            row = row + 1 if value > LIMIT else 0
            count += row == 3
        del ordered, values
        report = measure({"Rust": lambda: native.report(a), "NumPy sort": lambda: sort(a),
                          "NumPy partition": lambda: partition(a)}, expected, repeats)
        scan = measure({"Rust": lambda: native.incidents(a, LIMIT), "NumPy vector": lambda: vector(a)},
                       count, repeats)
        print(f"\n{n:,} values    parity passed    {repeats} call{'s' if repeats > 1 else ''} per round")
        print("Task       Comparator             Rust        NumPy     Ratio   Wins")
        display("Report", report)
        display("Incidents", scan)


if __name__ == "__main__":
    main()
