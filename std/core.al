// std/core — the always-loaded core of the standard library, in al itself.
// Bound into the root scope before any program runs (no prelude declaration
// needed); std/math, std/list, std/str are opt-in via a project's prelude.
//
// Style: list functions take the collection first, so they read as methods via
// the `.` pipe — `xs.map(f)`, `xs.fold(0, add)`, `xs.empty`, `xs.first`.

// ── Bool ────────────────────────────────────────────────────────────
// True / False are nullary sum constructors produced by `== < >`.
Bool = True | False

not = (b) -> b.(True -> False, False -> True)
and = (a, b) -> a.(True -> b, False -> False)
or  = (a, b) -> a.(True -> True, False -> b)

// `>=`, `<=`, `!=` derived from the primitive comparisons.
gte = (a, b) -> not(a < b)
lte = (a, b) -> not(a > b)
neq = (a, b) -> not(a == b)

// ── Result / Option ──────────────────────────────────────────────────
// Sum types for fallible/optional values. `expr?` early-exits on the tail
// variant (Err / None) and unwraps otherwise.
Result = Ok | Err
Option = Some | None

// unwrap with a fallback.
or_else = (opt, fallback) -> opt.(
  s: Some -> s,
  None    -> fallback
)

// map over the success/present case.
map_ok = (res, f) -> res.(
  v: Ok  -> Ok(f(v)),
  e: Err -> Err(e)
)

// ── List ────────────────────────────────────────────────────────────
map = (xs, f) -> xs.empty.(
  True  -> [],
  False -> prepend(f(xs.first), xs.rest.map(f))
)

filter = (xs, pred) -> xs.empty.(
  True  -> [],
  False -> {
    kept = xs.rest.filter(pred)
    head = xs.first
    pred(head).(True -> prepend(head, kept), False -> kept)
  }
)

fold = (xs, acc, f) -> xs.empty.(
  True  -> acc,
  False -> xs.rest.fold(f(acc, xs.first), f)
)

reverse = (xs) -> xs.fold([], (acc, x) -> prepend(x, acc))

sum_list = (xs) -> xs.fold(0, (acc, x) -> acc + x)

length = (xs) -> xs.fold(0, (acc, x) -> acc + 1)

// range(a, b) -> [a, a+1, ..., b-1]
range = (a, b) -> (a < b).(
  True  -> prepend(a, range(a + 1, b)),
  False -> []
)
