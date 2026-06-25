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

// ── the method pipe: `x.f(y)` is `f(x, y)`, reading left-to-right ─────
evens = range(1, 11).filter((n) -> n % 2 == 0).map((n) -> n * n)
evens_sum = evens.sum_list

// ── sums + match: a match is a product of handler arms, run by calling ─
area = (r: Circle -> 3 * r ^ 2, s: Square -> s ^ 2)
round_area = Circle(5).area

// ── control flow is keywords: if / else if / else, an expression ──────
fact = (n: Int) -> if n > 1 { n * fact(n - 1) } else { 1 }: Int
fact_5 = fact(5)

// `ret` early-exits, flattening prevalidation guards (no nesting).
classify = (n: Int) -> {
  if n == 0 { ret "zero" }
  if n < 0  { ret "negative" }
  "positive"
}: Str
sign = classify(-7)

// `is` matches a sum and binds its payload.
checked = if Some(41) is Some(v) { v + 1 } else { 0 }

// ── try: unwrap a sum, or propagate its tail variant (Err/None) ───────
// `try x` yields x's payload when present; on the tail variant it early-exits
// the enclosing function with that variant — flat error handling, no nesting.
halve = (n: Int) -> (n % 2 == 0).(True -> Ok(n / 2), False -> Err("odd")): Result
quarter = (n: Int) -> {
  half = try halve(n)
  halve(half)
}: Result
quartered = quarter(20)

// ── generics: a lowercase type variable is a fresh, per-call slot ─────
// `id(5)` checks as Int, `id("hi")` as Str — resolved by local unification.
id = (x: a) -> x: a
echoed = id("al")

// ── traits = record dictionaries; a bound `& a: Ord` is implicit ──────
// `Ord` is the dictionary's *type*; `int_ord` is an impl, registered by its
// trailing ascription. `alda check` resolves the bound to this impl by the
// argument types; implicit dictionary threading at runtime is still to come,
// so this section type-checks rather than runs.
int_ord = (
  lt = (x: Int, y: Int) -> x < y: Bool,
  eq = (x: Int, y: Int) -> x == y: Bool
): Ord(Int)
min = (x: a, y: a) -> x.lt(y).(True -> x, False -> y): a & a: Ord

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
  echoed = echoed,
  add10 = add10,
  forced = forced
)
