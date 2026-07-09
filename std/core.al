// std/core — the always-loaded core of the standard library, in al itself.
// Bound into the root scope before any program runs (no prelude declaration
// needed); std/math, std/list, std/str are opt-in via a project's prelude.
//
// Style: list functions take the collection first, so they read left-to-right
// through the pipe — `xs |> map(f)`, `xs |> fold(0, add)`, `xs |> empty`.

// ── Bool ────────────────────────────────────────────────────────────
// `true` / `false` are nullary sum variants produced by `== < >`.
Bool = true | false

not = (flag: Bool) -> flag |> (true = _ -> (false = ()), false = _ -> (true = ())): Bool
and = (a: Bool, b: Bool) -> a |> (true = _ -> b, false = _ -> (false = ())): Bool
or  = (a: Bool, b: Bool) -> a |> (true = _ -> (true = ()), false = _ -> b): Bool

// `>=`, `<=`, `!=` derived from the primitive comparisons.
gte = (x: A, y: A) -> not(x < y): Bool
lte = (x: A, y: A) -> not(x > y): Bool
neq = (x: A, y: A) -> not(x == y): Bool

// `unless(cond, { body })` runs the block only when the condition is false — an
// ordinary function over a lazy `{ }` block (deferred, forced on call). Control
// flow needs no keyword: branching is piping a value into a handler record
// (`cond |> (true = …, false = …)`), `unless` is a plain function. Arguments are
// one product `(cond, body)`, al's house style.
unless = (cond: Bool, body: Fn) -> cond |> (true = _ -> (), false = _ -> body(())): A

// ── Result / Option ──────────────────────────────────────────────────
// Sum types for fallible/optional values. `x.ok?` / `x.some?` keep the named
// arm's payload and early-exit the enclosing function with any other variant.
Result = ok: T | err: E
Option = some: T | none

// unwrap with a fallback.
or_else = (opt: Option, fallback: A) -> opt |> (
  some = v -> v,
  none = _ -> fallback
): A

// map over the success/present case.
map_ok = (res: Result, f: Fn) -> res |> (
  ok  = v -> (ok = f(v)),
  err = e -> (err = e)
): Result

// ── List ────────────────────────────────────────────────────────────
map = (xs: List, f: Fn) -> (xs |> empty) |> (
  true = _ -> [],
  false = _ -> prepend(f(xs |> first), xs |> rest |> map(f))
): List

filter = (xs: List, pred: Fn) -> (xs |> empty) |> (
  true = _ -> [],
  false = _ -> {
    kept = xs |> rest |> filter(pred)
    head = xs |> first
    pred(head) |> (true = _ -> prepend(head, kept), false = _ -> kept)
  }
): List

fold = (xs: List, acc: A, f: Fn) -> (xs |> empty) |> (
  true = _ -> acc,
  false = _ -> xs |> rest |> fold(f(acc, xs |> first), f)
): A

reverse = (xs: List) -> xs |> fold([], (acc, x) -> prepend(x, acc)): List

sum_list = (xs: List) -> xs |> fold(0, (acc, x) -> acc + x): Int

length = (xs: List) -> xs |> fold(0, (acc, x) -> acc + 1): Int

// range(a, b) -> [a, a+1, ..., b-1]
range = (a: Int, b: Int) -> (a < b) |> (
  true = _ -> prepend(a, range(a + 1, b)),
  false = _ -> []
): List
