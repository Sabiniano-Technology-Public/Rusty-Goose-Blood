import pyarrow as pa
from dora import Node

node = Node()
for event in node:
    if event["type"] == "INPUT":
        average = event["value"].to_numpy().mean()
        node.send_output("average", pa.array([float(average)]), event["metadata"])
