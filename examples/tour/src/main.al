// A tour of al — every core feature in one file, and the canonical syntax
// reference (it is run and strict-checked by the test suite, so it can't drift).
// Runs eager and pure; `alda check` passes — every bound function annotates
// its params and its return type.

// ── values, arithmetic, ascription ───────────────────────────────────
// `=` binds a value; a trailing `: Type` ascribes it. `:` always means
// "has type", `=` always "has value" — the one law.
add = (a: Int, b: Int) -> a + b: Int
total = add(6, 4)

// ── records: `=` fields, `.` projection ──────────────────────────────
// A scalar pins its type the same way — the ascription trails the value.
point = (x = 3, y = 4)
dist_sq = point.x ^ 2 + point.y ^ 2: Int

// ── the pipe: `x |> f(y)` is `f(x, y)`, feeding the left value forward. A
// pipeline reads left-to-right; `.` is projection only (a record member, a module
// child), so method-style chaining and match are always the pipe.
evens_sum = range(1, 11) |> filter((n) -> n % 2 == 0) |> map((n) -> n * n) |> sum_list

// ── sums + match: a sum is labeled variants; a match is a record of handler
// functions, eliminated by applying it to a sum value (`shape |> handlers`).
Shape = circle: Int | square: Int
area = (circle = r -> 3 * r ^ 2, square = s -> s ^ 2)
round_area = (circle = 5) |> area                       // pipe into the handlers

// ── control flow: match is piping a value into a handler record ───────
// There is no `if` keyword — a match on Bool IS the conditional. `Bool =
// true | false`, so `cond |> (true = _ -> a, false = _ -> b)` is an if/else. A
// handler record is a function `Sum -> C` (the exponent law), so you apply it —
// `.()` is gone, match is ordinary application, spelled left-to-right with `|>`.
fact = (n: Int) -> (n > 1) |> (true = _ -> n * fact(n - 1), false = _ -> 1): Int
fact_5 = fact(5)

// multi-way branching nests the same match — a handler record on Bool.
// (Flat early-exit is `.arm?` propagation; multi-way value branches still nest.)
classify = (n: Int) -> (n == 0) |> (
  true = _ -> "zero",
  false = _ -> (n < 0) |> (true = _ -> "negative", false = _ -> "positive")
): Str
sign = classify(-7)

// matching a sum and binding a variant's payload is the same match — name the
// arm, its binder is the payload; a `_` arm covers the rest.
checked = (some = 41) |> (some = v -> v + 1, _ = _ -> 0)

// ── .arm?: keep a variant's payload, or propagate the rest ────────────
// `x.ok?` yields the `ok` payload when present; any other variant early-exits
// the enclosing function with that whole value — flat error handling, no
// nesting, reading the value's own label (no positional tail). A typed payload
// (`ok: Int`) lets the checker know the result type.
Result = ok: Int | err: Str
halve = (n: Int) -> (n % 2 == 0) |> (
  true = _ -> (ok = n / 2),
  false = _ -> (err = "odd")
): Result
quarter = (n: Int) -> {
  half = halve(n).ok?
  halve(half)
}: Result
quartered = quarter(20)

// ── floats + strings ──────────────────────────────────────────────────
// `3.14` is a float (digit-dot-digit); float arithmetic is its own numeric
// type, never mixed with Int. Strings have size/split/slice and friends.
circle_area = (r: Float) -> {
  3.0 * r * r
}: Float
unit_circle = circle_area(1.0)
words = "a,b,c" |> split(",")
initials = "hello" |> slice(0, 3)

// ── generics: a PascalCase type variable is a fresh, per-call slot ────
// `id(5)` checks as Int, `id("hi")` as Str — resolved by local unification.
id = (x: A) -> x: A
echoed = id("al")

// ── traits = record dictionaries; a bound `& A: Ord` is implicit ──────
// `Ord` is a declared record *type* (the dictionary's shape). It is an ordinary
// binding — a type expression is a value (full-B), so declaring it runs. The
// checker structurally verifies each impl against it: `int_ord` must have `Ord`'s
// shape with `A := Int`. `min(3, 5)` resolves that impl by the argument type and
// threads it in, so `x |> lt(y)` dispatches through the dictionary — it runs.
Ord = (lt: (A, A) -> Bool, eq: (A, A) -> Bool)
int_ord = (
  lt = (x: Int, y: Int) -> x < y: Bool,
  eq = (x: Int, y: Int) -> x == y: Bool
): Ord(Int)
min = (x: A, y: A) -> (x |> lt(y)) |> (
  true = _ -> x,
  false = _ -> y
): A & A: Ord
smaller = min(3, 5)

// ── capture groups: `[...]` lists what a closure closes over ──────────
// Explicit value capture; a thunk `[caps]() -> body` defers until forced.
adder = (base: Int) -> {
  step = [base](n: Int) -> base + n: Int
  step
}: (Int) -> Int
add10 = adder(10)(5)

twice = (seed: Int) -> {
  thunk = [seed]() -> seed * 2: Int
  thunk(())
}: Int
forced = twice(21)

// ── the file's value: a record of what we computed ───────────────────
(
  total = total,
  dist = dist_sq,
  evens = evens_sum,
  area = round_area,
  fact = fact_5,
  sign = sign,
  checked = checked,
  quartered = quartered,
  smaller = smaller,
  circle = unit_circle,
  words = words,
  initials = initials,
  echoed = echoed,
  add10 = add10,
  forced = forced
)
