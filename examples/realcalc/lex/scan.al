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
symbol = (c) -> (c == "+").(
  True  -> Plus,
  False -> (c == "*").(
    True  -> Times,
    False -> (c == "(").(
      True  -> Open,
      False -> (c == ")").(
        True  -> Close,
        False -> ()
      )
    )
  )
)

// consume a run of digit chars from the front, returning (value, remaining).
take_number = (chars, acc) -> {
  chars.empty ? (value: acc, rest: chars)
  is_digit(chars.first).(
    True  -> chars.rest.take_number(acc * 10 + read(chars.first)),
    False -> (value: acc, rest: chars)
  )
}

// scan a char list into tokens.
scan_chars = (chars) -> {
  chars.empty ? []
  head = chars.first
  is_digit(head).(
    True -> {
      parsed = chars.take_number(0)
      prepend(Num(parsed.value), parsed.rest.scan_chars)
    },
    False -> (head == " ").(
      True  -> chars.rest.scan_chars,
      False -> prepend(symbol(head), chars.rest.scan_chars)
    )
  )
}

// public entry: string -> token list.
scan = (src) -> src.chars.scan_chars

Tok, is_digit, take_number, scan
