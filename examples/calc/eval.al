// calc/eval — a stack-based RPN evaluator over a list of tokens.
// `token` resolves as a sibling module (same directory). `std` resolves from
// the project root. Both via the directory chain — no import statements.

// fold each token onto a stack (a list, head = top).
// number → push it; operator → pop two, apply, push result.
step = (stack, tok) -> tok.(
  n: Num -> cons(n, stack),
  op -> {
    b = head(stack)
    a = head(tail(stack))
    rest = tail(tail(stack))
    cons(token.apply(op, a, b), rest)
  })

// evaluate a token list to a single number (top of the final stack).
run = tokens -> head(fold(step, [], tokens))

step, run
