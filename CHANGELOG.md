# Changes

Until 1.0, any version may change the contract, the generated code and the ledger. A ledger of an older version stays readable
unless this page says otherwise.

## 0.5.1 stabilization (source preview)

- Clear both Rust adapter audit findings with a [verified transport patch](docs/DATAFLOW.md#build-the-adapter-from-verified-source).
  Prepare the source before building Dora. [Seven warnings remain](SECURITY.md#limits).
- Add a [strict five-minute rehearsal](docs/PRODUCTION.md#strict-worker-rehearsal) with worker counters and restart verification.
  The recorded test used a Linux guest and a memory-backed ledger.
- Track [native Landlock and longer persistent-storage tests](docs/ROADMAP.md) as future work.
- Run three local demos with `rgb demo` and repeat the comparison with `rgb bench`. [Rehearsal guide](docs/SHOWCASE.md).
- Refuse a replaced or unexpectedly resized ledger before acknowledging a write. Exercise partial writes and sync failures.
- Protect the previous Goose installation during upgrades and make Dora opt-in.
- Run `rgb verify` to check exact Blood and Goose versions and required sandbox policy.
- Harden ledger recovery, checksums, child startup and the Python extension.
- Compare the Rust kernels against NumPy partition and vectorized incident detection.
- Use the checked-out runtime until a matching public tag is verified.

## 0.5.0, initial test candidate

- A benchmark against Python and numpy, with [all numbers](docs/PERFORMANCE.md)
- Rust called from Python with rust-numpy, in `examples/bench/native`
- `rgb new` uses the version of the framework that belongs to `rgb`
- `rgb setup` says what takes long, and `rgb doctor` names the version and the system
- [A page for testers](docs/TRY-IT.md)

## 0.4.0

- Ledgers with checksums, and `rgb ledger` to check them
- A stricter sandbox, and `RGB_SANDBOX=required`
- Counters for each part, and a test that kills an app under load

## 0.3.0

- Parts as Dora nodes, recordings, and `rgb-dora parity`

## 0.2.0

- The sandbox, shortened ledgers, and `rgb dev`

## 0.1.0

- The contract, the generators, the runtime and the first example
