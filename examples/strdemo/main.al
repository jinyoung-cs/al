greeting = "abc"
r = std.str.flip(greeting)
n = std.str.size("hello")
banner = std.str.rep("=", 5)
counted = std.list.count(std.math.even, [1, 2, 3, 4, 5, 6])
prod = std.list.product([1, 2, 3, 4])
pairs = std.list.zip([1, 2, 3], ["a", "b", "c"])
parsed = read("42") + 8
result = flip: r, size: n, banner: banner, evens: counted, product: prod, pairs: pairs, parsed: parsed
result
