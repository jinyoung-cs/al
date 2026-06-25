// std/list — list helpers. Collection-first args so they read as methods:
// `xs.take(3)`, `xs.any(pred)`, `xs.zip(ys)`.

// `for` applies body to each element for its effect, returns Unit — the
// functional shape of "for x in xs: body".
for = (xs: List, body: Fn) -> xs.empty.(
  True  -> (),
  False -> {
    body(xs.first)
    xs.rest.for(body)
  }
): Unit

each = for      // alias

// take / drop the first n elements.
take = (xs: List, n: Int) -> (n == 0).(
  True  -> [],
  False -> xs.empty.(
    True  -> [],
    False -> prepend(xs.first, xs.rest.take(n - 1))
  )
): List

drop = (xs: List, n: Int) -> (n == 0).(
  True  -> xs,
  False -> xs.empty.(
    True  -> [],
    False -> xs.rest.drop(n - 1)
  )
): List

// last element.
last = (xs: List) -> xs.rest.empty.(
  True  -> xs.first,
  False -> xs.rest.last
): A

any = (xs: List, pred: Fn) -> {
  if xs.empty { ret False }
  if pred(xs.first) { ret True }
  xs.rest.any(pred)
}: Bool

all = (xs: List, pred: Fn) -> {
  if xs.empty { ret True }
  if not(pred(xs.first)) { ret False }
  xs.rest.all(pred)
}: Bool

// count elements satisfying a predicate.
count = (xs: List, pred: Fn) -> xs.fold(0, (acc, x) -> pred(x).(
  True  -> acc + 1,
  False -> acc
)): Int

// numeric sum / product via fold.
total = (xs: List) -> xs.fold(0, (acc, x) -> acc + x): Int
product = (xs: List) -> xs.fold(1, (acc, x) -> acc * x): Int

// zip two lists into a list of pair records, truncating to the shorter.
zip = (xs: List, ys: List) -> xs.empty.(
  True  -> [],
  False -> ys.empty.(
    True  -> [],
    False -> prepend((a = xs.first, b = ys.first), xs.rest.zip(ys.rest))
  )
): List

for, each, take, drop, last, any, all, count, total, product, zip
