// FizzBuzz in al. The `cond ? value` guard flattens what would otherwise be a
// nested match pyramid: each guard early-exits the function when it matches.

divisible = (n: Int, d: Int) -> n % d == 0

fizzbuzz = (n: Int) -> {
  divisible(n, 15) ? "FizzBuzz"
  divisible(n, 3)  ? "Fizz"
  divisible(n, 5)  ? "Buzz"
  show(n)
}

range(1, 16).map(fizzbuzz)
