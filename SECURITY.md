# Security

## Reporting a problem

Keep security details out of issues and pull requests. Use the
[private advisory form](https://github.com/Sabiniano-Technology-Public/Rusty-Goose-Blood/security/advisories/new)
if GitHub offers it. Otherwise, [contact the maintainer](https://links.sabiniano.tech/)
to arrange a private channel before sharing details. Use synthetic examples
and remove credentials, personal data and host information.

## Scope of the isolation result

The 0.5.1 file and socket controls passed inside an unprivileged Linux
guest. Landlock was unavailable on the outer runner. On another unsupported
host, strict mode refused startup. Require a [native test](docs/ROADMAP.md#native-landlock-test)
on the intended host before relying on worker isolation. Keep untrusted
workloads out of this experimental build.

## What the runtime checks

- On Linux, `RGB_SANDBOX=required` refuses a new part unless the requested
  Landlock ABI 6 rules and seccomp filter are fully enforced. Without that
  setting the runtime may start with partial or absent protection.
  `rgb doctor` probes the current machine. Test on the deployment host.
- The file rules allow system and runtime paths plus the part itself. A
  `may read files` grant permits broad reads with the process user's privileges.
  A separate filter denies socket creation and selected other system calls.
  The child starts with a cleared environment.
- Blood checks declared effects. That does not confine arbitrary native code.
  Build scripts, compiler tests, Python extensions and the host are trusted.
- The default deadline is 10 seconds per exchange. Large responses are bounded.
  These controls do not guarantee the availability of the host.

## Limits

- The sandbox is meant for mistakes, and nobody from outside has reviewed it. Don't run parts that you don't trust. There is no
  limit on the memory that a part uses.
- **Optional Dora adapter.** On 2026-12-31, `cargo audit` 0.23.0 against
  RustSec database revision `2c08579b1` found zero vulnerabilities in all
  seven lockfiles. The [verified transport patch](docs/DATAFLOW.md#build-the-adapter-from-verified-source)
  pins [lz4_flex 0.11.6](https://rustsec.org/advisories/RUSTSEC-2026-0041.html)
  and removes lockfree and [owned-alloc](https://rustsec.org/advisories/RUSTSEC-2026-0291.html).
  No advisory is ignored. The adapter still has six maintenance warnings
  and one [lru 0.16.4 soundness warning](https://rustsec.org/advisories/RUSTSEC-2026-0253.html)
  through zenoh-ext. Keep it isolated and use trusted fixtures.
  The upstream Dora CLI and Python wheel are separate binaries. Their
  dependency versions are outside this scan and unchanged by the patch.
- Dora's nodes in Python or Rust don't run in the sandbox. The same runtime policy applies to parts behind `rgb-dora`.
- Keep the unencrypted ledger in a private directory. Chained checks detect accidental damage. A writer can replace the chain or remove a suffix.
  Store the last trusted checksum separately, as [Production](docs/PRODUCTION.md) explains.
- Blood is pre-alpha, and its makers say that it isn't for production.
