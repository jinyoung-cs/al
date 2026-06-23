// arithmetic
add = a -> b -> a + b
sum = add 6 4

// records + projection
point = x = 3, y = 4
dist_sq = point.x ^ 2 + point.y ^ 2

// reverse-apply pipe
inc = n -> n + 1
piped = 10.inc.inc

// sums + match (a product of handler arms, eliminated by calling)
area = r: Circle -> 3 * r ^ 2, s: Square -> s ^ 2
circle_area = (Circle 5).area
square_area = (Square 4).area

// comparison yields True/False tags — conditionals are just match
fact = n -> (n < 1).(t: True -> 1, f: False -> n * fact (n - 1))
fact_5 = fact 5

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

  label = total = base, scaled = scaled
  label
}

result = sum = sum, dist = dist_sq, piped = piped, fact = fact_5, stats = stats, report = report
result
