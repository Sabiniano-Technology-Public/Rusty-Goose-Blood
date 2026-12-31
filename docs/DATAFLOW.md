# Dataflow with Dora

[Dora](https://github.com/dora-rs/dora) connects programs, called nodes, that pass data on through shared memory. You can replace a
node in Python by one in Blood, Goose or Rust, and prove with a recording that it sends the same as before. Then you do the next.

```sh
rgb setup --dora                              # Linux on x86-64. Elsewhere, use Dora's installer for 1.2.0.
# From a trusted RGB checkout, with Python 3.12 and Rust 1.95 or newer
python3.12 -B dora/prepare.py
cargo audit --file dora/Cargo.lock
cargo install --locked --path dora
pip install dora-rs==1.2.0                    # for nodes in Python
```

## Build the adapter from verified source

Before each adapter build, run the preparation command above. It verifies the
crates.io archive of Zenoh transport 1.10.2 against its original SHA-256 and
stages two dependency changes in the ignored `dora/.zenoh-transport` directory.
It refuses edits, extra files and symlinks on subsequent checks. To recover
from a mismatch, move that directory aside for inspection and prepare again.
Keep the directory with your local checkout while building. Set
`CARGO_NET_OFFLINE=true` to require a cached archive.

The patch selects checked LZ4 block decoding and Crossbeam's queue for
shared-memory handoffs. It affects the Rust adapter only. Use the separate
upstream CLI and Python wheel on a trusted, isolated test system.
See [remaining warnings](../SECURITY.md#limits).

## Replacing a node

[`examples/dataflow`](../examples/dataflow) has all of this, ready to try.

**1. Record how it is now.** Take a run with interesting data. Keep the file: it is what you compare with from now on.

```sh
rgb-dora record before.yml golden.drec
```

This is `dora record`, but it takes the way through Dora's daemon, where messages aren't dropped silently, and fails if some
are missing. With `dora record` alone, about one in twenty of our recordings lacked messages without saying so. The other way
costs time, so don't use a recording to judge how fast a dataflow is. Messages can be 64 MB at most.

**2. Write the part.** Its arguments have the names of the node's inputs, and its answer has the names of the outputs:

```
record Average { average: float }
part crunch in goose { average_of(values: [float]) -> Average }
```

**3. Put it in the place of the old node:**

```yaml
  - id: average
    path: rgb-dora                   # was: python/average.py
    args: run crunch.average_of
    inputs: { values: sensor/values }
    outputs: [average]
```

**4. Prove it.**

```sh
rgb build
rgb-dora parity golden.drec dataflow.yml
```

```
✗ average:
    average: 94 of 300 messages differ. The first is message 10: value 1 was 53.183673469387756 and is 53.18367346938776, 1.3e-16 apart for their size
✓ alarm: the same 94 messages
```

Here NumPy added the numbers in another order. That is no mistake, so say how much is fine: `--tolerance 1e-14`. It is meant
relative to the size of the numbers, and applies to floats only.

It exits with 0 if all is the same, 1 if not, and 2 if it couldn't find out, so it can guard every change in continuous
integration.

## How it checks

For each node that isn't as in the recording, Dora replays what its neighbours sent, only the new node runs, and Dora records
what it sends. So a mistake in one node doesn't blur the others, and nothing acts on the outside.

- A **node in Rust** or a changed node in Python is checked the same way. It doesn't need a part.
- A node with **several inputs** is replayed at the recorded speed, because only that says what came first. Close calls can still
  come in another order.
- What can't be checked is said and counts as a failure: nodes with a timer as input, without inputs, or whose outputs
  aren't in the recording.
- Metadata isn't compared.

## What a part gets and sends

| In `app.rgb` | Arrow |
|---|---|
| `float`, `int`, `bool`, `text` | An array with one value |
| `[float]`, `[int]`, `[text]` … | An array |
| A record, or a list of records | An array of structs |

All widths of numbers are understood. Sent are float64 and int64, unless `RGB_TYPES` says otherwise:

```yaml
    env:
      RGB_TYPES: average=float32
      ARG_LIMIT: 80
```

- **An argument that isn't an input** comes from the variable `ARG_` and its name, such as `ARG_LIMIT` for `limit`.
- **Several inputs:** an optional argument is given only when it has just come. Of the others the last value is given, and the
  part isn't asked before each has come once.
- **Not every message needs an answer:** if an optional field of the answer is empty, nothing is sent.
- **Memory:** if there is an optional argument `state` and the answer has a field `state`, the answer's is given to the next call.
- The node looks for `app.rgb` in the dataflow's folder and above, and for the parts in `build/parts` beside it. `RGB_APP` and
  `RGB_PARTS` name other folders.
- If a call fails, the node ends with an error, and Dora shows it.

## How fast it is

Time from sending to receiving, in microseconds, as the median of about 440 messages. Two hops, with a node in the middle that
computes an average, on a cloud computer with two processors:

| Numbers in a message | Python and NumPy | Goose |
|---|---|---|
| 1,000 | 720 to 760 | 690 to 760 |
| 10,000 | 750 to 840 | 880 to 910 |
| 100,000 | 1,040 to 1,060 | 2,350 to 2,510 |

Without a node in the middle it was 475. Between Dora's nodes nothing is copied, but a part gets its data through a pipe. For
images and other large data, write the node in Rust with [Dora's library](https://docs.rs/dora-node-api).
