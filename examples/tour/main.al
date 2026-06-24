// arithmetic
add = (a: Int, b: Int) -> a + b: Int
sum = add(6, 4)

// records + projection
point = (x = 3, y = 4)
dist_sq = point.x ^ 2 + point.y ^ 2

// reverse-apply pipe
inc = (n: Int) -> n + 1: Int
piped = 10.inc.inc

// sums + match (a product of handler arms, eliminated by calling)
area = (r: Circle -> 3 * r ^ 2, s: Square -> s ^ 2)
circle_area = Circle(5).area
square_area = Square(4).area

// comparison yields True/False tags — conditionals are just match
fact = (n: Int) -> (n > 1).(
  True  -> n * fact(n - 1),
  False -> 1
): Int
fact_5 = fact(5)

// multi-line expression block — statements separated by newlines,
// last expression is the block's value
stats = {
  doubled = sum * 2
  shifted = doubled + dist_sq
  halved = shifted / 2
  halved
}

// blocks nest and close over the enclosing scope
report = {
  base = circle_area + square_area

  scaled = {
    factor = 3
    base * factor
  }

  (total = base, scaled = scaled)
}

(
  sum = sum,
  dist = dist_sq,
  piped = piped,
  fact = fact_5,
  stats = stats,
  report = report
)
