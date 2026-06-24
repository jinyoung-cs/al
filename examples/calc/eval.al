// calc/eval — a stack-based RPN evaluator over a list of tokens.
// `token` resolves as a sibling module (same directory). `std` resolves from
// the project root. Both via the directory chain — no import statements.

// fold each token onto a stack (a list, first = top).
// number → push it; operator → pop two, apply, push result.
step = (stack, tok) -> tok.(
  n: Num -> prepend(n, stack),
  op -> {
    b = first(stack)
    a = first(rest(stack))
    rest = rest(rest(stack))
    prepend(token.apply(op, a, b), rest)
  })

// evaluate a token list to a single number (top of the final stack).
run = tokens -> first(fold(step, [], tokens))

step, run
