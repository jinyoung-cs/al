// parse/expr — evaluate a token list with precedence (+ lower than *).
// A hand-written recursive evaluator over `lex.scan`'s tokens. Returns
// (value, rest): the parsed value and the leftover tokens.
//
// Grammar:  expr   = term (Plus term)*
//           term   = factor (Times factor)*
//           factor = Num | Open expr Close

// a factor: a number, or a parenthesized expression.
factor = (toks: List) -> toks.first.(
  n: Num -> (value = n, rest = toks.rest),
  Open   -> {
    inner = toks.rest.expr
    // inner.rest should start with Close; drop it.
    (value = inner.value, rest = inner.rest.rest)
  }
)

// a term: factors joined by `*`.
term = (toks: List) -> {
  left = toks.factor
  more_term(left.value, left.rest)
}

more_term = (acc: Int, toks: List) -> {
  toks.empty ? (value = acc, rest = toks)
  toks.first.(
    Times -> {
      right = toks.rest.factor
      more_term(acc * right.value, right.rest)
    },
    other -> (value = acc, rest = toks)
  )
}

// an expr: terms joined by `+`.
expr = (toks: List) -> {
  left = toks.term
  more_expr(left.value, left.rest)
}

more_expr = (acc: Int, toks: List) -> {
  toks.empty ? (value = acc, rest = toks)
  toks.first.(
    Plus -> {
      right = toks.rest.term
      more_expr(acc + right.value, right.rest)
    },
    other -> (value = acc, rest = toks)
  )
}

// public entry: token list -> value.
eval = (toks: List) -> toks.expr.value

factor, term, more_term, expr, more_expr, eval
