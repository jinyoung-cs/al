// std/list — list helpers building on the prelude (map/filter/fold/range).

// `for` as a FUNCTION, not a loop: apply body to each element for its effect,
// return Unit. The functional shape of "for x in xs: body".
for = (xs, body) -> empty(xs).(
  True -> (),
  False -> {
    body(first(xs))
    for(rest(xs), body)
  })

each = for      // alias

// take / drop the first n elements.
take = (n: Int, xs) -> (n == 0).(
  True -> [],
  False -> empty(xs).(
    True -> [],
    False -> prepend(first(xs), take(n - 1, rest(xs)))))

drop = (n: Int, xs) -> (n == 0).(
  True -> xs,
  False -> empty(xs).(
    True -> [],
    False -> drop(n - 1, rest(xs))))

// last element, and a Bool membership test.
last = xs -> empty(rest(xs)).(
  True -> first(xs),
  False -> last(rest(xs)))

any = (pred, xs) -> empty(xs).(
  True -> False,
  False -> pred(first(xs)).(
    True -> True,
    False -> any(pred, rest(xs))))

all = (pred, xs) -> empty(xs).(
  True -> True,
  False -> pred(first(xs)).(
    True -> all(pred, rest(xs)),
    False -> False))

// count elements satisfying a predicate.
count = (pred, xs) -> fold((acc, x) -> pred(x).(
  True -> acc + 1,
  False -> acc), 0, xs)

// numeric sum / product via fold.
total = xs -> fold((acc, x) -> acc + x, 0, xs)
product = xs -> fold((acc, x) -> acc * x, 1, xs)

// zip two lists into a list of pair records, truncating to the shorter.
zip = (xs, ys) -> empty(xs).(
  True -> [],
  False -> empty(ys).(
    True -> [],
    False -> prepend((a: first(xs), b: first(ys)), zip(rest(xs), rest(ys)))))

for, each, take, drop, last, any, all, count, total, product, zip
