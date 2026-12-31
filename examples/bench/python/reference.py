"""Frozen Python workflow for the demo. No candidate configuration or imports."""
import json
import sys

values, incident_open = json.loads(sys.argv[1])
ordered = sorted(values)
n = len(values)
mean = sum(values) / n
report = {
    "count": n,
    "mean": mean,
    "p50": ordered[(n - 1) * 50 // 100],
    "p95": ordered[(n - 1) * 95 // 100],
    "p99": ordered[(n - 1) * 99 // 100],
    "highest": ordered[-1],
}
step, why = "nothing", ""
if incident_open and mean <= 80.0:
    step, why = "close", "It works again."
elif not incident_open and mean > 80.0:
    step, why = "open", f"{mean} is over the limit of 80.0."
print(json.dumps({"report": report, "decision": {"step": step, "why": why}}))
