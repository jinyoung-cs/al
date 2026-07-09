// std/math — arithmetic helpers. A module is just a record of bindings.

abs = (n: Int) -> (n < 0) |> (true = _ -> -n, false = _ -> n): Int

max = (a: Int, b: Int) -> (a > b) |> (true = _ -> a, false = _ -> b): Int
min = (a: Int, b: Int) -> (a < b) |> (true = _ -> a, false = _ -> b): Int

// gcd via Euclid; `%` is euclidean remainder.
gcd = (a: Int, b: Int) -> (b == 0) |> (
  true  = _ -> a,
  false = _ -> gcd(b, a % b)
): Int

// integer power, fast enough for small exponents.
pow = (base: Int, exp: Int) -> (exp == 0) |> (
  true  = _ -> 1,
  false = _ -> base * pow(base, exp - 1)
): Int

even = (n: Int) -> n % 2 == 0: Bool
odd  = (n: Int) -> not(n |> even): Bool

// public surface (field shorthand)
abs, max, min, gcd, pow, even, odd
