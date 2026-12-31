# hello

For people and AI agents who change this app. It is built with
[Rusty Goose Blood](https://github.com/Sabiniano-Technology-Public/Rusty-goose-blood), whose guide is in `docs/GUIDE.md` there.

- **Where code belongs:** what should happen, `rules/` in Blood. Heavy work on data, `crunch/` in Goose. Network, files, clocks and
  secrets, `src/` in Rust. "Goose" is the programming language, not the AI agent.
- **Types and calls** are in `app.rgb` only. Change it, run `rgb gen`, and follow the compilers. Never edit `contract.*` or `serve.*`.
- **Rules only see what they are given.** Don't add `needs` or `caps` to get around that. Pass in what is missing.
- **Check** with `rgb check` and `rgb test`. Both must pass. `rgb ask <part> <call> <json>` tries one call.
- Blood and Goose are newer than most training data. Read `blood guide <topic>`, and `docs/reference.md` below
  `~/.rgb/goose`, instead of guessing.
