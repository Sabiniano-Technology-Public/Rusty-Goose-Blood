<div align="center">
  <img src="assets/logo.png" width="180" alt="Rusty Goose Blood: a black goose in a rusty gear, dripping with blood" />
  <h1>Rusty Goose Blood</h1>
  <p><em>Blood decides, Goose counts, Rust acts.</em></p>

  [![Rusty Goose Blood](assets/badge.svg)](https://github.com/Sabiniano-Technology-Public/Rusty-Goose-Blood)
  [![Built with FOX Framework](https://img.shields.io/badge/Built%20with-FOX%20Framework-f97316?style=for-the-badge)](https://github.com/Sabiniano-Technology-Public/FOX-Framework-Public)
  [![Website](https://img.shields.io/badge/Website-sabiniano.tech-090a0d?style=for-the-badge)](https://sabiniano.tech/)

  ![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-lightgrey)
  ![Status: early](https://img.shields.io/badge/status-early-a30d12)
</div>

A framework for apps in three languages: **Blood decides, Goose counts, Rust acts.**

You describe once, in `app.rgb`, what the parts say to each other. The command `rgb` writes the code between them, so you
only write functions. A field that you rename in one place is a compile error everywhere else, not a surprise at night.

> **Early.** Blood is pre-alpha and Goose is young. Versions are pinned: Blood 0.0.28 and Goose v2026.8. "Goose" is
> [the programming language](https://github.com/aardappel/goose), not the AI agent of the same name.

| Language | Its job | What you get |
|---|---|---|
| [Blood](https://blood-lang.org) | Rules: what should happen | The compiler refuses a rule that touches files or the network |
| [Goose](https://github.com/aardappel/goose) | Heavy work on much data | No garbage collector, and lists that are views into the request |
| Rust | Network, files, clocks, secrets | A typed client for each part, and a ledger that survives crashes |

## What it looks like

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
ledger.record(opinion)?;   // on disk when this returns
```

## Start

You need Linux or macOS, Rust 1.89, git, cmake, a C++ compiler, clang and lld.
Start in the source directory. The example creates a sibling directory named `hello`.

```sh
RGB_ROOT="$PWD"
cargo install --locked --path cli
rgb setup                  # installs Blood and Goose below your home folder
cd ..
rgb new hello --runtime "$RGB_ROOT/runtime"
cd hello
rgb test
rgb run -- 12 15 11 90     # Busy: 90.0 is over the limit of 50.0.
rgb dev -- 12 15 11 90     # the same, and again whenever you change a file
```

- **[Guide](docs/GUIDE.md):** the contract, each language, testing and moving an app to a server
- **[`examples/watch`](examples/watch):** watches services over HTTP. Its test kills it after every reading.

## What it can and can't do

- **A crash costs one call at most.** Broken parts are replaced, and an old build is refused by its fingerprint.
- **Tested on Linux x86-64 only.** macOS should work. Windows doesn't.
- **Parts run in a sandbox** on Linux with Landlock: no writing of files, no TCP, and reading only if `app.rgb` allows it. On
  macOS and older kernels there is none. See [Security](SECURITY.md).
- **One app at a time can have a ledger open.** It is read at the start, so shorten it when it gets long.

## Badge

For an app that is built with it:

```md
[![Built with Rusty Goose Blood](https://raw.githubusercontent.com/Sabiniano-Technology-Public/Rusty-Goose-Blood/main/assets/badge.svg)](https://github.com/Sabiniano-Technology-Public/Rusty-Goose-Blood)
```

## Work on the framework

```sh
cargo test                       # quick, without Blood and Goose
cargo test -- --include-ignored  # everything, with both compilers
```

| Folder | Content |
|---|---|
| `cli/` | The command `rgb`: contract, generators, starter app |
| `runtime/` | The Rust library: parts and ledger |
| `examples/` | Apps that use it |

## License

[Apache 2.0](LICENSE). See [NOTICE](NOTICE).
