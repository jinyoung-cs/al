// Typeclasses ("traits") in al, today, with no dedicated language feature.
// A trait is a RECORD OF FUNCTIONS — a dictionary. An impl is a value of that
// record for one type. A generic function takes the dictionary as an argument.
// This is exactly what Rust traits / Haskell typeclasses desugar to: explicit
// dictionary passing.

// ── trait Show: value -> Str ─────────────────────────────────────────
// One impl per type — each a record holding the operation.
int_show  = (show: (n) -> "Int(" + show(n) + ")")
bool_show = (show: (b) -> b.(True -> "yes", False -> "no"))

// generic over a Show dictionary: pass the dict, then the value.
display = (dict: Record, x: A) -> dict.show(x)

// ── trait Ord: compare two values ────────────────────────────────────
int_ord = (
  lt: (a, b) -> a < b,
  eq: (a, b) -> a == b
)

// generic min over any Ord dictionary.
min_by = (ord: Record, a: A, b: A) -> ord.lt(a, b).(True -> a, False -> b)

// ── use them ─────────────────────────────────────────────────────────
shown_int  = display(int_show, 42)
shown_bool = display(bool_show, 1 < 2)
smaller    = min_by(int_ord, 9, 4)

result = shown_int: shown_int, shown_bool: shown_bool, smaller: smaller
result
