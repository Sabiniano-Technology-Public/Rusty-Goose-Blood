# Guide

- [An app's files](#an-apps-files)
- [The contract](#the-contract)
- [Blood](#blood)
- [Goose](#goose)
- [Rust](#rust)
- [Commands](#commands)
- [Moving an app to a server](#moving-an-app-to-a-server)
- [When something is wrong](#when-something-is-wrong)

## An app's files

| File | Whose |
|---|---|
| `app.rgb` | Yours: the contract |
| `src/main.rs` | Yours: the app |
| `rules/rules.blood`, `rules/rules_tests.blood` | Yours, for a part called `rules` in Blood |
| `rules/package.blood` | Yours: other packages and what the part may use |
| `crunch/crunch.goose`, `crunch/tests.goose` | Yours, for a part called `crunch` in Goose |
| `src/contract.rs`, `*/contract.*`, `*/serve.*` | Written by `rgb gen`. Commit them, but don't change them. |
| `build/` | Written by `rgb build` |

## The contract

```
// A note for readers of this file.
app shop

/// Three slashes describe what follows. The text gets into the generated code.
choice Size { small, large }

record Order {
    size: Size
    amount: int
    note: text?
    tags: [text]
}

record Price { cents: int }

part rules in blood {
    price(order: Order, discount: float) -> Price
}
```

| In `app.rgb` | Rust | Blood | Goose, given | Goose, answered |
|---|---|---|---|---|
| `bool` | `bool` | `bool` | `bool` | `bool` |
| `int` | `i64` | `i64` | `i64` | `i64` |
| `float` | `f64` | `f64` | `f64` | `f64` |
| `text` | `String` | `str` | `const u8[:]` | `u8[]` |
| `T?` | `Option<T>` | `Option<T>` | `T?` | a list with nothing or one value |
| `[T]` | `Vec<T>` | `Vec<T>` | `const T[:]` | a list |
| `choice Size` | `Size::Small` | `.Small` | `contract::Size.Small` | the same |
| `record Order` | `Order` | `Order` | `contract::Order` | `contract::NewOrder` |

- Fields, calls, parts and values are written `like_this`, and types `LikeThis`.
- A call answers with a record. What it is given gets a record of its own: `price` is given a `PriceAsk`.
- A list can't hold lists or optional values. Put them into a record.
- A record can't contain itself.
- `NaN` and infinity aren't numbers in JSON, so a call with one fails.

After a change, run `rgb gen`. The compilers then show you every place to adapt, except for new fields in a Goose answer: they
stay 0 or empty until you set them.

## Blood

A call is a function with the same name. Its types are in the same namespace, so no prefix is needed:

```blood
pub fn price(ask: PriceAsk) -> Price {
    if ask.order.amount <= 0 { return Price { cents: 0 } }
    Price { cents: ask.order.amount * 250 }
}

test "nothing costs nothing" {
    let order = Order { size: .Small, amount: 0, note: .None, tags: [] }
    assert price(PriceAsk { order: order, discount: 0.0 }).cents == 0
}
```

Rules can't read a clock or a file. Pass in what they need to know, such as `incident_open` in `examples/watch`.
"This isn't allowed" is an answer, too: give the record a field for it.

Blood needs a processor with AVX2 on x86-64.

## Goose

A call gets what it is given, and an answer to fill in:

```goose
fn summarise(ask: const contract::SummariseAsk&, out: contract::SummariseOut&) {
    out.count = ask.values.len;                                  // numbers are set
    out.title.append("Sales");                                   // text is appended
    out.highest.push(9.5);                                       // an optional value is pushed, or left out
    for r in ask.rows {
        let note = r.note;                                       // only a local variable can be tested
        if note { out.rows.push(contract::NewRow { name: str(note), total: 1.0 }); }
    }
}
```

- Lists that are given can be indexed. Lists of records with text that you answer with can only be pushed to, so sort first.
- A record inside of an answer is pushed exactly once.
- For very large data, pass the path of a file and let Goose read it. That is faster than JSON. Its part must be allowed to:

  ```
  part crunch in goose may read files { … }
  ```

  With full Landlock enforcement, reads outside the allowed paths fail by default.
  This grant allows broad reads. See [security limits](../SECURITY.md) and use
  `RGB_SANDBOX=required` to refuse incomplete enforcement.

`tests.goose` is a program. It fails if an `assert` does.

## Rust

`rgb gen` writes a client for each part:

```rust
#[rustfmt::skip]
mod contract;
use contract::*;

let rules = Rules::start().await?;      // fails at once if the part is missing or from another contract
let price = rules.price(&PriceAsk { order, discount: 0.1 }).await?;
```

Clients can be cloned and used from many tasks. Up to 4 programs of each part run side by side, or as many as
`RGB_WORKERS` says. A call that takes longer than 10 seconds, or `RGB_LIMIT_MS`, fails, and its program is stopped.
`rules.stats()` counts calls, failures, starts and time, for monitoring.

| Error | Meaning |
|---|---|
| `Start` | The program is missing |
| `OtherContract` | It was built from another `app.rgb` |
| `Died` | It crashed. The next call starts a new one. |
| `Late` | It took too long |
| `Refused` | It couldn't read the request, for example because of `NaN` |
| `Answer` | Its answer doesn't fit the contract |

### The ledger

A `Ledger` is a file of events. What the app knows follows from them:

```rust
#[derive(Default, Serialize, Deserialize)]
struct Stock(i64);

impl State for Stock {
    type Event = i64;                                   // anything that serde can write
    fn apply(&mut self, entry: &Entry<i64>) { self.0 += entry.event; }
}

let mut ledger = Ledger::<Stock>::open("data/ledger")?;
ledger.record(5)?;                                      // on disk when this returns
println!("{}", ledger.state().0);
```

To recover after a process exits:

1. Record what came in, and only then act on it.
2. Record what was decided. Rules give the same answer to the same question, so an unfinished decision can be made again.
3. When the app starts, look for what is unfinished.

`examples/watch` does this in its function `settle`. If you act on the outside, such as by sending a message, a crash
right after sending means that it is sent twice, so give it a number that the receiver can recognise.

The ledger is read when the app starts. When it gets long, shorten it:

```rust
if ledger.events() > 100_000 { ledger.shorten()?; }
```

This puts the state in place of the events. The old file stays beside it, for example as `ledger.until-100001`, until you
delete it. From then on the state is on disk, too, so a field that you add to it later needs `#[serde(default)]`.

Chained checksums help detect accidental damage. They cannot prove that a
suffix is intact or that a writer has kept the original chain. Check the ledger
with `rgb ledger data/ledger` and keep a separate [trusted checkpoint](PRODUCTION.md).

`record` waits for the disk. In an async function, wrap it in `tokio::task::block_in_place`.

## Commands

`rgb help` lists them. Three that save time:

```sh
rgb dev             # builds and starts the app again when a file changes
rgb ask rules judge '{"summary": {"count": 1, "average": 5, "highest": 5}, "limit": 10}'
rgb gen --check     # for continuous integration: fails if the generated files are old
```

## Moving an app to a server

`rgb build` makes `build/<app>` and `build/parts/`. Copy both, and keep them together. The server needs neither
compilers nor this framework, but a system like the one that you built on. `RGB_PARTS` names another folder for the parts.

## When something is wrong

| What you see | What to do |
|---|---|
| `The goose compiler isn't there` | Run `rgb setup`. Other tools are called goose, too, and don't count. |
| `These files don't match app.rgb` | Run `rgb gen` |
| `it isn't there` when a part starts | Use `rgb run` instead of `cargo run` |
| `was built from another contract` | Run `rgb build` |
| Cargo can't fetch `rusty-goose-blood` | The matching tag may be unavailable. Start the app with `rgb new <name> --runtime <path>`. |
