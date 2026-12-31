# Contributing to RGB

Use the [tester checklist](docs/PUBLIC-TEST.md) to reproduce a result.
Share a minimal synthetic case, expected and observed behavior and tool
versions. Redact personal data, hostnames, paths and credentials.
Report vulnerabilities through [Security](SECURITY.md).

## Propose a change

1. Follow the [FOX Framework](https://github.com/Sabiniano-Technology-Public/FOX-Framework-Public).
   Open a scout describing the goal, scope, risk and acceptance test. In this
   source checkout, use an issue for the scout and link it in the pull request.
2. Keep each pull request within 25 files and 1,000 changed lines. Preserve
   Git hooks. Include a regression test where practical.
3. Change the contract or generator, then use `rgb gen`. Never edit generated
   contract or server files by hand. Exercise type changes in `cli/tests/all_types`.
4. Follow [setup](README.md#start), then run the checks from the repository root.

```sh
python3 -IB ci/source.py
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace -- --include-ignored
python3 -B examples/bench/python/page.py --verify
```

Add new source paths to the explicit allowlist in `.gitignore`. Leave out
build products, local environments and credentials. Report unsupported
sandbox tests separately. Include [reproduction steps](docs/SHOWCASE.md)
for performance or workflow changes.

Contributions are under the [Apache License 2.0](LICENSE).
