"""Print local medians, verify archived figures with --verify, or refresh local docs with --publish."""
import json
import math
import pathlib
import statistics
import sys

here = pathlib.Path(__file__).resolve().parent.parent
docs = here.parent.parent / "docs"
verify = "--verify" in sys.argv
if verify and "--publish" in sys.argv:
    raise SystemExit("Choose either verification or a local refresh")
data = docs / "performance/results.json" if verify else here / "results/latest.json"
rounds = json.loads(data.read_text())


def positive(row, *keys):
    for key in keys:
        x = row[key]
        if type(x) not in (float, int) or not math.isfinite(x) or x <= 0:
            raise ValueError(f"Expected positive finite {key}")


def validate():
    if not rounds or (("--publish" in sys.argv or verify) and len(rounds) != 5):
        raise ValueError("Use at least one local round and exactly five to refresh docs")
    sizes = [100, 1_000, 10_000, 100_000, 1_000_000]
    percentiles = ("p50", "p95", "p99")
    for index, row in enumerate(rounds, 1):
        if type(row["round"]) is not int or row["round"] != index or row["python_first"] is not (index % 2 == 0):
            raise ValueError(f"Invalid ID or run order for round {index}")
        if any(row[key] != rounds[0][key] for key in ("computer", "python", "numpy")):
            raise ValueError(f"Round {index} has different environment metadata")
        positive(row["computer"], "processors")
        for task, extra in [("report", ["numpy_us", "numpy_partition_us"]), ("incidents", ["numpy_vector_us"])]:
            if [sample["numbers"] for sample in row[task]] != sizes:
                raise ValueError(f"Unexpected {task} sizes in round {index}")
            for sample in row[task]:
                positive(sample, "goose_us", "python_us", "rust_us", *extra)
        if row["scan"]["lines"] != 1_000_000:
            raise ValueError("Unexpected log size")
        positive(row["scan"], "goose_ms", "python_ms")
        positive(row["ledger"], "open_5000_ms")
        positive(row["ledger"]["record_us"], *percentiles)
        row["one_processor"] = row.get("one_processor") or {}
        for language in ("blood", "python"):
            rule = row["rule"][language]
            positive(rule, "calls_per_second")
            positive(rule["call_us"], *percentiles)
            positive(rule["first_answer_ms"], *percentiles)
            if rule.setdefault("memory_kib", None) is not None:
                positive(rule, "memory_kib")
            pinned = row["one_processor"].setdefault(language, None)
            if pinned is not None:
                positive(pinned, *percentiles)


try:
    validate()
except (KeyError, TypeError, ValueError, OverflowError, AttributeError) as error:
    raise SystemExit(f"Invalid benchmark data: {error}") from error


def middle(items):
    """The median of numbers at the same place in every round. Everything else must not change, so the first is taken."""
    if any(i is None for i in items):
        return None
    first = items[0]
    if isinstance(first, bool):
        return first if all(i == first for i in items) else None
    if isinstance(first, str):
        if any(i != first for i in items):
            raise ValueError("Round metadata differs")
        return first
    if isinstance(first, dict):
        return {k: middle([i[k] for i in items]) for k in first}
    if isinstance(first, list):
        return [middle(list(i)) for i in zip(*items)]
    return statistics.median(items) if isinstance(first, (int, float)) else first


r = middle(rounds)
blood, python = r["rule"]["blood"], r["rule"]["python"]


def short(x):
    """Two digits that count: more would only be noise."""
    if x >= 1000:
        digits = len(str(int(x))) - 2
        return f"{int(round(x, -digits)):,}"
    return f"{x:.0f}" if x >= 10 else f"{x:.1f}"


def time(us):
    return f"{short(us)} µs" if us < 1000 else f"{short(us / 1000)} ms"


def times(ours, theirs):
    x = theirs / ours
    return f"{short(x)}×"


def span(get):
    all_ = [get(i) for i in rounds]
    return f"{short(min(all_))} to {short(max(all_))}"


by_size = {x["numbers"]: x for x in r["report"]}
one = r["one_processor"]
rss = blood["memory_kib"] and python["memory_kib"]
pinned = one["blood"] and one["python"] and [
    ("Rule latency, median on one CPU", time(one["blood"]["p50"]), time(one["python"]["p50"]), times(one["blood"]["p50"], one["python"]["p50"]))
]
rows = [
    *(pinned or []),
    ("Rule latency, unpinned median", time(blood["call_us"]["p50"]), time(python["call_us"]["p50"]), times(blood["call_us"]["p50"], python["call_us"]["p50"])),
    ("Rule latency, p99", time(blood["call_us"]["p99"]), time(python["call_us"]["p99"]), times(blood["call_us"]["p99"], python["call_us"]["p99"])),
    ("Rules per second, 2 workers and 8 clients", short(blood["calls_per_second"]), short(python["calls_per_second"]), f"{short(blood['calls_per_second'] / python['calls_per_second'])}×"),
    ("Start worker and receive first answer", f"{short(blood['first_answer_ms']['p50'])} ms", f"{short(python['first_answer_ms']['p50'])} ms", times(blood["first_answer_ms"]["p50"], python["first_answer_ms"]["p50"])),
    *([("Peak RSS of one worker", f"{short(blood['memory_kib'] / 1024)} MiB", f"{short(python['memory_kib'] / 1024)} MiB", times(blood["memory_kib"], python["memory_kib"]))] if rss else []),
    (f"Summary of a log with {r['scan']['lines']:,} lines", time(r["scan"]["goose_ms"] * 1000), time(r["scan"]["python_ms"] * 1000), times(r["scan"]["goose_ms"], r["scan"]["python_ms"])),
]
computer = r["computer"]
ledger = r["ledger"]
sandbox = {True: 'available', False: 'unavailable'}.get(computer.get('sandbox'), 'unknown')
if computer.get("commit"):
    source = f"Commit {computer['commit'][:12]}"
