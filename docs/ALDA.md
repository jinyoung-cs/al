# ALDA

The al static analyzer — type checker now, full linter later (the `clippy`/`ruff`
of al). Today it is `alda check`; it will grow into linting, style enforcement,
and diagnostics.

## The name

**ALDA** is 알다 — Korean for *"to know."* A static analyzer's whole job is to
**know** things about your code before it runs, so the pun is the real reason
for the name. It ties to the language itself: al (알) means *seed*; ALDA (알다)
is the tool that *knows* the seed.

The backronym **al Diagnostics & Analysis** is secondary — a loose wink, not a
justification. Lead with 알다/"to know"; the English expansion is just there to
be cute.

## CLI

```
alda run <file>                // run a program (bare `alda <file>` is shorthand)
alda check [--strict] <file>   // type-check without running
alda repl                      // interactive session
```

Planned: `alda fmt` (format) and `alda lint` (style + correctness). `alda`
reads clean as a CLI verb and collides with no well-known tool.
