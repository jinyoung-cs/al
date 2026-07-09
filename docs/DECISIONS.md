# Decision log — index

One line per settled fork; the ruling, not the derivation. **The full derivations
and adversarial-panel transcripts live in git history** (this file was ~950 lines;
`git log -p docs/DECISIONS.md` recovers any entry verbatim). The *laws* these
produced live in `DESIGN.md`; this is just the map of when/why each was decided.

Method throughout: derive from the axioms, cut a hole only when forced, treat my
own conclusion as suspect until an independent panel fails to refute it. A `%` is
the post-panel confidence.

## The two defining commitments

**D4 — full-B: types are first-class values, produced by the one evaluator.**
No separate type-language; generics/traits/parameterized-types fall out of ordinary
values operating on type-values. Compiles natively *given phase separation* (A7):
type-values live only in compile-time positions and are erased before codegen — the
Zig/1ML model, panel-verified 82%. This is the root the whole design serves.

**D10 — construction is structural, and only structural.** A value is made by a
literal `(label = value)` / `[...]` / scalar, optionally ascribed to pin its type
(`(ok = 5): Result`). A callable injection is a function you write, never a language
feature. Builtins are pared to what al cannot express itself (21 → 12). Locked so
the sugar (`ok(5)`, `.ok` injectors, `Result(ok=5)`) cannot creep back.

## The settled forks (→ the law each became)

| # | fork | ruling | law | % |
|---|---|---|---|---|
| D1 | is `l: T` a subtype of `T`? | distinct, isomorphic, **no subtyping** (Fω has none) | T1 | 87 |
| D-repr | nominal or structural `Type`? | structural — no `Named`; identity is shape | T5, A5 | 88 |
| D2 | what does `Foo = expr` mean by case? | `=` is case-uniform; sum-ness lives in RHS `\|` | T3, T4 | 82 |
| D3 | are traits real? | a trait is a declared record type, impls structurally checked | T11 | 90 |
| R1 | (adversarial review of the structural rewrite) | fixed 6 real soundness bugs green tests missed | — | — |
| D5 | how do type expressions run? | they evaluate to a type-value; `.Type` projects | T9, T10 | 88 |
| D6 | how is a sum constructed? | the labeled-value literal `(ok = 5)`; `ok(5)` retired | T7 | 85 |
| D7 | the sum-dissolve (C0–C4) | `(ok=5)` end-to-end; `.arm?` replaces `try`; `tail_tags` gone | T7, T8 | 87 |
| D8 | undeclared PascalCase `Foo`? | **error** — a name with no structure is a brand-without-structure | A5 | — |
| D9 | is `.()` match a real construct? | no — match is *application* of a handler record (`sum \|> handlers`); `.` is projection-only | T8 | 78 |

## Open

- **D7 C4** — remove `Value::Tagged`/`Ctor`, fold `Value::Sum` into the type-value.
  Unblocked by D8 (undeclared `Foo` → error kills the last `Ctor` producer).
- **D8 tail** — which primitive names resolve as type-values in value position;
  the retired `kind` is gone, so a future `level_of` (comptime, Zig `@TypeOf`-style)
  is the readmission path *if* a need appears.
- **Deferred** — D-set (product set-semantics, `.Int` selection); the `@`/`&`
  generics surface (checker still uses free-PascalCase); the `Fn`/`List` holes.
