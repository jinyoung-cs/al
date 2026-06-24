// lex/scan — turn a source string into a list of tokens.
// Tokens: Num(int) | Plus | Times | Open | Close.
// Whitespace is skipped. A digit run becomes one Num.

Tok = Num | Plus | Times | Open | Close

// is a single-char string a digit? `read` yields Unit on a non-number.
is_digit = (c) -> read(c).(
  n: Int -> True,
  Unit   -> False
)

// classify a non-digit single char into its token (or Unit to skip).
symbol = (c) -> {
  (c == "+") ? Plus
  (c == "*") ? Times
  (c == "(") ? Open
  (c == ")") ? Close
  ()
}

// consume a run of digit chars from the front, returning (value, remaining).
take_number = (chars, acc) -> {
  chars.empty ? (value: acc, rest: chars)
  not(is_digit(chars.first)) ? (value: acc, rest: chars)
  chars.rest.take_number(acc * 10 + read(chars.first))
}

// scan a char list into tokens.
scan_chars = (chars) -> {
  chars.empty ? []
  head = chars.first
  (head == " ") ? chars.rest.scan_chars
  is_digit(head) ? {
    parsed = chars.take_number(0)
    prepend(Num(parsed.value), parsed.rest.scan_chars)
  }
  prepend(symbol(head), chars.rest.scan_chars)
}

// public entry: string -> token list.
scan = (src) -> src.chars.scan_chars

Tok, is_digit, take_number, scan
