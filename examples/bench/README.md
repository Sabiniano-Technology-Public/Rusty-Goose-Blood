# Benchmark and live demos

From the repository root, choose a [demo](../../docs/SHOWCASE.md) or check
the [measurements](../../docs/PERFORMANCE.md).

| Command | What it checks |
|---|---|
| `python3 examples/bench/python/page.py --verify` | Recomputes the first run's tables and both charts using standard Python. |
| `python3 examples/bench/python/verify_showcase.py` | Recomputes the showcase medians, speedups and win counts from five rounds. |
| `rgb demo accelerate` | Times Rust functions against NumPy sort, partition and vectorized incident detection. Uses six warm rounds per size and its own seed. |
| `rgb demo migrate` | Compares seven batches with [Python](python/reference.py) and switches back after a deliberate threshold mismatch. |
| `rgb bench` | Builds the example and measures five rounds on your machine. |

The full comparison needs the matching local CLI, Blood and Goose compilers,
and Python with NumPy. Use the [setup instructions](../../README.md#start)
and an active Python 3.12 environment with `numpy==2.3.5`.

| Task | Here | In Python |
|---|---|---|
| Decide whether to open an incident | `rules/rules.blood` | `python/judge.py` |
| Mean and percentiles | `crunch/crunch.goose`, `native/src/lib.rs` | `python/crunch.py`, plain and with numpy |
| Incidents, a loop that remembers | `crunch/crunch.goose`, `native/src/lib.rs` | `python/crunch.py` |
| Summary of a log with a million lines | `logs/logs.goose` | `python/crunch.py` |
| Events on disk | `src/main.rs` | |

`native/` is the Python extension written in Rust with [rust-numpy](https://github.com/PyO3/rust-numpy).
It accepts contiguous one-dimensional float64 arrays. The report makes one working copy and selects
the requested ranks. The incident scan borrows the input. Do not mutate it concurrently. Both run
inside the Python process and share its privileges. `native.Rules` calls the separate Blood worker.
The build produces a local extension. This example does not distribute a wheel.

## Read the results

Running `./run.sh` from this directory also starts the full comparison.
Use `ROUNDS=1 ./run.sh` for a quick correctness check. The file
`results/latest.json` holds local measurements with Git identifiers when
available. The original archives use descriptive source labels. The
showcase check retains the matching Git tree ID. Run `python3 python/page.py` to print your own tables.

Compare Rust to both `numpy_us` (sort) and
`numpy_partition_us` (same percentile indices without a full sort), and to
`numpy_vector_us` for incidents. Time includes temporary arrays and the Rust copy.
The initial list and array conversion are excluded. Input generation, order and correctness
checks are in [crunch.py](python/crunch.py) and [main.rs](src/main.rs).

The example uses finite synthetic values. Evaluate your own numerical range, cancellation,
conversion costs and non-finite input policy before adopting it. An incident starts once on
the third consecutive value strictly above the threshold. Values at the limit reset the run.
