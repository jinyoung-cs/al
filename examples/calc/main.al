// calc/main — entry point. Evaluates a few RPN expressions.
// `eval` and `token` are sibling modules; `std` is at the project root.

// (3 4 +) 5 *   ==  (3 + 4) * 5  ==  35
expr1 = [Num(3), Num(4), Add, Num(5), Mul]

// 10 2 / 3 -    ==  (10 / 2) - 3  ==  2
expr2 = [Num(10), Num(2), Div, Num(3), Sub]

// 2 8 * 6 +     ==  (2 * 8) + 6  ==  22, then max against 20
expr3 = [Num(2), Num(8), Mul, Num(6), Add]

r1 = eval.run(expr1)
r2 = eval.run(expr2)
r3 = std.math.max(20)(eval.run(expr3))

result = e1: r1, e2: r2, e3_max20: r3
result
