// A tour of al — every core feature in one file, and the canonical syntax
// reference (it is run and strict-checked by the test suite, so it can't drift).
// Runs eager and pure; `alda check` passes — every bound function annotates
// its params and its return type.

// ── values, arithmetic, ascription ───────────────────────────────────
// `=` binds a value; a trailing `: Type` ascribes it. `:` always means
// "has type", `=` always "has value".
answer = 42: Int
add = (a: Int, b: Int) -> (a + b): Int
total = add(6, 4)

// ── records: `=` fields, `.` projection ──────────────────────────────
point = (x = 3, y = 4)
dist_sq = point.x ^ 2 + point.y ^ 2

// ── the method pipe: `x.f(y)` is `f(x, y)`, reading left-to-right ─────
evens = range(1, 11).filter((n) -> n % 2 == 0).map((n) -> n * n)
evens_sum = evens.sum_list

// ── sums + match: a match is a product of handler arms, run by calling ─
// Comparison yields True/False tags, so a conditional is just a match.
area = (r: Circle -> 3 * r ^ 2, s: Square -> s ^ 2)
round_area = Circle(5).area
fact = (n: Int) -> (n > 1).(
  True  -> n * fact(n - 1),
  False -> 1
): Int
fact_5 = fact(5)

// ── if / else if / else, with `ret` for flat early-exit guards ────────
classify = (n: Int) -> {
  if n == 0 { ret "zero" }
  if n < 0  { ret "negative" }
  "positive"
}: Str
sign = classify(-7)

// `if` is an expression too — and `is` matches a sum, binding its payload.
checked = if Some(41) is Some(v) { v + 1 } else { 0 }

// ── generics: a lowercase type variable is a fresh, per-call slot ─────
// `id(5)` checks as Int, `id("hi")` as Str — resolved by local unification.
id = (x: a) -> x: a
echoed = id("al")

// ── traits = record dictionaries; a bound `& a: Ord` is implicit ──────
// `Ord` is the dictionary's *type*; `int_ord` an impl, registered by its
// trailing ascription. `min(3, 5)` resolves the impl by the type of 3, 5.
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
  thunk = [seed]() -> (seed * 2): Int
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
  echoed = echoed,
  add10 = add10,
  forced = forced
)
