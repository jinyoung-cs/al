// std/str — string helpers over the native chars/join/read builtins.
// Pipe-style: `s |> size`, `s |> flip`, `s |> rep(3)`.

// length in characters (`length` is the list-length in std/core).
size = (s: Str) -> s |> chars |> length: Int

// reverse a string by reversing its characters and rejoining.
flip = (s: Str) -> s |> chars |> reverse |> join: Str

// repeat a string n times.
rep = (s: Str, n: Int) -> (n == 0) |> (
  true  = _ -> "",
  false = _ -> s + (s |> rep(n - 1))
): Str

// is the string empty?
blank = (s: Str) -> (s |> size) == 0: Bool

// split a string into its lines (on newline) — pairs with the `read_file`
// builtin for line-oriented file processing.
lines = (s: Str) -> s |> split("\n"): List

// the first n characters of a string.
take = (s: Str, n: Int) -> s |> slice(0, n): Str

size, flip, rep, blank, lines, take
