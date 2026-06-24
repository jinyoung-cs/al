// std/core — the always-loaded core of the standard library, in al itself.
// Bound into the root scope before any program runs (no prelude declaration
// needed); std/math, std/list, std/str are opt-in via a project's prelude.

// ── Bool ────────────────────────────────────────────────────────────
// True / False are nullary sum constructors produced by `== < >`.
Bool = True | False

not = b -> b.(True -> False, False -> True)
and = (a, b) -> a.(True -> b, False -> False)
or  = (a, b) -> a.(True -> True, False -> b)

// `>=`, `<=`, `!=` derived from the primitive comparisons.
gte = (a, b) -> not(a < b)
lte = (a, b) -> not(a > b)
neq = (a, b) -> not(a == b)

// ── Result / Option ──────────────────────────────────────────────────
// Sum types for fallible/optional values. `expr?` unwraps Ok/Some or
// short-circuits the enclosing function with Err/None.
Result = Ok | Err
Option = Some | None

// unwrap with a fallback.
or_else = (opt, fallback) -> opt.(
  s: Some -> s,
  None -> fallback)

// map over the success/present case.
map_ok = (f, res) -> res.(
  v: Ok -> Ok(f(v)),
  e: Err -> Err(e))

// ── List ────────────────────────────────────────────────────────────
map = (f, xs) -> empty(xs).(
  True -> [],
  False -> prepend(f(first(xs)), map(f, rest(xs))))

filter = (pred, xs) -> empty(xs).(
  True -> [],
  False -> {
    rest = filter(pred, rest(xs))
    keep = first(xs)
    pred(keep).(True -> prepend(keep, rest), False -> rest)
  })

fold = (f, acc, xs) -> empty(xs).(
  True -> acc,
  False -> fold(f, f(acc, first(xs)), rest(xs)))

reverse = xs -> fold((acc, x) -> prepend(x, acc), [], xs)

sum_list = xs -> fold((acc, x) -> acc + x, 0, xs)

length = xs -> fold((acc, x) -> acc + 1, 0, xs)

// range(a, b) -> [a, a+1, ..., b-1]
range = (a, b) -> (a < b).(
  True -> prepend(a, range(a + 1, b)),
  False -> [])
