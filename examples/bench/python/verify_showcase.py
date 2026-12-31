"""Reproduce the two showcase rows from the clean 0.5.1 source measurement."""
import json
import math
from pathlib import Path
from statistics import median


DOCS = Path(__file__).resolve().parents[3] / "docs"
TREE = "30abf2382c74877d0047fffac91866c4beac6bda"


def table_row(rounds, label, workload, comparator, scale, precision, unit):
    times = []
    for trial in rounds:
        values, = [v for v in trial[workload] if v["numbers"] == 1_000_000]
        pair = values["rust_us"], values[comparator]
        if any(type(t) not in (int, float) or not math.isfinite(t) or t <= 0 for t in pair):
            raise ValueError(f"Invalid {workload} timing")
        times.append(pair)
    rust, numpy = map(median, zip(*times))
    wins = sum(r < n for r, n in times)
    return (f"| {label} | {rust / scale:.{precision}f} {unit} | "
            f"{numpy / scale:.{precision}f} {unit} | {numpy / rust:.2f}× | {wins}/5 |")


def verify():
    rounds = json.loads((DOCS / "performance/showcase.json").read_text())
    if [r["round"] for r in rounds] != [1, 2, 3, 4, 5]:
        raise ValueError("Expected five ordered rounds")
    for index, trial in enumerate(rounds, 1):
        computer = trial["computer"]
        if computer["tree"] != TREE or computer["dirty"] is not False:
            raise ValueError("Expected the clean 0.5.1 showcase tree")
        if trial["python_first"] is not (index % 2 == 0):
            raise ValueError("Unexpected comparison order")
        if any(trial[key] != rounds[0][key] for key in ("computer", "numpy", "python")):
            raise ValueError("Inconsistent benchmark environment")
    rows = [
        table_row(rounds, "Report vs partition", "report", "numpy_partition_us", 1000, 3, "ms"),
        table_row(rounds, "Incident scan vs vectorized NumPy", "incidents", "numpy_vector_us", 1, 1, "µs"),
    ]
    section = (DOCS / "PERFORMANCE.md").read_text().split("## Showcase check\n", 1)[1].split("\n## ", 1)[0]
    if "\n".join(rows) not in section:
        raise ValueError("Showcase table differs from the measured results")
    print("Verified showcase medians, speedups and wins over five rounds.")


if __name__ == "__main__":
    verify()
