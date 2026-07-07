# Sums, matches, and dispatch — the model

al has no special "match" construct. The exponent law `(A | B) -> C ≡ (A -> C),
(B -> C)` is taken literally: **a match is a record of handler functions, and
elimination is applying that record to a sum value.** Three collapses, no
special-casing in the evaluator.

## 1. A sum is labeled variants — the dual of a record

A product is `,`-separated `label: type` members; a sum is the same with `|`:

```
Point  = (x: Int, y: Int)          // product
Result = ok: t | err: e            // sum — variant : payload-type
Bool   = true | false              // bare `true` ≡ `true: Unit`
```

Variants are lowercase — a constructor is a *value*, and snake_case is the value
convention. A bare variant (`true`) carries `Unit`. Lowercase in payload position
(`t`, `e`) is a type variable, exactly as everywhere else; the variant label sits
*before* the `:`, the payload type *after*, so the two never collide.

Declaring a sum binds its variants as constructors in scope: `Result = ok: t |
err: e` binds `ok` and `err`.

A single variant needs no `|`, dual to a one-field product: `Id = wrap: Int`
binds `wrap`. The binding's PascalCase name marks it a type, so a lone
variant-shaped value is a sum, not a value ascription (a lowercase `y = wrap: Int`
stays an ascription — the case law decides).

## 2. Construct by applying the variant

```
x = ok(5)        // ok is a constructor; ok(5) is the tagged value
flag = true      // nullary variant, used bare
```

## 3. A match is a record of handlers; dispatch is application

```
classify = (circle = r -> 3 * r ^ 2, square = s -> s ^ 2)   // a plain record
shape.classify                                               // dispatch
shape.(circle = r -> 3 * r ^ 2, square = s -> s ^ 2)         // inline, same thing
```

Each field's label is a variant; its value is a handler — an ordinary function of
the payload. The record is first-class: a handler can be pulled into a binding
and spliced back in, because it is just a record field.

**Elimination = applying a record to a sum value.** `shape.handlers` reverse-
applies (`recv.fn` is `fn(recv)`), so it calls `apply(handlers, shape)`. Applying
a record to a tagged value projects the field named by the value's tag and calls
it with the payload; a `_` field is the fallback. This is the *only* new rule —
one arm in `apply`, no bespoke match node.

A handler is always called with the payload, so a nullary variant's handler
ignores its (Unit) argument: `opt.(some = v -> v, none = _ -> 0)`. Boolean
matching is rare — use `if`.

## 4. `try` unwraps the head, propagates the tail

`try expr` unwraps a sum's *head* payload, or early-exits the enclosing function
carrying the *tail* (last-declared) variant. `Result = ok: t | err: e` makes
`err` the tail, so `try` threads the Err/None propagation you'd write by hand:

```
f = () -> {
  n = try ok(5)      // unwraps to 5
  ok(n + 1)          // on err(…), f already returned that err
}
```

Exit-is-tail is positional, not name-based — order variants head-first,
failure-last. `Bool = true | false` makes `false` the tail, so `try` on a bool
exits on `false`.

## What this removes

- No multi-arm-lambda node: a lambda is always one `params -> body`.
- No `binder: Tag` arm syntax, no per-arm runtime dispatch in `bind_param`.
- No literal patterns (`0 -> …`): value dispatch is `if`/`==`/`Map`, its proper home.
- Constructor tags are scoped to their declaring sum (variants are bound names),
  fixing the old global-tag collision.

std's `Bool`, `Result`, `Option` glob-export their variants, so `true`, `ok(5)`,
`none` work bare everywhere.
