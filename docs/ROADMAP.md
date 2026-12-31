# RGB 0.5.1 validation roadmap

**Experimental · 31 December 2026**

The next test is a five-minute run on Linux x86-64 with native Landlock,
seccomp and persistent storage. So far, the strict controls passed in a
temporary guest with a memory-backed ledger. Blood is pre-alpha. Use trusted
code, synthetic data and human review throughout these tests.

## What we measured

| Test | Observed result | Limit |
|---|---|---|
| [Worker controls](../runtime/tests/part.rs) | The guest denied the test file read by default, allowed it with a grant and blocked writes, TCP and UDP in both modes. The unrestricted control succeeded. | Landlock was unavailable on the outer kernel. A separate build environment refused strict mode. |
| [Five-minute run](../examples/watch/endurance-2026-12-31.csv) | 14,672 readings, 1,834 incident cycles and 18,340 events in 300.157 seconds. Each worker started once and reported zero failures. The service state, event count and checksum matched after restart. | One emulated CPU, 512 MiB, no external network and a memory-backed ledger. |
| [Forced exits](PRODUCTION.md#what-is-tested) | A separate load test recovered all 699,069 confirmed reading IDs across 1,000 forced exits. | Power loss and failing media remain untested. |
| [Three demos](SHOWCASE.md) | Three complete repetitions passed, including offline replay of a lost reply, rejection of conflicting input, numeric comparisons and rollback to Python. | Local fixtures only. External actions need separate authorization and deduplication. |
| [Two benchmark runs](PERFORMANCE.md#repeatability) | On one million prebuilt values, Rust beat NumPy in all ten rounds per workload. Median speedups were 4.94× and 4.93× for the report, 1.72× and 1.57× for the incident scan. | One Linux host, synthetic inputs and a Rust extension running with Python's privileges. |
| [Optional Dora](../SECURITY.md#limits) | The adapter changes cleared two audit findings. All seven lockfiles had zero reported vulnerabilities. Two replays matched 300 averages and 94 notices. A wrong threshold produced 82 and failed as intended. | Six maintenance warnings and one soundness warning remain. The upstream CLI and Python wheel have separate dependencies. |

The 0.5.1 checks also included 47 Rust workspace tests with both compilers,
three Rust adapter tests, three transport preparation tests and three
endurance unit tests. Use the [tester checklist](PUBLIC-TEST.md) to compare
your results. Record any skipped or unsupported checks separately.

## Native Landlock test

1. Use a dedicated Linux x86-64 test environment and an unprivileged
   account without secrets or access to internal services. Record the
   kernel, architecture, [tool versions](SHOWCASE.md) and available space.
   Check the mount and set `TMPDIR` to an empty directory on a dedicated
   persistent test volume.
2. Follow the [strict worker rehearsal](PRODUCTION.md#strict-worker-rehearsal)
   on the host. Require `rgb verify` to succeed with `RGB_SANDBOX=required`
   and exactly one passing `the_sandbox_holds` test with `CI=1`.
   Stop on a skip, incomplete protection or a failed assertion.
3. Run the two-second smoke check and then the five-minute test. Retain
   the interval logs and restart result outside the temporary directory.
   The harness deletes its ledger on exit.
4. On a separate unsupported host, confirm that strict verification refuses
   to proceed. Report this separately from the successful enforcement test.

See the [kernel Landlock guide](https://docs.kernel.org/userspace-api/landlock.html)
and [RGB worker policy](../runtime/src/sandbox.rs). The sandbox applies to
spawned workers. Python, native extensions, build tools and the host remain trusted.

## Before extending the test

The [watch harness](../examples/watch/endurance.py) accepts only 2 or 300
seconds. Each invocation starts fresh workers and a fresh ledger. Longer
runs require three changes.

- Bound the generated latencies and identify each reading independently.
  The current input grows by 1/32 ms per reading. At reading 32,016, a
  focused replay gave a median of 1,000.1875 ms. Blood correctly kept
  the incident open while the fixture expected a close. Cover this
  boundary and a deliberately slow service in separate tests.
- Allow longer durations and a dedicated state directory. Retain the
  ledger, archives and independent checkpoints on failure. Measure disk
  usage, memory, response latency and restart time before setting limits.
- Test recovery with and without [compaction](../runtime/src/ledger.rs).
  The harness sets `WATCH_MANY=1000000`. At the target of 50 readings
  per second, 24 hours would produce about 5.4 million events. Allow for
  the compaction message before readiness and set a measured startup deadline.

## Longer runs

These stages are **planned**. Keep one service running continuously during
each timed interval. Start timing after readiness. Restart against the same
persistent data at the end, then review the results before advancing.

| Stage | What to prove |
|---|---|
| 30 minutes | Pass the input boundary, check every response and establish restart and resource baselines on disk. |
| 4 hours | Stay inside the recorded memory, latency and disk budgets and recover all confirmed readings. |
| 24 hours | Verify archived history and the active ledger across compaction. Restore from a separate backup. |

Check both workers every 30 seconds. Require one start per worker during the
timed interval, zero failed calls, no five-second stalls and one call per
reading per worker. Expect one open, one close and ten events for every
eight readings. Compare every confirmed ID with the retained history.

Without compaction, require the same sequence, service state and checksum
after restart. With compaction, verify the archive, the snapshot's `before`
link to the prior checksum, sequence continuity and restored state. The
snapshot has its own checksum.

## Remaining work

- Review the seven Dora warnings and test the CLI and Python wheel separately.
- Test power cuts and failing disks on disposable equipment. Evaluate arm64
  and macOS separately and obtain an independent sandbox and ledger review.
- Keep the [production criteria](PRODUCTION.md#what-must-happen-before-we-call-it-ready)
  in place even after a successful 24-hour run.
