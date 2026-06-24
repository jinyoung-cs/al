// Ambient resolution: std is a sibling of .seed.al, so `std.math`/`std.list`
// resolve through the filesystem with no import. Method-style via the `.` pipe.

nums = [10, 20, 30, 40, 50]

g = std.math.gcd(48, 36)
m = std.math.max(3, 9)
p = std.math.pow(2, 10)
firsts = std.list.take(nums, 3)
dropped = std.list.drop(nums, 2)
has_even = std.list.any([1, 3, 5, 6], std.math.even)

(gcd: g, max: m, pow: p, take: firsts, drop: dropped, any_even: has_even)
