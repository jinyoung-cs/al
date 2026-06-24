// calc/eval — a stack-based RPN evaluator over a list of tokens.
// `token` is a sibling module; both resolve via the directory chain.

// fold each token onto a stack (a list, first = top).
// number → push it; operator → pop two, apply, push result.
step = (stack: List, tok: Token) -> tok.(
  n: Num -> prepend(n, stack),
  op -> {
    b = stack.first
    a = stack.rest.first
    below = stack.rest.rest
    prepend(token.apply(op, a, b), below)
  }
)

// evaluate a token list to a single number (top of the final stack).
run = (tokens: List) -> tokens.fold([], step).first

step, run
