# The keystone — types are evaluated structural values

The one remaining root the A-cluster collapses into. This doc is the design brief
for the next session: what is settled (D1/D-repr/D2/D3, all in DECISIONS.md), what
the change concretely is, the open forks that want the author's call, and a staged
plan that keeps the tree green throughout.

**Author-in-the-loop by request** — this is the value-representation change across
parser + eval + vm; it is deliberately NOT done autonomously. What the autonomous
run did instead: every forced, checker-side, keystone-*independent* step (A1, A4
for sums and products, Bool dissolution, `Named` deletion, trait checking), so the
keystone lands on a clean foundation.

## What is already settled (do not relitigate — see DECISIONS.md)

- **D1** — a labeled type `l: T` is distinct, isomorphic to `T`, no subtyping;
  payload out only by explicit projection. The atom carries no combiner.
- **D-repr** — the *checker's* `Type` is already structural: `Labeled` + `Product`
  + `Sum`, no nominal `Named`, identity is shape. `Product([t])` normalizes to
  `t`; `Sum([t])` never does (different eliminator).
- **D2** — `=` is uniform (no case-keyed reinterpretation). Sum-ness lives in the
  RHS `|`. No one-variant sum literal until this keystone (then bare
  `Foo = bar: Int` becomes it, no sigil).
- **D3** — a trait is a declared record type; the *checker* structurally verifies
  impls against declared traits. Undeclared stays gradual.

## The gap this closes

The *checker* is structural. The *runtime* is not:
- `Value::Sum(Vec<String>)` — a sum value is a bag of tag strings, no structural
  identity. `Value::Tagged(String, payload)` / `Value::Ctor(String)` — a
  constructed value knows only its tag string, not which sum it belongs to.
- A product/record **type** expression does not evaluate: `Ord = (lt: (A,A) ->
  Bool)` and `Point = (x: Int, y: Int)` fail at runtime with "unbound variable
  lt / x", because `(lt: T)` parses as a `Record` of `Ascribe(Var("lt"), …)` and
  eval tries to evaluate `Var("lt")` as a value. Only `Expr::Sum` has a dedicated
  evaluating node.

Consequences, all one root:
- **A2** — `:` means variant-introduction (inside `Expr::Sum`) vs has-type
  (`Ascribe`) — two parse-time meanings. Under D1 they are one construct.
- **A3** — declaring a sum binds N sibling constructor names from one `=`; under
  types-as-values the constructors are *injections out of* the sum value.
- **tail_tags pollution** — `eval_try` decides "is this the failure variant" by a
  **global** `tail_tags` set that accumulates every last-declared variant across
  all sums ever evaluated (incl. discarded blocks). Keys on pollution history, not
  the value's type. Needs runtime sum identity.
- **trait/product declarations can't be runtime statements** — so the tour must
  leave `Ord` undeclared (gradual) rather than declaring it (D3).
- **`.Type` projection / `.0` drop / `(Int,Int)` illegal (D-set)** — need the
  structural product model at runtime.

## The change

**A type expression evaluates to a type-*value*.** Concretely:
1. A new `Value` shape for a type: either reuse a structural `Value::Type(Type)`
   carrying the checker's `Type`, or (more uniform) make a type-value an ordinary
   `Value::Record`/tagged structure whose members are type-values. The **fork**
   below decides which.
2. `eval` of a product-type expression `(x: Int, y: Int)` produces that type-value
   instead of erroring on `Var("x")`. A field `x: Int` (an `Ascribe(Var("x"),
   Int)` with no value) evaluates to a labeled-type-value, not an attempt to read
   `x`.
3. `Value::Sum` / `Value::Tagged` carry **structural identity** (the variant set),
   so `eval_try` reads the failure case off the value's own type — `tail_tags`
   global set is deleted.
4. `Expr::Sum` as a dedicated node dissolves: `a | b` is `|` applied to two
   labeled-type-values; `:` is the one labeled-type former (A2); constructors are
   projections out of the sum type-value (A3).

## Open forks for the author

- **F1 — type-value representation.** (a) a dedicated `Value::Type(types::Type)`
  the runtime treats opaquely, vs (b) type-values are ordinary structural values
  (a sum type is literally a record of its variant labels), unifying value and
  type at runtime — the fullest "types are values." (b) is more axiom-true and is
  the endgame; (a) is a smaller step. Recommend (b) but it is the author's call —
  it decides how far the value/type merge goes at runtime.
- **F2 — does `Expr::Sum` survive as a parse node, or dissolve into `Bin(Pipe,
  …)`?** Dissolving is more uniform (no special sum node; `|` is an operator) but
  touches the parser, both backends, tree-sitter. Keeping `Expr::Sum` as a
  parse-time convenience that *evaluates* structurally is the smaller step.
- **F3 — constructor binding.** Today declaring a sum injects `ok`/`err` into
  scope (A3). Under types-as-values, are they (a) still injected (convenient, but
  the N-siblings-from-one-`=` smell), or (b) projected `Result.ok` (pure, but
  every construction gets qualified)? Recommend a middle: the sum value exposes
  its constructors as members, and an *explicit* `use`-like spread opts into
  unqualified names — but this is genuinely the author's ergonomic call.

## Staged plan (each stage green, both backends)

1. **[DONE — D5] Type-value eval.** `Value::Type(Box<Expr>)` added; a product-
   type expression evaluates to it (parse-time-shape discrimination, not runtime
   bound-ness — my eval-time rule was caught fatal). Both backends + artifact
   round-trip. Unblocked the tour declaring `Ord` (D3 loop closed end-to-end).
2. **[DONE — D5] `.Type` projection.** `Point.x` → the member's type, mirror of
   `point.x`. Both backends via shared `eval::project_type_member`.
3. **[DONE — D6/D7, C0–C3] The sum-dissolve.** Construction is the labeled-value
   literal `(ok = 5)`, stored as a structural `Labeled` with no link to any sum
   unless ascribed; `ok(5)` retired at runtime; a callable injection is a user-
   written function. `Expr::Sum` binds nothing and registers no tail. Dispatch
   `(ok = …, err = …)` matches by label, unchanged. `.arm?` (name the kept arm,
   propagate the rest) replaces `try`, reading the value's own label — `tail_tags`
   deleted. **Remaining (C4, gated on D8):** fold `Value::Sum`/`Tagged`/`Ctor` into
   `Value::Type` (blocked on the bare-PascalCase-constructor path; see DECISIONS
   D8, ruled: undeclared `Foo` → error).
4. **`.Type` on unlabeled products + `(Int,Int)` illegal (D-set).**
5. **Redo one-variant sums** (D2) — bare `Foo = bar: Int` becomes the literal,
   for free (type expressions now evaluate).

## Guardrails carried from the autonomous run

- Derive before build; adversarially refute each fork before it is load-bearing.
- No shape-keyed meaning (the `single_variant_decl` / D3-shape-recognition sin).
- `≅` is not `=` (the D1/D-repr error — isomorphic ≠ identical; a 1-sum is not
  its payload, not its 1-product).
- Green tree, both backends, every commit; tests that prove *new* behaviour, not
  bent to pass.
