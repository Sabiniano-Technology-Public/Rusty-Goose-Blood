# Watch service readings

The Rust host accepts local HTTP readings. Goose summarizes the latest
20 readings per service and Blood decides when to open or close an
incident. Rust records the changes and recovers state on restart.

Use disposable data. This experimental example has no authentication or
transport encryption. Keep it on the loopback interface.

## Open and close an incident

After [setting up the CLI](../../docs/SHOWCASE.md#prepare-before-presenting)
and adding it to your path, run these commands from `examples/watch`.
Use a fresh directory and keep the same shell for the restart.

```sh
export WATCH_ADDRESS=127.0.0.1:7878
export WATCH_DATA="$(mktemp -d)"
rgb test
rgb run
```

In a second shell, send three failed readings.

```sh
for i in 1 2 3
do
  curl -fsS -H 'Content-Type: application/json' -d '{"service":"shop","ms":80,"failed":true}' http://127.0.0.1:7878/readings
done
curl -fsS http://127.0.0.1:7878/services
```

The third failure opens an incident. Stop the app with Ctrl+C in the first
shell and run `rgb run` there again. In the second shell, check that
`incidents_so_far` is still one. Send five good readings to close it.

```sh
curl -fsS http://127.0.0.1:7878/services
for i in 1 2 3 4 5
do
  curl -fsS -H 'Content-Type: application/json' -d '{"service":"shop","ms":80,"failed":false}' http://127.0.0.1:7878/readings
done
curl -fsS http://127.0.0.1:7878/health
```

The last reading should return `"incident":null`. The health endpoint shows
worker calls, failures, starts and the latest ledger checksum. The manual
example keeps the ledger in `WATCH_DATA`. On startup, watch compacts it
when it contains more than 100,000 events by default. `WATCH_MANY` sets
that threshold.

## Check recovery

The [strict rehearsal](../../docs/PRODUCTION.md#strict-worker-rehearsal)
uses a separate temporary ledger. It supports a two-second smoke test and
a five-minute run. The [recorded intervals](endurance-2026-12-31.csv)
come from a Linux guest with a memory-backed ledger. [Native isolation
and longer runs](../../docs/ROADMAP.md#before-extending-the-test) remain planned.

See the [Goose summary](crunch/crunch.goose), [Blood rules](rules/rules.blood),
[Rust host](src/main.rs) and [restart tests](tests/killed.rs).
