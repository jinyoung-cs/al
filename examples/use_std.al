math = import "../std/math.al"
list = import "../std/list.al"

g = math.gcd(48)(36)
m = math.max(3)(9)
p = math.pow(2)(10)
firsts = list.take(3)([10, 20, 30, 40, 50])
rest = list.drop(2)([10, 20, 30, 40, 50])
has_even = list.any(math.even)([1, 3, 5, 6])

result = gcd: g, max: m, pow: p, take: firsts, drop: rest, any_even: has_even
result
