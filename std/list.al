// std/list — list helpers building on the prelude (map/filter/fold/range).

// `for` as a FUNCTION, not a loop: apply body to each element for its effect,
// return Unit. The functional shape of "for x in xs: body".
for = xs -> body -> (empty xs).(
  True -> (),
  False -> {
    body(head xs)
    for(tail xs)(body)
  })

each = for      // alias

// take / drop the first n elements.
take = n: Int -> xs -> (n == 0).(
  True -> [],
  False -> (empty xs).(
    True -> [],
    False -> cons(head xs, take(n - 1)(tail xs))))

drop = n: Int -> xs -> (n == 0).(
  True -> xs,
  False -> (empty xs).(
    True -> [],
    False -> drop(n - 1)(tail xs)))

// last element, and a Bool membership test.
last = xs -> (empty (tail xs)).(
  True -> head xs,
  False -> last(tail xs))

any = pred -> xs -> (empty xs).(
  True -> False,
  False -> (pred (head xs)).(
    True -> True,
    False -> any(pred)(tail xs)))

all = pred -> xs -> (empty xs).(
  True -> True,
  False -> (pred (head xs)).(
    True -> all(pred)(tail xs),
    False -> False))

for, each, take, drop, last, any, all
