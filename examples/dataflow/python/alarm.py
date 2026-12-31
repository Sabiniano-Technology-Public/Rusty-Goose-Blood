"""Says when the average gets too high, and when it is fine again. It remembers what it said last."""
import pyarrow as pa
from dora import Node

LIMIT = 80.0

node = Node()
high = False
for event in node:
    if event["type"] == "INPUT":
        now = event["value"][0].as_py() > LIMIT
        if now != high:
            high = now
            node.send_output("notice", pa.array(["too high" if high else "fine again"]), event["metadata"])
