// std/core — the always-loaded core of the standard library, in al itself.
// Bound into the root scope before any program runs (no prelude declaration
// needed); std/math, std/list, std/str are opt-in via a project's prelude.
//
// Style: list functions take the collection first, so they read left-to-right
// through the pipe — `xs |> map(f)`, `xs |> fold(0, add)`, `xs |> empty`.

// ── Bool ────────────────────────────────────────────────────────────
// `true` / `false` are nullary sum variants produced by `== < >`.
Bool = true | false

not = (flag: Bool) -> if flag { false } else { true }: Bool
and = (a: Bool, b: Bool) -> if a { b } else { false }: Bool
or  = (a: Bool, b: Bool) -> if a { true } else { b }: Bool

// `>=`, `<=`, `!=` derived from the primitive comparisons.
gte = (x: A, y: A) -> not(x < y): Bool
lte = (x: A, y: A) -> not(x > y): Bool
neq = (x: A, y: A) -> not(x == y): Bool

// `unless(cond, { body })` runs the block only when the condition is false — an
// ordinary function over a lazy `{ }` block (deferred, forced on call). `if` is
// a keyword; `unless` stays a function, showing control flow needs no special
// form. Arguments are one product `(cond, body)`, al's house style.
unless = (cond: Bool, body: Fn) -> cond.(true = _ -> (), false = _ -> body(())): A

// ── Result / Option ──────────────────────────────────────────────────
// Sum types for fallible/optional values. `try expr` early-exits on the tail
// variant (err / none) and unwraps the head otherwise.
Result = ok: T | err: E
Option = some: T | none

// unwrap with a fallback.
or_else = (opt: Option, fallback: A) -> opt.(
  some = v -> v,
  none = _ -> fallback
): A

// map over the success/present case.
map_ok = (res: Result, f: Fn) -> res.(
  ok  = v -> ok(f(v)),
  err = e -> err(e)
): Result

// ── List ────────────────────────────────────────────────────────────
map = (xs: List, f: Fn) -> if xs |> empty {
  []
} else {
  prepend(f(xs |> first), xs |> rest |> map(f))
}: List

filter = (xs: List, pred: Fn) -> if xs |> empty {
  []
} else {
  kept = xs |> rest |> filter(pred)
  head = xs |> first
  if pred(head) { prepend(head, kept) } else { kept }
}: List

fold = (xs: List, acc: A, f: Fn) -> if xs |> empty {
  acc
} else {
  xs |> rest |> fold(f(acc, xs |> first), f)
}: A

reverse = (xs: List) -> xs |> fold([], (acc, x) -> prepend(x, acc)): List

sum_list = (xs: List) -> xs |> fold(0, (acc, x) -> acc + x): Int

length = (xs: List) -> xs |> fold(0, (acc, x) -> acc + 1): Int

// range(a, b) -> [a, a+1, ..., b-1]
range = (a: Int, b: Int) -> if a < b {
  prepend(a, range(a + 1, b))
} else {
  []
}: List
