# Contributing

Bug reports and ideas are welcome as issues. For a change:

1. Say in an issue what you want to change, unless it is small.
2. `rgb setup` installs the compilers. Then these must pass:

   ```sh
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test -- --include-ignored
   ```

3. A change of the generated code also needs `rgb gen` in the examples, and `cli/tests/all_types` should show it.

Please use synthetic examples when reporting a problem. Remove credentials,
personal details and local paths from logs before sharing them. See
[Security](SECURITY.md) for reporting vulnerabilities.

Contributions are under the [Apache License 2.0](LICENSE).
