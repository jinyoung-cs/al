// std/str — string helpers over the native chars/join/int builtins.

// length in characters.
size = s -> len(chars(s))

// reverse a string by reversing its characters and rejoining.
flip = s -> join(reverse(chars(s)))

// repeat a string n times.
rep = s -> n: Int -> (n == 0).(
  True -> "",
  False -> s + rep(s)(n - 1))

// is the string empty?
blank = s -> size(s) == 0

size, flip, rep, blank
