# hello

An app in Rust, Goose and Blood.

| Where | What | Language |
|---|---|---|
| `app.rgb` | The types and calls that the parts share | |
| `src/main.rs` | Everything that touches the world | Rust |
| `rules/rules.blood` | What should happen | Blood |
| `crunch/crunch.goose` | Heavy work on data | Goose |
| `*/contract.*`, `*/serve.*` | Written by `rgb gen`. Commit them, but don't change them. | |

```sh
rgb test
rgb run -- 12 15 11 90
rgb ask rules judge '{"summary": {"count": 1, "average": 5, "highest": 5}, "limit": 10}'
```
