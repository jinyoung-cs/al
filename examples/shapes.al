// Sum types + pattern matching. A Shape is one of three variants, each
// carrying a different payload; `area` is a product of handler arms — the
// match falls out of the sum exponent law, not a special `match` keyword.

Shape = Circle | Rectangle | Triangle

area = s -> s.(
  r: Circle    -> 3 * r * r,
  rect: Rectangle -> rect.w * rect.h,
  tri: Triangle   -> tri.base * tri.height / 2)

shapes = [
  Circle 5,
  Rectangle (w = 4, h = 6),
  Triangle (base = 8, height = 3)
]

areas = map area shapes
total = sum_list areas

result = areas = areas, total = total
result
