# al style guide

Conventions the language permits but does not enforce. A future linter/LSP
should flag violations; the parser accepts them regardless.

## Naming

- Values: `snake_case`. Types and constructors: `PascalCase`.

## Calls

- **Parenthesize every function call**, even single-argument: `inc(5)`, not
  `inc 5`. Curried calls chain the parens: `add(6)(4)`, `map(area)(shapes)`.
- **Never mix bare juxtaposition with parenthesized arguments.** `f g(x)` is a
  trap — it parses as `f(g)(x)` (two applications), *not* `f(g(x))`. Because
  application is juxtaposition, parens only group; they do not bind an argument
  to the function on their left. Write the intent explicitly:
  - `f(g(x))` to apply `f` to `g(x)`
  - `f(g)(x)` to apply `f` to `g`, then to `x`

  Lint rule: a parenthesized group immediately following a bare atom in
  application position is forbidden — require parens on the outer call too.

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
