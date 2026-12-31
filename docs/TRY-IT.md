# Try RGB 0.5.1

Start with a local demo or create a small app. RGB is experimental and
Blood is pre-alpha. Use trusted code and disposable data on Linux x86-64.
macOS, arm64 and WSL have not been verified.

## Rehearse the three demos

Install the [prerequisites](SHOWCASE.md#prepare-before-presenting) and
run this from the checkout root.

```sh
sh examples/showcase.sh --repeat 3
```

Each repetition recovers a lost reply, compares Rust and NumPy on the same
inputs and catches a deliberate policy error before returning control to
Python. The [showcase guide](SHOWCASE.md) explains how to read each result.

## Make your first change

Follow [Start](../README.md#start) to create a new app with the local
runtime. Use the example values `12 15 11 90`.

1. Check that the app prints `Busy: 90.0 is over the limit of 50.0.`
2. Edit the explanation in `rules/rules.blood`. Run `rgb dev -- 12 15 11 90`
   and check that the new message appears. Stop with Ctrl+C.
3. Rename a field in `app.rgb`. Run `rgb gen` and then `rgb check`.
   Update the handwritten code that uses the old name until the checks pass.
   Leave the generated contract and server files to `rgb gen`.

## Explore one question

| Question | Try this |
|---|---|
| Can a coding agent use a typed tool? | [Replay an agent decision](../examples/agent) and inspect the routing policy. |
| Can the service recover after interruption? | Run the [watch example](../examples/watch) and restart it with the same ledger. |
| Does a Rust extension help my workload? | [Measure the two numeric tasks](PERFORMANCE.md) and compare their inputs with your own. |
| Can I replace one dataflow node? | Review [Dora's dependencies](../SECURITY.md#limits) before trying [record and replay](DATAFLOW.md) in isolation. |

Use the [tester checklist](PUBLIC-TEST.md) for a full run. Only the
[Linux guest rehearsal](PRODUCTION.md#strict-worker-rehearsal) has
demonstrated full worker controls so far. See the [roadmap](ROADMAP.md)
for remaining limits.