elif computer.get("source_label"):
    source = f"Archive label {computer['source_label']} (Git IDs redacted)"
else:
    source = "Local build without Git metadata"
table = "\n".join([
    f"{computer['processor']}, {computer['processors']} available CPUs, {computer['system']}. {computer['rust'].split(' (')[0]}, Python {r['python']}, "
    f"NumPy {r['numpy']}. {source}{' (dirty)' if computer.get('dirty') else ''}, {computer['date']}. Median of {len(rounds)} rounds.",
    "",
    f"The rule worker used {computer.get('rule_python', 'an unknown interpreter')}. "
    f"Full worker sandbox support was {sandbox}.",
    "",
    "| Metric | Blood or Goose | Python | Speedup or RSS ratio |",
    "|---|---|---|---|",
    *(f"| {' | '.join(row)} |" for row in rows),
    "",
    "| Report size | Goose worker | Rust in Python | Plain Python | NumPy sort | NumPy partition |",
    "|---|---|---|---|---|---|",
    *(f"| {n:,} | {time(x['goose_us'])} | {time(x['rust_us'])} | {time(x['python_us'])} | "
      f"{time(x['numpy_us'])} | {time(x['numpy_partition_us'])} |" for n, x in by_size.items()),
    "",
    "| Incident scan size | Goose worker | Rust in Python | Plain Python | Vectorized NumPy |",
    "|---|---|---|---|---|",
    *(f"| {x['numbers']:,} | {time(x['goose_us'])} | {time(x['rust_us'])} | {time(x['python_us'])} | "
      f"{time(x['numpy_vector_us'])} |" for x in r["incidents"]),
    "",
    f"Recording a ledger event took {time(ledger['record_us']['p50'])} at p50 and {time(ledger['record_us']['p99'])} at p99. "
    f"Opening a ledger with 5,000 events took {short(ledger['open_5000_ms'])} ms.",
    "",
    f"Across rounds, median Blood latency ranged from {span(lambda i: i['rule']['blood']['call_us']['p50'])} µs. "
    f"Throughput ranged from {span(lambda i: i['rule']['blood']['calls_per_second'])} rules per second in Blood "
    f"and from {span(lambda i: i['rule']['python']['calls_per_second'])} in Python.",
])
if not verify:
    print(table)

INK, QUIET, GRID, OURS, THEIRS, NUMPY = "#191919", "#666666", "#e4e4e4", "#257de0", "#f47230", "#00b894"


def svg(width, height, title, parts):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" role="img" aria-label="{title}" '
        f'font-family="system-ui, -apple-system, Segoe UI, Helvetica, Arial, sans-serif"><rect width="{width}" height="{height}" rx="8" fill="#ffffff"/>'
        + "".join(parts) + "</svg>\n"
    )


def text(x, y, words, size=13, fill=INK, weight=400, anchor="start"):
    return f'<text x="{x:.0f}" y="{y:.0f}" font-size="{size}" fill="{fill}" font-weight="{weight}" text-anchor="{anchor}">{words}</text>'


def bar(x, y, width, fill):
    width = max(width, 5)
    return f'<path d="M{x},{y}h{width - 4:.1f}q4,0 4,4v8q0,4 -4,4h{4 - width:.1f}z" fill="{fill}"/>'


