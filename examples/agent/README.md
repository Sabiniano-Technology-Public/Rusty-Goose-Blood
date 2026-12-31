# A CI routing tool an agent can retry

Suppose a coding agent asks where to send a CI job and loses the reply.
This tool saves the decision first. A second invocation can recover it
even with both compiled parts offline. No model or network service is needed.

From this directory with the RGB toolchain installed and Python 3 available, run

```sh
rgb gen
rgb test
rgb build
python3 check.py --demo
python3 rehearse.py
mkdir -p data
unset RGB_PARTS
printf '%s\n' '{"id":"ci-17","results":[0,1,2]}' | build/agent data/jobs
printf '%s\n' '{"id":"ci-17","results":[0,1,2]}' | RGB_PARTS=/absent build/agent data/jobs
rgb ledger data/jobs
```

The guided run uses a temporary ledger and ignores stale worker paths.
The rehearsal checks 500 decisions, 500 shuffled offline retries and 50 conflicting
requests with an independent Python rule. Each invocation gets a fresh ledger.

The two manual calls reuse data/jobs. Both calls return the same decision.
A fresh ledger has one record. Reusing a ledger can skip the initial computation.

```json
{"id":"ci-17","route":"stop","total":3,"failed":1,"blocked":1}
```

Pass one JSON object on stdin and close it. Limit the input to 8,192 bytes.
Use a unique ID per CI attempt (1–64 ASCII letters, digits, dots, underscores
or hyphens) and an ordered list of 1–256 integer results. Goose counts the
outcomes. Blood routes any blocked check (2) to `stop`, otherwise any failed
check (1) to `fix`, otherwise all passing checks (0) to human `review`.
Rust rejects a changed list for the same ID. Errors exit nonzero.

The Python check closes the reply pipe, waits for the worker to exit and
retries without parts. It checks ledger bytes, invalid requests, all 27
three-check combinations and the 256-item boundary against a reference rule.

Use one writer and a trusted local ledger. Startup replays the entire history.
Blood is pre-alpha. This demo only recommends a route. It runs no submitted
commands, merges nothing and gives no delivery guarantee for downstream actions.
