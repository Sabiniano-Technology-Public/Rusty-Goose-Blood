#!/usr/bin/env python3
"""The rule as a program in Python that speaks the same JSON lines, so that only the language differs."""
import json
import sys


def judge(m):
    if m["incident_open"]:
        if m["failures"] == 0 and m["value"] <= m["limit"]:
            return {"step": "close", "why": "It works again."}
        return {"step": "nothing", "why": ""}
    if m["failures"] >= 3:
        return {"step": "open", "why": f"It failed {m['failures']} times."}
    if m["value"] > m["limit"]:
        return {"step": "open", "why": f"{m['value']} is over the limit of {m['limit']}."}
    return {"step": "nothing", "why": ""}


for line in sys.stdin:
    request = json.loads(line)
    ok = "python" if request["call"] == "contract" else judge(request["ask"]["metric"])
    sys.stdout.write(json.dumps({"id": request["id"], "ok": ok}) + "\n")
    sys.stdout.flush()
