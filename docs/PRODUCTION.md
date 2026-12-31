# Is it ready for production?

**No.** Blood is pre-alpha and long-term operation remains untested.
RGB 0.5.1 is suitable for supervised experiments with trusted code,
synthetic data and a working fallback. Keep the existing system in charge
while comparing outputs. Avoid safety-critical decisions, payments and
irreplaceable data.

[Tester checklist](PUBLIC-TEST.md) · [Testing roadmap](ROADMAP.md) · [Security limits](../SECURITY.md)

## What is tested

| Check | Evidence |
|---|---|
| Confirmed readings after a process exit | With six clients and 1,000 forced exits, the [load test](../examples/watch/tests/load.rs) found all 699,069 confirmed IDs in active and archived ledgers. |
| Ledger recovery and damage detection | [Ledger tests](../runtime/tests/ledger.rs) truncate the final record at each byte, change earlier bytes and omit, reorder or append lines. Reopening discards an incomplete final record. |
| Storage errors | [File-size limits](../runtime/tests/storage.rs) and [simulated sync errors](../runtime/src/ledger.rs) exercised partial writes, failed snapshots and recovery. A changed file length or replacement is rejected before writing. A concurrent rename is still a risk. |
| Worker recovery | [Runtime tests](../runtime/tests/part.rs) cover exits, hangs and malformed replies. The [strict rehearsal](#strict-worker-rehearsal) checks file and socket controls. |
| Contract compatibility | [Compiler tests](../cli/tests/all_types) check round trips with the supported fixtures. |
| Dataflow replacement | [Dora replay](../examples/dataflow/check.sh) matched 300 averages and 94 notices at a tolerance of 1e-14. A wrong threshold produced 82 notices and failed comparison. |

The tests cover process exits and simulated faults. Real power loss, full
or failing disks, months of operation, arm64 and macOS remain untested.

## Strict worker rehearsal

Use an unprivileged account on a dedicated Linux x86-64 system with Bash,
Landlock ABI 6 or newer, seccomp and Python 3.12. Complete the
[toolchain setup](SHOWCASE.md#prepare-before-presenting) and put the
checkout's CLI on your path. Run each step from the root and stop on error.

```sh
export PATH="$PWD/target/release:$PWD/target/rgb-demo-py312/bin:$PATH"
export RGB_SANDBOX=required
rgb verify
CI=1 cargo test --locked -p rusty-goose-blood --test part the_sandbox_holds -- --exact
(cd examples/watch && rgb build)
python3 -B examples/watch/test_endurance.py
python3 -B examples/watch/endurance.py --seconds 2
python3 -B examples/watch/endurance.py
```

Require **one passing Rust test**. The worker can read the test file only
with a grant. Writes, TCP and UDP must fail in both modes. The unrestricted
control must succeed. Setting `CI=1` makes missing enforcement a test failure.

The smoke check takes two seconds. The full test runs for at least 300 seconds
after readiness and finishes the current incident cycle. It checks the latest
20 readings and incident count after every reply, samples both workers about
every 30 seconds and compares the service state and ledger checksum after a
forced restart. The harness deletes its temporary ledger on exit.

### Recorded result

On 31 December 2026, the [five-minute run](../examples/watch/endurance-2026-12-31.csv)
completed 14,672 readings and 1,834 incident cycles in 300.157 seconds.
Each worker started once during the timed interval and reported zero
failures. Watch reopened all 18,340 events and recovered the same service
state and checksum. Counts depend on host speed.

The test used an unprivileged Linux 6.12.122 x86-64 guest with one emulated
CPU, 512 MiB of memory, no external network and a memory-backed ledger.
Landlock was unavailable on the outer kernel. These results apply to the
guest. [Native enforcement and persistent storage](ROADMAP.md#native-landlock-test)
still need separate tests.

## Before you depend on it

1. Require `RGB_SANDBOX=required` on the intended system. The Rust host,
   build tools and in-process Python extensions remain trusted.
2. Set per-exchange time and concurrency limits. `RGB_LIMIT_MS` defaults
   to 10,000. `RGB_WORKERS` limits the number of programs per part.
3. Inspect calls, failures, starts and latency through `stats()` or
   [watch's health endpoint](../examples/watch). Investigate unexpected
   worker starts and stalled requests.
4. Keep one writer and a stable directory with restricted access. Verify
   the ledger with `rgb ledger data/ledger`. Keep an independent copy of
   its last checksum to detect truncation or rewriting.
5. Stop writes or take a consistent snapshot before backup. Retain the
   history files created during compaction and test a restore.
6. Authenticate callers and encrypt traffic. Deduplicate retries after
   lost replies. The examples include no sign-in or transport encryption.

## If Blood or Goose let you down

Use the same contract and input fixtures to compare another implementation
before switching. Keep the original implementation available for rollback.
For an isolated Dora evaluation, [compare recorded outputs](DATAFLOW.md)
and review the [remaining dependency warnings](../SECURITY.md#limits).

## What must happen before we call it ready

- A Blood release its maintainers consider suitable for production.
- Three months of operation with a documented workload and results.
- Tests with power cuts, failing disks and arm64 hardware.
- An independent review of the sandbox and ledger.
