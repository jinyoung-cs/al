# al style guide

Conventions the language permits but does not enforce. A future linter/LSP
should flag violations; the parser accepts them regardless.

## Naming

- Values: `snake_case`. Types and constructors: `PascalCase`.

## Calls

- **Parenthesize every function call**, even single-argument: `inc(5)`, not
  `inc 5`. Bare juxtaposition is accepted by the parser but never written.
- **Multi-argument calls pass a product, not curried applications.** Define
  `add = (a, b) -> a + b` and call `add(3, 4)` — not `add = a -> b -> ...`
  with `add(3)(4)`. Currying is *supported* by the language (a function may
  return a function) but is not the house style: prefer one product parameter.
  ```
  max = (a, b) -> ...        // good
  max(3, 9)                  // good
  max = a -> b -> ...        // avoid — curried definition
  max(3)(9)                  // avoid — curried call
  ```
  Partial application, when genuinely wanted, is the one place currying earns
  its place — but reach for it deliberately, not by default.
- **Never mix bare juxtaposition with parenthesized arguments.** `f g(x)` is a
  trap — it parses as `f(g)(x)` (two applications), *not* `f(g(x))`. Write
  `f(g(x))` for the inner application.

## Records

- **Fields use `:`, never `=`.** `Point(x: 1, y: 2)`. The `:` reads "label has
  value" and mirrors the type form `x: Int`. `=` is reserved for *binding* a
  name in scope, so a binding of a record never doubles the operator:

  ```
  origin = (x: 0, y: 0)        // good: one `=` (binding), `:` for fields
  origin = (x = 0, y = 0)      // banned: `=` overloaded, reads as nested binds
  ```

## Blocks

- 2-space indentation inside `{ }`.
- A single-expression function body needs no block: `inc = n -> n + 1`. Reserve
  `{ }` for genuine multi-statement sequences.

## Match

- Bare nullary tags omit a binder: `True -> 1`, not `t: True -> 1`.
- Tag arms that use the payload bind it: `r: Circle -> 3 * r ^ 2`.
- Multi-arm matches wrap in `( )` and put one arm per line when they span:

  ```
  shape.(
    r: Circle -> 3 * r ^ 2,
    s: Square -> s ^ 2)
  ```
