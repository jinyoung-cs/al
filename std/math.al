// std/math — arithmetic helpers. A module is just a record of bindings.

abs = (n: Int) -> (n < 0).(True -> -n, False -> n): Int

max = (a: Int, b: Int) -> (a > b).(True -> a, False -> b): Int
min = (a: Int, b: Int) -> (a < b).(True -> a, False -> b): Int

// gcd via Euclid; `%` is euclidean remainder.
gcd = (a: Int, b: Int) -> (b == 0).(
  True  -> a,
  False -> gcd(b, a % b)
): Int

// integer power, fast enough for small exponents.
pow = (base: Int, exp: Int) -> (exp == 0).(
  True  -> 1,
  False -> base * pow(base, exp - 1)
): Int

even = (n: Int) -> {
  n % 2 == 0
}: Bool
odd  = (n: Int) -> {
  std.not(n.even)
}: Bool

// public surface (field shorthand)
abs, max, min, gcd, pow, even, odd
