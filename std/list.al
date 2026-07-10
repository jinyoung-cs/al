// std/list — list helpers. Collection-first args so they read left-to-right
// through the pipe: `xs |> take(3)`, `xs |> any(pred)`, `xs |> zip(ys)`.

// `for` applies body to each element for its effect, returns Unit — the
// functional shape of "for x in xs: body".
for = (xs: List, body: Fn) -> (xs |> empty) |> (
  true  = _ -> (),
  false = _ -> {
    body(xs |> first)
    xs |> rest |> for(body)
  }
): Unit

each = for      // alias

// take / drop the first n elements.
take = (xs: List, n: Int) -> (n == 0) |> (
  true  = _ -> [],
  false = _ -> (xs |> empty) |> (
    true  = _ -> [],
    false = _ -> prepend(xs |> first, xs |> rest |> take(n - 1))
  )
): List

drop = (xs: List, n: Int) -> (n == 0) |> (
  true  = _ -> xs,
  false = _ -> (xs |> empty) |> (
    true  = _ -> [],
    false = _ -> xs |> rest |> drop(n - 1)
  )
): List

// last element.
last = (xs: List) -> (xs |> rest |> empty) |> (
  true  = _ -> xs |> first,
  false = _ -> xs |> rest |> last
): A

any = (xs: List, pred: Fn) -> (xs |> empty) |> (
  true = _ -> (false = ()),
  false = _ -> pred(xs |> first) |> (
    true = _ -> (true = ()),
    false = _ -> xs |> rest |> any(pred)
  )
): Bool

all = (xs: List, pred: Fn) -> (xs |> empty) |> (
  true = _ -> (true = ()),
  false = _ -> pred(xs |> first) |> (
    true = _ -> xs |> rest |> all(pred),
    false = _ -> (false = ())
  )
): Bool

// count elements satisfying a predicate.
count = (xs: List, pred: Fn) -> xs |> fold(0, (acc, x) -> pred(x) |> (
  true  = _ -> acc + 1,
  false = _ -> acc
)): Int

// numeric sum / product via fold.
total = (xs: List) -> xs |> fold(0, (acc, x) -> acc + x): Int
product = (xs: List) -> xs |> fold(1, (acc, x) -> acc * x): Int

// zip two lists into a list of pair records, truncating to the shorter.
zip = (xs: List, ys: List) -> (xs |> empty) |> (
  true  = _ -> [],
  false = _ -> (ys |> empty) |> (
    true  = _ -> [],
    false = _ -> prepend((a = xs |> first, b = ys |> first), xs |> rest |> zip(ys |> rest))
  )
): List

for, each, take, drop, last, any, all, count, total, product, zip
