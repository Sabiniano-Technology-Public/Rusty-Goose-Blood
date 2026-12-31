# dataflow

A small Dora dataflow, before and after two of its Python nodes were replaced. See [Dataflow with Dora](../../docs/DATAFLOW.md).

| Node | `before.yml` | `dataflow.yml` |
|---|---|---|
| `sensor` | Python | Python |
| `average` | Python and NumPy | Goose |
| `alarm`, which remembers what it said last | Python | Blood |
| `printer` | Python | Python |

`./check.sh` records the old one, builds the new nodes, and proves that they send the same. It also checks that a wrong limit is
noticed.
