# Run the RGB 0.5.1 demos

Recover a lost agent decision, compare Rust with NumPy and roll back a
workflow when two implementations disagree. These examples use synthetic
inputs with no API key, model, live repository or Dora process. Blood is
pre-alpha. Run trusted code under human supervision.

## Prepare before presenting

Use Linux x86-64 with Rust 1.89 or newer, Git, curl, CMake, a C++ compiler,
clang, lld and Python 3.12 with venv support. From the checkout root, run

```sh
sh examples/showcase.sh --repeat 3
```

The script builds the locked CLI in `target/release`, sets up and checks
Blood 0.0.28 and Goose v2026.8, then installs NumPy 2.3.5 in
`target/rgb-demo-py312`. The first run may download compilers, crates
and a Python wheel. It builds the examples once per invocation.

To run individual demos, keep the same checkout and set up your shell.

```sh
export PATH="$PWD/target/release:$PWD/target/rgb-demo-py312/bin:$PATH"
rgb verify
rgb demo
```

Read the sandbox status. To require isolation, set `RGB_SANDBOX=required`
before running any of these commands. If strict verification fails, stop
and use a compatible machine. Python and the Rust extension always run with
the host's privileges.

## Three moments to show

| Command | What to watch for |
|---|---|
| `rgb demo agent` | Rust saves the answer before the caller loses the reply. The retry succeeds with both workers absent. A conflicting retry fails and the ledger still holds one event. |
| `rgb demo accelerate` | Python gives Rust and NumPy the same prebuilt arrays. The ratio is NumPy time divided by Rust time. A value below one favors NumPy. |
| `rgb demo migrate` | Python controls three batches while RGB runs alongside it. RGB takes two decisions. A wrong threshold misses the incident at 80.5. Python takes over on batch six and closes the incident on batch seven. |

**Agent recovery.** The [agent example](../examples/agent) sends a real
reply into a closed pipe and retries from a fresh process. A blocked check
yields `stop`. All passing checks go to human review. Authenticate inputs
and deduplicate external actions separately.

**Acceleration.** The [live comparison](../examples/bench/python/accelerate.py)
measures warm arrays in six rotating rounds. It checks each answer against a
reference outside the timed region. Rust copies the report's working data and
borrows the incident input. The [full study](PERFORMANCE.md) uses a different
generator, threshold and sample counts. Expect different timings.

**Migration.** The [routing example](../examples/bench/src/migrate.rs)
compares the generated client with an independent [Python reference](../examples/bench/python/reference.py).
The deliberate mismatch is the only expected difference. Missing workers
and unexpected mismatches fail the command. No live routing changes.

## Reproduce the checks

After the setup above, run

```sh
rgb demo agent --repeat 100
(cd examples/agent && python3 -B rehearse.py)
rgb demo migrate --repeat 12
python3 -B examples/bench/python/test_accelerate.py
python3 -B examples/bench/python/test_page.py
rgb bench
```

The agent rehearsal checks 500 distinct requests, 500 shuffled offline
replays and 50 conflicting retries using a temporary ledger. The benchmark
writes `examples/bench/results/latest.json`. Save that file before a second
invocation. Use `ROUNDS=1 rgb bench` for a smoke test and full five-round
measurements for comparisons.

A [separate five-minute rehearsal](PRODUCTION.md#strict-worker-rehearsal)
verified worker controls and restart recovery in a Linux guest with a
memory-backed ledger. [Native Landlock and longer runs](ROADMAP.md) remain
planned. Stop on any unexpected mismatch or ledger failure and save the
redacted output.

[FOX workflow](USE-CASES.md#route-a-check-result-in-fox) ·
[Known risks](../SECURITY.md) · [Tester checklist](PUBLIC-TEST.md)
