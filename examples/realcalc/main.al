// realcalc — a string arithmetic calculator across folders.
// lex/ scans a string to tokens; parse/ evaluates with precedence.

calc = (src: Str) -> parse.expr.eval(lex.scan.scan(src)): Int

(
  a = calc("12 + 3 * 4"),       // 12 + 12  = 24
  b = calc("(12 + 3) * 4"),     // 15 * 4   = 60
  c = calc("2 * 3 * 4 + 1"),    // 24 + 1   = 25
  d = calc("100")               // 100
)
