// std/core — the always-loaded core of the standard library, in al itself.
// Bound into the root scope before any program runs (no prelude declaration
// needed); std/math, std/list, std/str are opt-in via a project's prelude.
//
// Style: list functions take the collection first, so they read as methods via
// the `.` pipe — `xs.map(f)`, `xs.fold(0, add)`, `xs.empty`, `xs.first`.

// ── Bool ────────────────────────────────────────────────────────────
// `true` / `false` are nullary sum variants produced by `== < >`. A match is a
// record of handlers, each a function of the variant's payload (Unit here).
Bool = true | false

not = (flag: Bool) -> flag.(true = _ -> false, false = _ -> true): Bool
and = (a: Bool, b: Bool) -> a.(true = _ -> b, false = _ -> false): Bool
or  = (a: Bool, b: Bool) -> a.(true = _ -> true, false = _ -> b): Bool

// `>=`, `<=`, `!=` derived from the primitive comparisons.
gte = (x: a, y: a) -> not(x < y): Bool
lte = (x: a, y: a) -> not(x > y): Bool
neq = (x: a, y: a) -> not(x == y): Bool

// `unless(cond, { body })` runs the block only when the condition is false — an
// ordinary function over a lazy `{ }` block (deferred, forced on call). `if` is
// a keyword; `unless` stays a function, showing control flow needs no special
// form. Arguments are one product `(cond, body)`, al's house style.
unless = (cond: Bool, body: Fn) -> cond.(true = _ -> (), false = _ -> body(())): a

// ── Result / Option ──────────────────────────────────────────────────
// Sum types for fallible/optional values. `try expr` early-exits on the tail
// variant (err / none) and unwraps the head otherwise.
Result = ok: t | err: e
Option = some: t | none

// unwrap with a fallback.
or_else = (opt: Option, fallback: a) -> opt.(
  some = v -> v,
  none = _ -> fallback
): a

// map over the success/present case.
map_ok = (res: Result, f: Fn) -> res.(
  ok  = v -> ok(f(v)),
  err = e -> err(e)
): Result

// ── List ────────────────────────────────────────────────────────────
map = (xs: List, f: Fn) -> xs.empty.(
  true  = _ -> [],
  false = _ -> prepend(f(xs.first), xs.rest.map(f))
): List

filter = (xs: List, pred: Fn) -> xs.empty.(
  true  = _ -> [],
  false = _ -> {
    kept = xs.rest.filter(pred)
    head = xs.first
    pred(head).(true = _ -> prepend(head, kept), false = _ -> kept)
  }
): List

fold = (xs: List, acc: a, f: Fn) -> xs.empty.(
  true  = _ -> acc,
  false = _ -> xs.rest.fold(f(acc, xs.first), f)
): a

reverse = (xs: List) -> xs.fold([], (acc, x) -> prepend(x, acc)): List

sum_list = (xs: List) -> xs.fold(0, (acc, x) -> acc + x): Int

length = (xs: List) -> xs.fold(0, (acc, x) -> acc + 1): Int

// range(a, b) -> [a, a+1, ..., b-1]
range = (a: Int, b: Int) -> (a < b).(
  true  = _ -> prepend(a, range(a + 1, b)),
  false = _ -> []
): List
