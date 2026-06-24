// calc/token — the token type and helpers.
// A token is a number or one of four operators. Constructors carry payloads
// where useful (Num carries its value); operators are nullary tags.

Token = Num | Add | Sub | Mul | Div

// apply an operator token to two operands.
apply = (op: Token, a: Int, b: Int) -> op.(
  Add -> a + b,
  Sub -> a - b,
  Mul -> a * b,
  Div -> a / b
)

Token, apply
