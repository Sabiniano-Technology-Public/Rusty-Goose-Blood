# Tester checklist for RGB 0.5.1

Use a trusted local checkout on Linux x86-64. Blood is pre-alpha. Work
with synthetic data and leave external actions disabled. Run commands from
the checkout root in one shell unless instructed otherwise.

## Check the demos

Install the [build prerequisites](SHOWCASE.md#prepare-before-presenting).
The first run downloads dependencies and builds a local CLI and Python environment.

```sh
sh examples/showcase.sh --repeat 3
export PATH="$PWD/target/release:$PWD/target/rgb-demo-py312/bin:$PATH"
rgb verify
```

- [ ] Note the compiler versions and whether complete worker isolation is available.
- [ ] **Agent recovery** returns the same answer after a lost reply, rejects
      conflicting input and leaves a single ledger entry.
- [ ] **Acceleration** agrees with the reference answers. Record any cases
      where NumPy wins. Timings can differ across machines.
- [ ] **Migration** detects the intentional disagreement at 80.5 and
      returns control to Python. The final batch closes the incident.
- [ ] All three repetitions finish successfully.

## Check the implementation

Use Rust with rustfmt and Clippy. Stop at the first unexpected failure
and save the command and redacted output.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked -- --include-ignored
python3 -B examples/bench/python/test_accelerate.py
python3 -B examples/bench/python/test_page.py
(cd examples/agent && python3 -B rehearse.py)
```

- [ ] The compiler-dependent tests ran in the second Cargo invocation.
- [ ] The agent rehearsal completed 500 decisions, 500 shuffled offline
      replays and 50 rejected conflicts without changing the saved history.
- [ ] For a [performance comparison](PERFORMANCE.md), run `rgb bench`
      twice and keep both five-round outputs. Save
      `examples/bench/results/latest.json` elsewhere before the second run.
      Record any correctness mismatch separately from timing differences.

## Check worker isolation and recovery

- [ ] Follow the [strict worker rehearsal](PRODUCTION.md#strict-worker-rehearsal)
      on an isolated machine with Landlock ABI 6 or newer and seccomp.
      If unavailable, mark this check unsupported and stop the isolation test.
- [ ] Require exactly one passing file and socket test, including its
      unrestricted control. Record whether the test ran in a guest or on the host.
- [ ] Confirm the smoke test and full five-minute run each recover the
      same service state and checksum after restart. Record the storage type.

## Optional Dora checks

Use a separate isolated test environment. Review the [remaining warnings](../SECURITY.md#limits)
and [adapter build instructions](DATAFLOW.md#build-the-adapter-from-verified-source)
first. The Rust adapter requires Rust 1.95 or newer. The Python wheel and
Dora CLI have separate dependencies. Use Python 3.12 in an isolated virtual
environment with the tested versions of the example packages.

```sh
python3.12 -m pip install dora-rs==1.2.0 pyarrow==25.0.1 numpy==2.3.5
```

- [ ] Verify the transport source, run `python3.12 -B dora/test_prepare.py`
      and audit `dora/Cargo.lock` with `cargo audit --file dora/Cargo.lock`.
- [ ] Run `(cd dora && cargo test --locked && cargo build --locked --release)`.
- [ ] Follow the [dataflow example](../examples/dataflow) and run
      `./examples/dataflow/check.sh`. Expect matching results for 300
      averages and 94 notices. The deliberate threshold change must fail parity.

## Share useful feedback

Include the failing command, smallest synthetic input, expected and actual
behavior, tool versions, platform and any skipped checks. Remove account
names, hostnames, local paths, credentials and sensitive logs. Follow
[SECURITY.md](../SECURITY.md) for possible security issues.
