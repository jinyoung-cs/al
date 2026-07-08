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
// pipeline reads left-to-right; `.` is reserved for projection/match, so method-
// style chaining is always the pipe.
evens_sum = range(1, 11) |> filter((n) -> n % 2 == 0) |> map((n) -> n * n) |> sum_list

// ── sums + match: a sum is labeled variants; a match is a record of handler
// functions, eliminated by applying it to a sum value (`shape |> handlers`).
Shape = circle: Int | square: Int
area = (circle = r -> 3 * r ^ 2, square = s -> s ^ 2)
round_area = circle(5) |> area                          // pipe into the handlers

// ── control flow: total elimination `.()` is the only branching form ──
// There is no `if` keyword — a match on Bool IS the conditional. `Bool =
// true | false`, so `cond.(true = _ -> a, false = _ -> b)` is an if/else.
fact = (n: Int) -> (n > 1).(true = _ -> n * fact(n - 1), false = _ -> 1): Int
fact_5 = fact(5)

// multi-way branching is nested total elimination `.()` — a match on Bool.
// (Flat early-exit guards return with `.arm?` once types-as-values lands; until
// then, branches nest.)
classify = (n: Int) -> (n == 0).(
  true = _ -> "zero",
  false = _ -> (n < 0).(true = _ -> "negative", false = _ -> "positive")
): Str
sign = classify(-7)

// matching a sum and binding a variant's payload is the same `.()` — name the
// arm, its binder is the payload; a `_` arm covers the rest.
checked = some(41).(some = v -> v + 1, _ = _ -> 0)

// ── try: unwrap a sum, or propagate its tail variant (Err/None) ───────
// A typed payload (`ok: Int`) lets the checker know `try`'s result type. `try x`
// yields the head payload when present; on the tail variant it early-exits the
// enclosing function with that variant — flat error handling, no nesting.
Result = ok: Int | err: Str
halve = (n: Int) -> (n % 2 == 0).(true = _ -> ok(n / 2), false = _ -> err("odd")): Result
quarter = (n: Int) -> {
  half = try halve(n)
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
// `Ord` is the dictionary's *type*; `int_ord` is an impl, registered by its
// trailing ascription. `min(3, 5)` resolves that impl by the argument type and
// threads it in, so `x |> lt(y)` dispatches through the dictionary — it runs.
// (When `Ord` is a *declared* type the checker structurally verifies the impl
// against it; undeclared, it stays gradual. A declaration can't be a runtime
// statement until type expressions evaluate — the types-as-values keystone.)
int_ord = (
  lt = (x: Int, y: Int) -> x < y: Bool,
  eq = (x: Int, y: Int) -> x == y: Bool
): Ord(Int)
min = (x: A, y: A) -> (x |> lt(y)).(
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
