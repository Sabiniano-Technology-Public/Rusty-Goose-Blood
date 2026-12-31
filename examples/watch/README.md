# watch

Watches services. Whatever checks them sends its readings, and `watch` opens and closes incidents.

```sh
rgb test
rgb run
```

In another terminal:

```sh
for i in 1 2 3; do
  curl -s -H 'Content-Type: application/json' -d '{"service": "shop", "ms": 80, "failed": true}' http://127.0.0.1:7878/readings
done
curl -s http://127.0.0.1:7878/services
```

After the third failure in a row, there is an incident. Kill the app and start it again: the incident is still there, and it
isn't opened twice. After five good readings it is closed.

| Where | What |
|---|---|
| `crunch/crunch.goose` | 20 readings in a few numbers |
| `rules/rules.blood` | When an incident begins and ends |
| `src/main.rs` | HTTP, the ledger, and `settle`, which finishes what a crash interrupted |
| `tests/killed.rs` | Kills it after every reading, and in the middle of a line |

It has no sign-in, so it listens on this computer only. `WATCH_ADDRESS` and `WATCH_DATA` change where it listens and
where it keeps its ledger. When it starts with more than 100,000 events (`WATCH_MANY`), it shortens the ledger.
