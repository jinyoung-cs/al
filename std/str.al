// std/str — string helpers over the native chars/join/read builtins.
// Method-style: `s.size`, `s.flip`, `s.rep(3)`.

// length in characters.
size = (s) -> s.chars.len

// reverse a string by reversing its characters and rejoining.
flip = (s) -> s.chars.reverse.join

// repeat a string n times.
rep = (s, n: Int) -> (n == 0).(
  True  -> "",
  False -> s + s.rep(n - 1)
)

// is the string empty?
blank = (s) -> s.size == 0

size, flip, rep, blank
