<div align="center">
  <img src="assets/logo.png" width="180" alt="Rusty Goose Blood: a black goose in a rusty gear, dripping with blood" />
  <h1>Rusty Goose Blood</h1>
  <p><em>Replace one Python step. Replay the same inputs. Check every output.</em></p>

  [![Rusty Goose Blood](assets/badge.svg)](#start)
  [![Built with FOX Framework](https://img.shields.io/badge/Built_with-FOX_Framework-f97316?style=for-the-badge)](https://github.com/Sabiniano-Technology-Public/FOX-Framework-Public)
  [![Sabiniano Technology](https://img.shields.io/badge/Sabiniano-Technology-172033?style=for-the-badge)](https://sabiniano.tech/)

  [![License Apache 2.0](https://img.shields.io/badge/license-Apache_2.0-276b61)](LICENSE)
  [![Experimental](https://img.shields.io/badge/status-experimental-a30d12)](docs/PRODUCTION.md)
  [![Replay an agent job](https://img.shields.io/badge/agent_demo-replay-215446)](examples/agent)
  [![Benchmark results](https://img.shields.io/badge/benchmarks-3_runs_of_5-175e88)](docs/PERFORMANCE.md)
  [![Linux x86-64](https://img.shields.io/badge/tested-Linux_x86--64-46505e)](docs/TRY-IT.md)

</div>

Created and maintained by **[Shiy Sabiniano](https://github.com/xgrayfoxss21)**, founder of
[Sabiniano Technology](https://sabiniano.tech/) · [Connect](https://links.sabiniano.tech/)

**Blood decides. Goose computes. Rust handles I/O and recovery.** I built RGB
to answer a practical question. Can an agent retry a job after losing the
reply, and can I replace a slow Python step without changing its answers?

One `app.rgb` file describes the messages. `rgb gen` writes typed code for
all three languages. Rust talks to separate [Goose](https://github.com/aardappel/goose)
and [Blood](https://blood-lang.org/) programs over JSON lines. The optional
[Dora adapter](docs/DATAFLOW.md) lets you compare recorded dataflows.

> [!WARNING]
> **Experimental 0.5.1 source snapshot.** Blood is pre-alpha. Use trusted code and disposable
> data under human supervision. Keep production workflows, credentials and
> irreplaceable records out of these demos. The five-minute test passed in an
> isolated Linux guest with a memory-backed ledger. Native Landlock enforcement
> and sustained operation on persistent storage are still pending.
>
> [Evidence and testing roadmap](docs/ROADMAP.md) · [Security limits](SECURITY.md)

## Run the three demos

On Linux x86-64, from this trusted checkout with the [prerequisites](docs/SHOWCASE.md),
run the following command. It builds the local CLI, checks the pinned compilers
and creates an isolated Python 3.12 environment for NumPy.

```sh
sh examples/showcase.sh --repeat 3
```

| Demo | What to watch for |
|---|---|
| [Agent recovery](examples/agent) | Lose a real reply, then recover the stored decision with both workers offline. |
| [Python acceleration](examples/bench/python/accelerate.py) | Compare Rust with NumPy on the same arrays. See medians and how many rounds each wins. |
| [Workflow migration](examples/bench/src/migrate.rs) | Switch after three matches, catch a wrong threshold, then watch Python take over. |

[Run one at a time](docs/SHOWCASE.md) · [Benchmark data](docs/PERFORMANCE.md) · [Safety limits](SECURITY.md)

All three run locally with synthetic data. Dora is optional and excluded from this path.

## Try a lost agent reply

A coding agent submits checks for job `ci-17`. One passed, one failed and one
was blocked. Goose counts them. Blood picks `stop`. Rust records the request
and reply before delivery. If the connection breaks, retry the same job.

```json
{"id":"ci-17","route":"stop","total":3,"failed":1,"blocked":1}
```

The [agent example](examples/agent) closes a real reply pipe, restarts with both
workers offline and recovers the decision with one ledger entry. A changed input
under the same ID is rejected. All-pass goes to human review. This is a local
tool with no model, network calls or merge authority. A downstream action still
needs its own deduplication. [Use it with FOX](docs/USE-CASES.md#route-a-check-result-in-fox).

## What we measured

- **Five minutes under strict isolation.** Blood and Goose each handled
  14,672 readings with zero failed calls and no unexpected restarts.
  After a planned restart, watch recovered the same service state and checksum
  across 18,340 ledger events. [30-second samples](examples/watch/endurance-2026-12-31.csv)
  · [What the guest test covers](docs/PRODUCTION.md#strict-worker-rehearsal).
- **Recover confirmed writes.** After 1,000 forced process exits under load,
  the [watch test](examples/watch/tests/load.rs) found all 699,069 confirmed
  reading IDs in active and retained ledgers on one Linux host. Disk failure
  and power loss remain untested.
- **Compare a replacement.** The [Dora example](examples/dataflow) replayed
  300 averages and 94 notices. One deliberately changed threshold reduced the
  count to 82 and failed the comparison. The optional Rust adapter cleared
  both vulnerability findings. [Seven warnings and separate binaries still need review](SECURITY.md#limits).
- **Choose the right workload.** Goose summarized one million lines in
  **82 ms** versus **593 ms** for a Python loop. On only 100 numbers, the
  Goose worker took **27 µs** and plain Python took **3.2 µs**. Sending
  small requests between processes can cost more than the calculation.

### Where Rust helped Python

Two five-round runs on one Linux x86-64 host used a million values already
in memory. The Python extension uses PyO3 and rust-numpy. It runs with
Python's permissions, outside the worker sandbox.

| Workload | Rust median, run 1 | NumPy median, run 1 | Speedup, run 1 | Speedup, run 2 |
|---|---:|---:|---:|---:|
| Mean and percentiles vs NumPy partition | 3.20 ms | 15.78 ms | 4.94× | 4.93× |
| Incident scan vs vectorized NumPy | 193 µs | 331 µs | 1.72× | 1.57× |

A [third five-round check](docs/PERFORMANCE.md#showcase-check) on the
showcase source measured **5.20×** for the report and **1.51×** for the scan.
Rust finished first in all five rounds for both comparisons.

These results cover two kernels on synthetic inputs. Measure your own
workload, including data preparation and I/O, before switching.

![Report times from 100 to one million values](docs/performance/report.svg)

[Method and limitations](docs/PERFORMANCE.md) · [First run](docs/performance/results.json)
· [Repeat](docs/performance/repeat.json) · [Run the benchmark](examples/bench)

## From contract to code

RGB pins Blood 0.0.28 and the Goose programming language v2026.8.
This example defines two calls. Regenerating and compiling after a
field rename catches stale references in each language.

```
app hello

record Summary { count: int, average: float, highest: float? }
choice Mood { calm, busy }
record Opinion { mood: Mood, why: text }

part crunch in goose { summarise(values: [float]) -> Summary }
part rules in blood { judge(summary: Summary, limit: float) -> Opinion }
```

```rust
let summary = crunch.summarise(&SummariseAsk { values }).await?;
let opinion = rules.judge(&JudgeAsk { summary, limit: 50.0 }).await?;
ledger.record(opinion)?;   // wait for the ledger to sync
```

## Start

From a checkout, use Linux x86-64 with Rust 1.89 or later, git, curl, cmake,
a C++ compiler, clang and lld. The optional Dora workspace needs Rust 1.95 or
later. Use a fresh checkout. Until a matching release tag is verified,
pass the local runtime path to `rgb new`. Run these commands from the repository root.

```sh
cargo install --locked --path cli
rgb setup
rgb verify
rgb new hello --runtime "$PWD/runtime"
cd hello
rgb test
rgb run -- 12 15 11 90     # Busy: 90.0 is over the limit of 50.0.
rgb dev -- 12 15 11 90
```

[Guide](docs/GUIDE.md) · [Tester checklist](docs/PUBLIC-TEST.md) · [Try it and give feedback](docs/TRY-IT.md)
· [Workflow examples](docs/USE-CASES.md) · [Service monitor](examples/watch) · [Changes](CHANGELOG.md)

## What it can and can't do

- **Recovery.** A failed part can be replaced on the next call. The runtime
  checks contract compatibility, clears the child environment and bounds replies.
  Keep external actions idempotent and reconcile uncertain outcomes.
- **Isolation.** Set `RGB_SANDBOX=required` to refuse a worker without full
  Landlock and seccomp coverage. Normal mode can run with incomplete protection.
  System paths remain readable. A file-read grant is broad. See [Security](SECURITY.md).
- **Storage.** One writer per ledger. Replay cost grows with history. Back up the
  ledger, keep a separate trusted checkpoint and test restore before relying on it.
- **Scope.** Tested here on Linux x86-64. macOS and arm64 are unverified.
  Remote parts and streamed replies are outside this release.

[Validation roadmap](docs/ROADMAP.md) · [Operating limits](docs/PRODUCTION.md)
· [Contribute](CONTRIBUTING.md) · [Apache 2.0](LICENSE) · [Credits](NOTICE)
