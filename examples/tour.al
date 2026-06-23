// arithmetic
add = a -> b -> a + b
sum = add 3 4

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

// block scope
scoped = { tmp = sum * 2; tmp + 1 }

result = x = sum, dist_sq = dist_sq, piped = piped, circle = circle_area, square = square_area, scoped = scoped
result
