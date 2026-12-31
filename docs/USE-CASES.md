# Where RGB fits

Choose a single task that can run alongside your current system. Keep the
original implementation in charge until the outputs match and the costs meet
your targets. RGB is experimental and Blood is pre-alpha.

## Route a check result in FOX

The [agent example](../examples/agent) takes a job ID and check outcomes,
then recommends a next step. A caller that loses the reply can request the
same decision again. Here is one way to fit the tool into a
[FOX Framework](https://github.com/Sabiniano-Technology-Public/FOX-Framework-Public)
workflow.

| Step | What the team does | What RGB contributes |
|---|---|---|
| Define | Agree on the policy, risks and fallback. | One [contract](../examples/agent/app.rgb) names inputs and outputs. |
| Assign | Give a worker one task and a stable attempt ID. | Rust validates the request before opening the ledger. |
| Test | Compare every route with the [Python rule](../examples/agent/check.py). | Goose counts passing, failed and blocked checks. |
| Decide | Require human approval before acting. | Blood returns `stop` for a blocker, `fix` for a failure or `review` if all pass. |
| Recover | Retry the same attempt after delivery fails. | Rust returns the saved answer even with both workers offline. |

Authenticate the check source and bind each unique ID to the revision,
policy and attempt. Use a new ID after a policy change. Serialize writers
and restrict ledger access. The demo consumes supplied results. It runs no
model and performs no external action. Downstream systems must authorize
and deduplicate their own actions.

## Replace one Python step

Profile the current pipeline, freeze representative inputs and compare a
candidate with the original implementation. Include a deliberate mismatch
to test rollback. [Run the migration demo](SHOWCASE.md#three-moments-to-show)
to see the handoff and recovery.

For a trusted Python process, compare NumPy with the in-process Rust
extension. For a log scan, Goose can work in a separate process. Include
the cost of moving data and the memory needed for each approach.
[Read the measurements](PERFORMANCE.md) before choosing.

For isolated evaluation, the optional [Dora example](../examples/dataflow)
replays recorded results and detects a changed threshold. Review the
[dependency warnings](../SECURITY.md#limits) first.

## Recover confirmed readings

The [watch load test](../examples/watch/tests/load.rs) found all 699,069
confirmed reading IDs across active and retained ledgers after 1,000
forced exits on one Linux host. Read the [test limits](PRODUCTION.md#what-is-tested).
Keep backups and a separate trusted checksum. Power loss and storage
failures remain untested.

## Review a rule

A typed contract can express a proposed tool policy. For example, a
worker can return a decision and the reason behind it.

```
record Action { tool: text, target: text, cost: float }
choice Verdict { allow, ask, refuse }
record Ruling { verdict: Verdict, why: text }

part rules in blood { judge(action: Action, spent_today: float, daily_limit: float) -> Ruling }
```

The host must enforce the decision, check identity and handle authorization.

## When to use another approach

A shared ledger across machines needs a storage system designed for
concurrent writers. Large media payloads can be expensive to send through
worker pipes. A small script may need only one language. Keep safety-critical
and high-value workflows outside this [experimental build](PRODUCTION.md).
