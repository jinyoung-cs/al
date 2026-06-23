// calc/token — the token type and helpers.
// A token is a number or one of four operators. Constructors carry payloads
// where useful (Num carries its value); operators are nullary tags.

Token = Num | Add | Sub | Mul | Div

// apply an operator token to two operands.
apply = op -> a -> b -> op.(
  Add -> a + b,
  Sub -> a - b,
  Mul -> a * b,
  Div -> a / b)

Token, apply
