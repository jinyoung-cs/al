// String + list helpers, method-style via the `.` pipe.

flipped = std.str.flip("abc")
size = std.str.size("hello")
banner = std.str.rep("=", 5)
evens = std.list.count([1, 2, 3, 4, 5, 6], std.math.even)
prod = std.list.product([1, 2, 3, 4])
pairs = std.list.zip([1, 2, 3], ["a", "b", "c"])
parsed = read("42") + 8

(
  flip: flipped,
  size: size,
  banner: banner,
  evens: evens,
  product: prod,
  pairs: pairs,
  parsed: parsed
)
