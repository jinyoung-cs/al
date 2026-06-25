// std/core — the always-loaded core of the standard library, in al itself.
// Bound into the root scope before any program runs (no prelude declaration
// needed); std/math, std/list, std/str are opt-in via a project's prelude.
//
// Style: list functions take the collection first, so they read as methods via
// the `.` pipe — `xs.map(f)`, `xs.fold(0, add)`, `xs.empty`, `xs.first`.

// ── Bool ────────────────────────────────────────────────────────────
// True / False are nullary sum constructors produced by `== < >`.
Bool = True | False

not = (b: Bool) -> b.(True -> False, False -> True): Bool
and = (a: Bool, b: Bool) -> a.(True -> b, False -> False): Bool
or  = (a: Bool, b: Bool) -> a.(True -> True, False -> b): Bool

// `>=`, `<=`, `!=` derived from the primitive comparisons.
gte = (a: A, b: A) -> not(a < b): Bool
lte = (a: A, b: A) -> not(a > b): Bool
neq = (a: A, b: A) -> not(a == b): Bool

// ── conditionals = ordinary functions over a lazy block ──────────────
// A `{ }` block in argument position is a thunk (deferred, forced on call), so
// control flow needs no keyword: `if(cond, { body })` runs the block only when
// the condition holds, yielding its value — Unit otherwise. Arguments are one
// product `(cond, body)`, al's house style, not curried `if(cond)(body)`.
if     = (cond: Bool, body: Fn) -> cond.(True -> body(()), False -> Unit): A
unless = (cond: Bool, body: Fn) -> cond.(True -> Unit, False -> body(())): A

// ── Result / Option ──────────────────────────────────────────────────
// Sum types for fallible/optional values. `expr?` early-exits on the tail
// variant (Err / None) and unwraps otherwise.
Result = Ok | Err
Option = Some | None

// unwrap with a fallback.
or_else = (opt: Option, fallback: A) -> opt.(
  s: Some -> s,
  None    -> fallback
): A

// map over the success/present case.
map_ok = (res: Result, f: Fn) -> res.(
  v: Ok  -> Ok(f(v)),
  e: Err -> Err(e)
): Result

// ── List ────────────────────────────────────────────────────────────
map = (xs: List, f: Fn) -> xs.empty.(
  True  -> [],
  False -> prepend(f(xs.first), xs.rest.map(f))
): List

filter = (xs: List, pred: Fn) -> xs.empty.(
  True  -> [],
  False -> {
    kept = xs.rest.filter(pred)
    head = xs.first
    pred(head).(True -> prepend(head, kept), False -> kept)
  }
): List

fold = (xs: List, acc: A, f: Fn) -> xs.empty.(
  True  -> acc,
  False -> xs.rest.fold(f(acc, xs.first), f)
): A

reverse = (xs: List) -> xs.fold([], (acc, x) -> prepend(x, acc)): List

sum_list = (xs: List) -> xs.fold(0, (acc, x) -> acc + x): Int

length = (xs: List) -> xs.fold(0, (acc, x) -> acc + 1): Int

// range(a, b) -> [a, a+1, ..., b-1]
range = (a: Int, b: Int) -> (a < b).(
  True  -> prepend(a, range(a + 1, b)),
  False -> []
): List
