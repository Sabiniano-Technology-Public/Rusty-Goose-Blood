# Which Python step is worth moving?

At one million values, a Rust extension called from Python produced a report
in **3.20 ms** on one Linux x86-64 host. NumPy partition took **15.78 ms**.
The benefit was smaller for incident detection, at **193 µs** for Rust and
**331 µs** for vectorized NumPy. Both comparisons start with arrays in memory.

Goose processed a million log lines faster than the Python loop, but its worker
took **27 µs** to summarize 100 numbers, versus **3.2 µs** for plain Python.
For small jobs, measure the cost of crossing the process boundary.

The inputs are deterministic and synthetic. Measure the part that limits your own
application before changing it. The extension is an example built locally with
PyO3 and rust-numpy. It has no wheel or in-process sandbox.

## Check the results

Verify the first run's tables and both charts from the repository root with
standard Python. This reads the archived data without building or timing anything.

```sh
python3 examples/bench/python/page.py --verify
```

To measure your own machine, complete [setup](../README.md#start), activate
a Python 3.12 virtual environment and run the [benchmark](../examples/bench).
It defaults to five rounds.

```sh
python -m pip install numpy==2.3.5
rgb bench
```

![Six metrics comparing Blood and Goose with Python and NumPy](performance/against-python.svg)

![Report times for Rust, Goose, plain Python and two NumPy implementations](performance/report.svg)

<!-- numbers -->
AMD EPYC 9V74 80-Core Processor, 9 available CPUs, Linux 6.18.64 x86_64. rustc 1.101.0, Python 3.12.16, NumPy 2.3.5. Archive label RGB 0.5.1 benchmark (Git IDs redacted), 2026-12-31. Median of 5 rounds.

The rule worker used Python 3.13.5. Full worker sandbox support was unavailable.

| Metric | Blood or Goose | Python | Speedup or RSS ratio |
|---|---|---|---|
| Rule latency, median on one CPU | 6.5 µs | 11 µs | 1.7× |
| Rule latency, unpinned median | 23 µs | 30 µs | 1.3× |
| Rule latency, p99 | 65 µs | 96 µs | 1.5× |
| Rules per second, 2 workers and 8 clients | 110,000 | 68,000 | 1.6× |
| Start worker and receive first answer | 0.9 ms | 17 ms | 18× |
| Peak RSS of one worker | 0.9 MiB | 7.5 MiB | 8.0× |
| Summary of a log with 1,000,000 lines | 82 ms | 593 ms | 7.3× |

| Report size | Goose worker | Rust in Python | Plain Python | NumPy sort | NumPy partition |
|---|---|---|---|---|---|
| 100 | 27 µs | 0.7 µs | 3.2 µs | 3.7 µs | 4.6 µs |
| 1,000 | 61 µs | 3.6 µs | 40 µs | 16 µs | 7.9 µs |
| 10,000 | 497 µs | 31 µs | 983 µs | 259 µs | 38 µs |
| 100,000 | 5.3 ms | 292 µs | 14 ms | 4.2 ms | 1.4 ms |
| 1,000,000 | 60 ms | 3.2 ms | 279 ms | 57 ms | 16 ms |

| Incident scan size | Goose worker | Rust in Python | Plain Python | Vectorized NumPy |
|---|---|---|---|---|
| 100 | 26 µs | 0.2 µs | 3.2 µs | 3.1 µs |
| 1,000 | 48 µs | 0.4 µs | 33 µs | 3.7 µs |
| 10,000 | 293 µs | 2.2 µs | 383 µs | 5.9 µs |
| 100,000 | 3.3 ms | 19 µs | 4.6 ms | 30 µs |
| 1,000,000 | 26 ms | 193 µs | 46 ms | 331 µs |

Recording a ledger event took 451 µs at p50 and 1.9 ms at p99. Opening a ledger with 5,000 events took 6.8 ms.

Across rounds, median Blood latency ranged from 17 to 26 µs. Throughput ranged from 79,000 to 130,000 rules per second in Blood and from 62,000 to 75,000 in Python.
<!-- /numbers -->

The [five raw rounds](performance/results.json) retain the measurements,
hardware description, tool versions, interpreters and run order. The four original archives
replace the original Git commit and tree IDs with descriptive
`source_label` values. These labels identify the benchmark versions. They
cannot establish an exact source revision. Fresh runs retain local Git IDs
when available.

Each row uses the median of round summaries. Ratios use unrounded medians
and compare Python time or worker RSS to RGB, or RGB throughput to Python.
The CPU count represents available parallelism. Full worker isolation was
unavailable on this host.

## Repeatability

We ran `rgb bench` twice on the same clean RGB 0.5.1 build with the same
toolchain, machine and workload. The tables and charts above use the
[first run](performance/results.json). The [repeat](performance/repeat.json)
is a second invocation with five more rounds. Each cell below shows the
median for that invocation, using the same units across each row.

| Workload | RGB first | Baseline first | RGB repeat | Baseline repeat |
|---|---:|---:|---:|---:|
| Report, 1M values, Rust vs NumPy partition (ms) | 3.197 | 15.779 | 3.243 | 15.996 |
| Incidents, 1M values, Rust vs vectorized NumPy (µs) | 192.8 | 331.4 | 197.4 | 310.7 |
| Log, 1M lines, Goose vs Python (ms) | 81.8 | 593.4 | 77.2 | 630.7 |
| Rules, Blood vs Python (calls/s) | 112,104 | 68,347 | 104,129 | 61,928 |
| Rule p99, Blood vs Python (µs) | 64.6 | 96.3 | 84.4 | 95.5 |

At one million values, Rust was faster in 5/5 reports and 5/5 scans in the first
run, then 5/5 reports and 5/5 scans in the repeat. All ten rounds passed parity.
Treat speed as a measurement on this host. CPU scheduling, caching, disk
latency and other load can change the ranking. The [live demo](SHOWCASE.md)
uses six warm rounds on different synthetic arrays.

## Showcase check

On 31 December 2026 a third five-round run used the same host and a clean
checkout with the exact file tree of [the 0.5.1 showcase](https://github.com/Sabiniano-Technology-Public/Rusty-Goose-Blood/tree/5270010ce80850bcc07c08a98025634916be5ac8).
The [five measurements](performance/showcase.json) keep the Git tree ID
and omit the local commit ID. To compare source contents, run
`git rev-parse 5270010^{tree}` in a clone with that history. The identifier
matches the recorded tree. This evidence page was added afterwards.

| One million prebuilt values | Rust median | NumPy median | Speedup | Rust wins |
|---|---:|---:|---:|---:|
| Report vs partition | 3.010 ms | 15.657 ms | 5.20× | 5/5 |
| Incident scan vs vectorized NumPy | 205.9 µs | 311.8 µs | 1.51× | 5/5 |

The speedup for the incident
scan ranged from 1.51× to 1.72× across these three runs. The extension shares
Python's permissions. These figures exclude creating the arrays.

Verify the table with standard Python from the checkout root.

```sh
python3 -B examples/bench/python/verify_showcase.py
```

## How to read the comparison

- **Rules.** Both children use the same Rust client, launch policy, JSON lines
  and request pattern. The runner alternates which child starts first. It
  compares decisions across the full 700-input cycle. Each round measures
  30 starts, 20,000 calls after 2,000 warmups and 40,000 calls across eight
  clients. Unpinned placement is up to the scheduler. The pinned result uses
  one allowed CPU. RSS is one child's Linux high-water mark after serial calls.
- **Large files.** Goose took 81.8 ms versus 593 ms for the Python loop on the
  same synthetic file. Both scan it five times. Goose reads the file into
  memory and Python splits lines as it reads. Python runs first, so file
  caching and memory use may affect the choice. Compare peak memory as well
  as time before adopting this on larger files.
- **Numeric reports.** At one million numbers the Rust extension took
  3.20 ms, versus 15.78 ms for NumPy partition (4.94×) and 57.27 ms for
  NumPy sort. All return count, mean, p50, p95, p99 and maximum. Both selection
  implementations use the same lower rank for each percentile. Rust makes a
  working copy before releasing the interpreter lock and sums in blocks.
- **Incidents.** One run of at least three consecutive above-limit readings
  counts once. Rust packs comparisons in groups of 32 and carries the last
  three bits across groups. NumPy combines shifted boolean arrays. At one
  million numbers the medians were 193 µs and 331 µs respectively (1.72×).
  Rust borrows the array while attached to Python. Avoid concurrent writers.
- **Timing order.** The harness rotates the in-process implementations by
  round and input size. Compare implementations within the same run first.
- **Data movement.** Goose includes worker transport. In-process methods start
  with lists or contiguous one-dimensional float64 arrays. The initial list
  or array creation is excluded. Timings include temporary arrays. Each size
  has 5 to 200 repetitions. The checks require equal counts, ranks, maxima
  and log summaries, allowing 1e-12 relative error for the mean. The incident
  checks include all 1,023 binary patterns through length nine and boundaries
  around 32-value blocks. Test cancellation and non-finite values separately.
- **How to decide.** Keep the existing implementation as the reference. Replay
  representative inputs and edge cases, make a wrong decision fail the check,
  and compare throughput, tail latency and total memory including conversion.
  Keep rollback available and change one step at a time.

## A separate recovery test

On the same host, the [watch load test](../examples/watch/tests/load.rs)
found **699,069 of 699,069 confirmed reading IDs** in the active and retained
ledgers after 1,000 forced process exits. This count comes from a separate
test run and is outside the benchmark JSON. Run it with the commands below.
The test checks acknowledged writes after restart. It does not simulate a
power cut, a failing disk or duplicate external actions.

```sh
cd examples/watch
rgb build
export RGB_PARTS="$PWD/build/parts"
LOAD_ROUNDS=1000 cargo test --release --test load -- --nocapture
```

The [Dora replay](../examples/dataflow/check.sh) is also a separate correctness
test. These results cover one machine and workload. They do not establish
macOS or arm64 behavior, sustained performance over days or production readiness.
