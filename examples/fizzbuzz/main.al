// FizzBuzz in al. Demonstrates: prelude (range/map), nested match on
// derived Bools, string concatenation, and printing a list of results.

divisible = (n, d) -> n % d == 0

fizzbuzz = n -> divisible(n, 15).(
  True -> "FizzBuzz",
  False -> divisible(n, 3).(
    True -> "Fizz",
    False -> divisible(n, 5).(
      True -> "Buzz",
      False -> show(n))))

map(fizzbuzz, range(1, 16))
