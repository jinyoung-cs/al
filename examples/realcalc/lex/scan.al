// lex/scan — turn a source string into a list of tokens.
// Tokens: Num(int) | Plus | Times | Open | Close.
// Whitespace is skipped. A digit run becomes one Num.

Tok = Num | Plus | Times | Open | Close

// is a single-char string a digit? `read` yields Unit on a non-number.
is_digit = (c: Str) -> read(c).(
  n: Int -> True,
  Unit   -> False
): Bool

// classify a non-digit single char into its token (or Unit to skip).
symbol = (c: Str) -> c.(
  "+" -> Plus,
  "*" -> Times,
  "(" -> Open,
  ")" -> Close,
  _   -> ()
): A

// consume a run of digit chars from the front, returning (value, remaining).
take_number = (chars: List, acc: Int) -> {
  if chars.empty { ret (value = acc, rest = chars) }
  if not(is_digit(chars.first)) { ret (value = acc, rest = chars) }
  chars.rest.take_number(acc * 10 + read(chars.first))
}: (value: Int, rest: List)

// scan a char list into tokens.
scan_chars = (chars: List) -> {
  if chars.empty { ret [] }
  head = chars.first
  if head == " " { ret chars.rest.scan_chars }
  if is_digit(head) {
    parsed = chars.take_number(0)
    ret prepend(Num(parsed.value), parsed.rest.scan_chars)
  }
  prepend(symbol(head), chars.rest.scan_chars)
}: List

// public entry: string -> token list.
scan = (src: Str) -> src.chars.scan_chars: List

Tok, is_digit, take_number, scan
