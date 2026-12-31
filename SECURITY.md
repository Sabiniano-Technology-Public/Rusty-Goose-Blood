# Security

## Reporting a problem

Please use [private vulnerability reporting](https://github.com/Sabiniano-Technology-Public/Rusty-Goose-Blood/security/advisories/new)
and not a public issue. Only the newest version gets fixes.

## What protects you

- **Parts run in a sandbox** on Linux with [Landlock](https://landlock.io). They can't write files, use TCP, or reach other
  programs by signals and abstract sockets. They can read `/usr` and other places where programs and libraries are, and
  the rest only if `app.rgb` says `may read files`. `rgb doctor` tells whether it works on your computer.
- **Blood's compiler refuses rules that touch files or the network**, unless they say so.
- **Parts don't get the app's environment variables**, where secrets often are.
- **A part can't stop the app:** it is stopped after 10 seconds, its answers are limited in size, and it is replaced.
- The app itself has no unsafe Rust code of ours.

## What doesn't

- The sandbox is only as good as the kernel: TCP needs Linux 6.7, signals and sockets 6.12, and older ones leave these open.
  Kernels without Landlock, and macOS, have no sandbox, and the app starts anyway.
- UDP isn't restricted, so a hostile part could send out what it was given. The sandbox is meant for mistakes. Don't run
  parts that you don't trust.
- The ledger isn't encrypted, and whoever can write to it can change history.
- Blood is pre-alpha, and its makers say that it isn't for production.