def panels():
    numbers = by_size[10_000]
    call = [(one[k] if pinned else r["rule"][k]["call_us"])["p50"] for k in ("blood", "python")]
    unit = "µs on one processor" if pinned else "µs unpinned"
    items = [
        ("Answer of a rule", unit + ", less is better", "Blood", call[0], "Python", call[1]),
        ("Rules per second", "more is better", "Blood", blood["calls_per_second"], "Python", python["calls_per_second"]),
        ("To the first answer", "ms, less is better", "Blood", blood["first_answer_ms"]["p50"], "Python", python["first_answer_ms"]["p50"]),
        ("Peak RSS", "MiB, less is better", "Blood", blood["memory_kib"] / 1024, "Python", python["memory_kib"] / 1024) if rss else
        ("Rule latency p99", "µs, less is better", "Blood", blood["call_us"]["p99"], "Python", python["call_us"]["p99"]),
        ("Log with a million lines", "ms, less is better", "Goose", r["scan"]["goose_ms"], "Python", r["scan"]["python_ms"]),
        ("Report on 10,000 numbers", "µs vs NumPy sort, less is better", "Goose", numbers["goose_us"], "NumPy", numbers["numpy_us"]),
    ]
    out = [text(24, 36, "Six measurements for rules, logs and numeric reports", 18, weight=600)]
    for i, (name, unit, a, x, b, y) in enumerate(items):
        left, top = 24 + i % 3 * 280, 76 + i // 3 * 124
        out += [text(left, top, name, 14, weight=600), text(left, top + 17, unit, 12, QUIET)]
        for row, (who, value) in enumerate([(a, x), (b, y)]):
            line = top + 30 + row * 26
            width = 130 * value / max(x, y)
            colour = [OURS, NUMPY if who == "NumPy" else THEIRS][row]
            out += [text(left, line + 13, who, 12, QUIET), bar(left + 50, line, width, colour), text(left + 58 + max(width, 5), line + 13, short(value), 13)]
    return svg(860, 312, "Six metrics comparing Blood and Goose with Python and NumPy", out)


def lines():
    """Both axes grow by ten, so that a hundred and a million numbers fit into one picture."""
    from math import log10

    left, right, top, bottom = 72, 684, 84, 330
    x = lambda n: left + (log10(n) - 2) / 4 * (right - left)
    y = lambda us: bottom - (log10(us) + 1) / 7 * (bottom - top)
    out = [text(24, 36, "Mean and percentiles by input size", 18, weight=600),
           text(24, 58, "Lower is faster. Goose includes worker transport. Native Rust and both NumPy methods start with float64 arrays.", 12, QUIET)]
    for power, label in [(-1, "0.1 µs"), (0, "1 µs"), (1, "10 µs"), (2, "100 µs"), (3, "1 ms"), (4, "10 ms"), (5, "100 ms"), (6, "1 s")]:
        at = y(10**power)
        out += [f'<path d="M{left},{at:.1f}H{right}" stroke="{GRID}"/>', text(left - 8, at + 4, label, 12, QUIET, anchor="end")]
    for n in by_size:
        out.append(text(x(n), bottom + 20, f"{n:,}", 12, QUIET, anchor="middle"))
    out.append(text((left + right) / 2, bottom + 42, "Numbers in the report", 12, QUIET, anchor="middle"))
    series = [
        ("Plain Python", "python_us", "#a44315"),
        ("Goose", "goose_us", "#1e5798"),
        ("NumPy sort", "numpy_us", "#007c67"),
        ("NumPy partition", "numpy_partition_us", "#7740a1"),
        ("Rust in Python", "rust_us", "#ba1641"),
    ]
    for i, (name, key, colour) in enumerate(series):
        points = [(x(n), y(v[key])) for n, v in by_size.items()]
        out.append(f'<polyline points="{" ".join(f"{a:.1f},{b:.1f}" for a, b in points)}" fill="none" stroke="{colour}" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"/>')
        out += [f'<circle cx="{a:.1f}" cy="{b:.1f}" r="4" fill="{colour}" stroke="#ffffff" stroke-width="2" paint-order="stroke"/>' for a, b in points]
        out.append(text(right + 16, top + 24 * (i + 1), name, 13, colour, weight=600))
    return svg(860, 392, "Report times by size for Goose, plain Python, Rust, NumPy sort and partition", out)


if verify:
    markdown = (docs / "PERFORMANCE.md").read_text()
    if f"<!-- numbers -->\n{table}\n<!-- /numbers -->" not in markdown:
        raise SystemExit("The performance table does not match the archived rounds")
    for name, rendered in [("against-python.svg", panels()), ("report.svg", lines())]:
        if (docs / "performance" / name).read_text() != rendered:
            raise SystemExit(f"{name} does not match the archived rounds")
    print("Verified the performance table and both charts against five archived rounds.")

if "--publish" in sys.argv:
    identity = ("tree", "commit", "rust", "blood", "goose", "rule_python", "system", "date")
    if computer.get("dirty") is not False or not all(computer.get(key) for key in identity):
        raise SystemExit("Refresh tracked results only from a clean, identified build")
    (docs / "performance").mkdir(exist_ok=True)
    (docs / "performance/against-python.svg").write_text(panels())
    (docs / "performance/report.svg").write_text(lines())
    (docs / "performance/results.json").write_text("[\n" + ",\n".join(map(json.dumps, rounds)) + "\n]\n")
    page = docs / "PERFORMANCE.md"
    before, rest = page.read_text().split("<!-- numbers -->\n", 1)
    after = rest.split("<!-- /numbers -->", 1)[1]
    page.write_text(f"{before}<!-- numbers -->\n{table}\n<!-- /numbers -->{after}")
