# al style guide

Conventions the language permits but does not enforce. A future linter/LSP
should flag violations; the parser accepts them regardless.

## Naming

- Values and constructors: `snake_case`. Types: `PascalCase`.
- A variant label is a constructor — it is a value, so it is lowercase:
  `Result = ok: T | err: E`, `Bool = true | false`. PascalCase names (`Int`,
  `Shape`, the payload variables `T`/`E`) are types (and sum-type names).
- **Sum-ness lives in the RHS `|`, never in the binder's case.** `=` means "has
  value" uniformly — a PascalCase LHS does not reinterpret its RHS. A one-variant
  sum therefore has no literal (nothing for `|` to separate); use a two-plus-
  variant sum, or a one-field product brand `Id = (wrap: Int)` for a nominal
  wrapper. (The one-variant sum literal returns for free once types are evaluated
  values. See DECISIONS.md D2.)

## Type annotations on bound functions

- **A bound function annotates every parameter and its return type.** `alda
  check` enforces this — there is no loose mode; al is a dictator on style.
  ```
  inc = (n: Int) -> n + 1: Int
  gcd = (a: Int, b: Int) -> (b == 0) |> (true = _ -> a, false = _ -> gcd(b, a % b)): Int
  ```
  The return type ascribes the body (trailing `: Type`). For a block body it
  trails the closing brace: `(n: Int) -> { ... }: Ret` — fold the body and it
  reads like a prototype.
- **Anonymous lambdas annotate nothing** — `xs |> map((x) -> x * 2)`. Their types
  are obvious from context (Rust closures vs `fn` items).
- **A handler record is not a function** — `area = (circle = r -> …, square = s -> …)`
  has no param list, takes no annotation.
- Return type of a record is the record *type*: `(value: Int, rest: List)`
  (`:`-fields, no values). Polymorphic returns use a nominal like `A`.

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

## Method style (the `|>` pipe)

- **Prefer `recv |> fn(args)` over `fn(recv, args)`** for functions whose first
  argument is the "subject". `xs |> map(f)`, `xs |> fold(0, add)`, `xs |> size`,
  `xs |> first`. `x |> f` is `f(x)`; `x |> f(args)` prepends: `f(x, args)`. Chains
  read left-to-right: `nums |> filter(even) |> map(double) |> sum_list`.
- **Library functions take their subject first** so they pipe: `map = (xs, f)`,
  `take = (xs, n)`, not the other way round.
- **`.` is projection only, never reverse-apply and never match.** `recv.field`
  projects a product member, `recv.child` resolves a module member. A `.`-call on
  a non-projectable value is an error directing you to `|>`. Match is *not* `.` —
  a handler record is a function `Sum -> C`, applied with `|>` (below). (UFCS was
  removed — `.` and `|>` share no machinery: `.` reads *into* a value's structure,
  `|>` feeds it *outward* as an argument.)

## Control flow — match is applying a handler record, no keywords

A handler record is a function `Sum -> C` (the exponent law), so branching is
*applying* it — idiomatically the subject-first pipe `sum |> handlers`. There is
no `if`, `else`, `is`, `match`, or `ret` keyword, and no `.()` form.

- **`value |> (handlers)`** — match. Since `Bool = true | false`, a two-way branch
  *is* `cond |> (true = _ -> a, false = _ -> b)`, and a multi-way branch nests:
  ```
  classify = (n: Int) -> (n == 0) |> (
    true = _ -> "zero",
    false = _ -> (n < 0) |> (true = _ -> "negative", false = _ -> "positive")
  ): Str
  ```
  A reusable handler record binds to a name and pipes in: `shape |> area`. Plain
  forward application `handlers(sum)` is the same operation, un-sugared.
- **Matching a sum binds a variant's payload** — name the arm, its parameter is
  the payload; a `_` arm covers the rest: `opt |> (some = v -> v, _ = _ -> 0)`.
- **No `ret`.** Early-exit-style guards are written as nested matches, or flat with
  `.arm?`. Do not reintroduce a `ret`-like keyword.
- **`recv.arm?`** — propagating elimination: keep the named arm's payload, early-
  exit the enclosing function with any other variant. `parse(s).ok?` yields the
  `ok` payload, or returns the whole `(err = …)`/other value to the caller.
  Composes inline: `(parse(s).ok?) + 1`. It reads the value's *own* label — no
  positional tail, no sibling knowledge — so variant order is free. `.arm?` keeps
  the `.` glyph (unlike match) precisely because it reads the value's own label
  inward, like projection — no external handler record. `?` is the only control
  glyph.

## Closing brackets

- A multi-line `( )` or handler record closes its `)` at the **opener's** indent,
  one field per line:
  ```
  area = (shape) -> shape |> (
    circle = r -> 3 * r * r,
    square = s -> s * s
  )
  ```
  Not trailing `)))` stacked at the end of the last line.

## `:` is "has type", `=` is "has value" — one law

- **`=` binds/fills a value** — bindings *and* record fields: `n = 5`,
  `pt = (x = 5, y = 6)`.
- **`:` ascribes a type to a value** — trailing, anywhere a value appears:
  `n = 5: Int`, `pt = (x = 5: Int, y = 6: Int)`, `parse(s): Result`.
- These never overlap. A record field is `label = value`; its type is the
  value's own ascription. A binding is `name = value`; pin its type with
  `name = value: Type` (trailing) — the prefix form `name: Type = value` is
  legal but discouraged.
- **Spacing:** ascription is tight after the value — `5: Int`, not `5 : Int`
  (reads as a type suffix).

```
origin = (x = 0, y = 0)             // record value — fields use =
origin = (x = 0: Int, y = 0: Int)   // fields with inline types
n = compute(): Int                  // pin a scalar's type, trailing
```

A record *type* is the same shape with `:`-only fields (no value):
`(x: Int, y: Int)`.

## Blocks

- 2-space indentation inside `{ }`.
- A single-expression function body needs no block: `inc = n -> n + 1`. Reserve
  `{ }` for genuine multi-statement sequences.

## Sum dispatch

A match is a handler record — field labels are variant names, values are ordinary
lambdas of the payload. A handler record is a function `Sum -> C`; dispatch is
applying it, idiomatically `value |> handlers`.

- Nullary variant handlers receive a `Unit` payload; bind it as `_`:
  `flag |> (true = _ -> 1, false = _ -> 0)`.
- Payload-carrying variants bind the payload normally:
  `opt |> (some = v -> v, none = _ -> 0)`.
- `_` field = fallback handler: `x |> (ok = v -> v, _ = _ -> default)`.
- Multi-case handler records wrap in `( )`, one field per line when they span.
