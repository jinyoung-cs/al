// Sum types + pattern matching. A Shape is one of three variants, each
// carrying a different payload; `area` is a product of handler arms — the
// match falls out of the sum exponent law, not a special `match` keyword.

Shape = Circle | Rectangle | Triangle

area = (shape: Shape) -> shape.(
  radius: Circle  -> 3 * radius * radius,
  rect: Rectangle -> rect.w * rect.h,
  tri: Triangle   -> tri.base * tri.height / 2
)

shapes = [
  Circle(5),
  Rectangle(w: 4, h: 6),
  Triangle(base: 8, height: 3)
]

areas = shapes.map(area)
total = areas.sum_list

(total: total, areas: areas)
