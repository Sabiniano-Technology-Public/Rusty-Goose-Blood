"""Sends the same 300 readings on every run, so that runs can be compared."""
import pyarrow as pa
from dora import Node

node = Node()
x = 1
for n in range(300):
    values = []
    for _ in range(5 + n % 20):
        x = (x * 1103515245 + 12345) % 2147483648
        values.append((x >> 16) % 1000 / 7)
    node.send_output("values", pa.array(values))
