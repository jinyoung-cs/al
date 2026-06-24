// Capture groups — one construct `[...]` before a lambda's params lists what
// the closure closes over. It covers three uses: explicit value capture,
// effects (a captured capability), and laziness (a captured thunk).

// ── explicit value capture ───────────────────────────────────────────
// `[base]` snapshots `base` by value; the returned closure sees only it
// (plus the root scope: builtins, prelude). Omit a needed local and it is
// unbound — the group's completeness is self-enforcing.
adder = (base: Int) -> {
  step = [base](n: Int) -> base + n: Int
  step
}: (Int) -> Int
add10 = adder(10)
sum = add10(5)

// ── effects as a captured capability ─────────────────────────────────
// `print` is a builtin (root scope), so it needs no capture; a capability
// you hold as a value would ride in the `[...]` group just like `base`.
announce = (label: Str) -> {
  emit = [label](n: Int) -> { print(label) }: Unit
  emit(0)
}: Unit
shout = announce("counting")

// ── laziness: an opt-in thunk ─────────────────────────────────────────
// `[caps]() -> body` defers `body`; it captures by value and runs only when
// forced. al stays eager — laziness is explicit, never pervasive.
twice = (seed: Int) -> {
  thunk = [seed]() -> seed * 2: Int
  thunk(())
}: Int
forced = twice(21)

(sum = sum, forced = forced)
