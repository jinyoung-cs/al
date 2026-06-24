// std/str — string helpers over the native chars/join/read builtins.
// Method-style: `s.size`, `s.flip`, `s.rep(3)`.

// length in characters.
size = (s: Str) -> s.chars.len: Int

// reverse a string by reversing its characters and rejoining.
flip = (s: Str) -> s.chars.reverse.join: Str

// repeat a string n times.
rep = (s: Str, n: Int) -> (n == 0).(
  True  -> "",
  False -> s + s.rep(n - 1)
): Str

// is the string empty?
blank = (s: Str) -> s.size == 0: Bool

size, flip, rep, blank
