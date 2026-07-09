# al — reference: syntax, style, what works, backlog

How to write al, what the language and toolchain currently do, and what's queued.
The *why* is in `DESIGN.md`; the tour (`examples/tour/src/main.al`) is the executable
syntax reference — it is run and strict-checked by the suite, so it can't drift.

---

## The two laws that explain most of the syntax

- **`:` means "has type", `=` means "has value"** — everywhere. A binding is `name =
  value`; pin its type by ascribing the value (`n = 5: Int`). A record field is
  `label = value`; a record *type* is the same shape with `:` fields (`(x: Int, y:
  Int)`). They never overlap. Spacing is tight: `5: Int`, not `5 : Int`.
- **snake_case is a value, PascalCase is a type.** Variant labels (`ok`, `true`,
  `circle`) are lowercase — they are values. A type variable is a PascalCase name
  naming no declared type (`A` in `(x: A)`). A lowercase name in type position is an
  error.

## Naming

Values/constructors `snake_case`; types `PascalCase`. Sum-ness lives in the RHS `|`,
never the binder's case. No one-variant sum literal — use a two-plus-variant sum, or
a one-field product brand `Id = (wrap: Int)` for a nominal wrapper.

## Bound functions annotate everything

`alda check` requires every bound function to annotate its parameters *and* its
return type (trailing body ascription). No loose mode — al is a dictator on style.

```
inc = (n: Int) -> n + 1: Int
gcd = (a: Int, b: Int) -> (b == 0) |> (true = _ -> a, false = _ -> gcd(b, a % b)): Int
```

Anonymous lambdas annotate nothing (`xs |> map((x) -> x * 2)`). A handler record is
not a function — no param list, no annotation. Block body: ascription trails the
brace, `(n: Int) -> { … }: Ret`.

## Calls & the pipe

- **Parenthesize every call**, even single-arg: `inc(5)`. Bare juxtaposition parses
  but is never written. Never mix: `f g(x)` parses as `f(g)(x)`, not `f(g(x))`.
- **Multi-arg passes one product**: `add = (a, b) -> …`, `add(3, 4)` — not curried
  `add(3)(4)` (supported, but not house style; reach for currying only for genuine
  partial application).
- **`recv |> fn(args)` over `fn(recv, args)`** when the first arg is the subject:
  `xs |> map(f) |> filter(g)`. `x |> f` is `f(x)`; `x |> f(a)` is `f(x, a)`. Library
  functions take their subject first so they pipe.

## Control flow — match is application, no keywords

A handler record is a function `Sum -> C`, so branching is *applying* it:

```
classify = (n: Int) -> (n == 0) |> (
  true = _ -> "zero",
  false = _ -> (n < 0) |> (true = _ -> "negative", false = _ -> "positive")
): Str
```

- `Bool = true | false`, so `cond |> (true = _ -> a, false = _ -> b)` is if/else.
- Matching a sum binds a payload: `opt |> (some = v -> v, _ = _ -> 0)`. A `_` arm is
  the fallback. Nullary variants bind `_`: `flag |> (true = _ -> 1, false = _ -> 0)`.
- A reusable handler record binds to a name and pipes in: `shape |> area`.
- **`.` is projection only** — `record.field`, `dir.child`. Not match, not reverse-
  apply. A `.`-on-a-non-record is an error directing you to `|>`.
- **`recv.arm?`** — propagating elimination: keep the named arm's payload, early-exit
  the enclosing function with any other variant. `parse(s).ok?` yields the `ok`
  payload or returns the whole `(err = …)` to the caller. Reads the value's own
  label (no positional tail); keeps `.` because it's projection-like. `?` is the only
  control glyph. No `ret`/`try`.

## Blocks & brackets

2-space indent inside `{ }`; reserve blocks for genuine multi-statement sequences
(a single-expression body needs none). A multi-line `( )` / handler record closes
its `)` at the opener's indent, one field per line — not stacked `)))`.

---

## What works today

- **Values** — Int/Float arithmetic (`+ - * / % ^`), comparison (`== < >`), unary
  minus, records + `.` projection, lambdas + application, `|>` pipe, blocks,
  recursion, lists, string/list concatenation. `==` is structural; on functions it
  is an explicit error (no observable structure).
- **Sums** — declarations (`Shape = circle: Int | square: Int`), bare variants
  (`Bool = true | false`), construction the labeled literal `(ok = 5)`, dispatch by
  applying a handler record (`sum |> (…)`), `.arm?` propagation.
- **Types (`alda check`)** — a gradual, *structural* checker: type variables with
  per-call unification, generic containers (`List(A)`), function-type params
  (`(A) -> B`), trait bounds with impl coherence, `.arm?` payload inference. `Point =
  (x: Int, y: Int)` ≡ `Pair = (x: Int, y: Int)`. Full-B stage 1: a type expression
  is a value, `Point.x` projects a member's type.
- **Traits** — a trait is a declared record-of-functions; an impl registers by a
  trailing ascription (`int_ord = (…): Ord(Int)`); a bound (`& A: Ord`) resolves the
  dictionary by argument type at the call and runs (`min(3, 5)`).
- **Capture groups** — `[a, b](…) -> …` lists what a closure closes over (value
  capture, effects-as-captured-capabilities, lazy thunks).
- **Two backends** — tree-walker (default) + bytecode VM (`ALDA_VM=1`) at parity;
  the VM caches a `tgt/` artifact it reloads without re-parsing.
- **Multifile** — the filesystem is the namespace. A project roots at `.seed.al`,
  sources under `src/`; `std.math.gcd` resolves by `.` projection, no import.
  Modules and directories are plain records. A folder self-module is `name.al`.
- **Builtins (Rust)**, kept to what al can't express: list access
  (`first`/`rest`/`prepend`/`empty`), string internals
  (`chars`/`split`/`slice`/`join`), I/O (`print`/`read`/`read_float`/`read_file`).
  Everything derivable lives in `std` (`length`, `size`, `map`, `fold`, …).

## Not yet

Existential unpacking; `.=` mutation; parameterized sum declarations (`Result(t, e)
= …`); string interpolation; stdin/`write_file`. Trait coherence is per-project (the
cross-module orphan rule is deferred). The checker is gradual (sound on fully
annotated code). See `DESIGN.md` "Open roots" for the design-level backlog.

---

## ALDA — the analyzer

`alda check <file>` today; a full linter (the `clippy`/`ruff` of al) later. **ALDA**
is 알다, Korean for "to know" — a static analyzer knows things about your code
before it runs. Toolchain verbs: `alda run <file>` (bare `alda <file>` is shorthand),
`alda check <file>`, `alda repl`. Planned: `alda fmt`, `alda lint`.

---

## Appendix — "types are values" in one example (was D8's confusion)

Rust enum names like `Value::Type` are *interpreter* plumbing — ignore them; reason
in al. The one idea: a type is an ordinary value.

```
Point = (x: Int, y: Int)   // the RHS evaluates, like n = 2+3 evaluates to 5
Point                      // (x: Int, y: Int)  — the type, as a value
Point.x                    // Int               — project a field's type
```

So an undeclared capitalized name (`Foo`, never defined) is an **error** — it has no
structure, and a value is its structure (A5); letting it stand would be a
brand-with-no-structure, the nominal identity al rejects. That is D8. The retired
`kind` builtin used to answer "what type is this value?" at runtime — deleted,
because reading a runtime value's type is RTTI (erased before the compiled program
runs, A7), it was unused, and under full-B you ask type questions by *ascription*
(`x: Int`, checked at compile time), not runtime introspection.
