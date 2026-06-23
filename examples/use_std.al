// Ambient resolution: std is a sibling directory of seed.al, so `std.math`
// and `std.list` resolve through the filesystem with no import statement.

g = std.math.gcd(48)(36)
m = std.math.max(3)(9)
p = std.math.pow(2)(10)
firsts = std.list.take(3)([10, 20, 30, 40, 50])
rest = std.list.drop(2)([10, 20, 30, 40, 50])
has_even = std.list.any(std.math.even)([1, 3, 5, 6])

result = gcd: g, max: m, pow: p, take: firsts, drop: rest, any_even: has_even
result
