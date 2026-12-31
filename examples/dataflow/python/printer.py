from dora import Node

count = 0
for event in Node():
    if event["type"] == "INPUT":
        count += 1
        last = event["value"][0].as_py()
print(f"{count} notices, and the last one was: {last}", flush=True)
