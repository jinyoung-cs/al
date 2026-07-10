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
| D11 | are there kinds? third naming tier? | no — two named tiers, `Type : Type`; kinds (if ever) are symbols, never names | A3 | — |
| D12 | refinement types? | intended: gradual (Tier A); solver-proof (Tier B) is an accepted unbuilt hole | A9 | — |

## Open

- **D7 C4** — remove `Value::Tagged`/`Ctor`, fold `Value::Sum` into the type-value.
  Unblocked by D8 (undeclared `Foo` → error kills the last `Ctor` producer).
- **D8 tail** — which primitive names resolve as type-values in value position;
  the retired `kind` is gone, so a future `level_of` (comptime, Zig `@TypeOf`-style)
  is the readmission path *if* a need appears.
- **Deferred** — D-set (product set-semantics, `.Int` selection); the `@`/`&`
  generics surface (checker still uses free-PascalCase); the `Fn`/`List` holes.

## D11 — the absolute casing law: two tiers, `Type : Type`, no kinds

**Author-ruled.** The law must be followable ignorantly: **snake_case → a value;
PascalCase → a type. Full stop, no third rule.** Under full-B a type IS a value, so
the tiers partition cleanly: PascalCase = a value that classifies other values
(a type); snake_case = a value that does not. The reader reading `Point` as "a type"
is never wrong.

This forbids a **kind tier**. A kind (a classifier *of* types) cannot be a
PascalCase word, because Pascal already means "a type" — a `Kind`/`Kind2` name would
read as a type and lie. So `Type` is *just a type* (the author's words: "a typical
type, not a classification of types"), and it classifies itself: **`Type : Type`**.
The tower collapses; there is no `Type : Kind : …` hierarchy. The old docs that drew
that tower and gave `Type` its own kind-cardinality were the violation; removed.

Consequences: (1) **HKT survives the law** — a higher-kinded constraint like
`F: (Type -> Type)` puts the kind in *annotation* position (after `:`), an ordinary
type expression; the *name* `F` is still PascalCase. Kinds dissolve into type
expressions, never a naming tier (the 1ML/Zig move). (2) **Proofs-as-programs are
foreclosed** — `Type : Type` is inconsistent as a logic (Girard), so Idris/Rocq-style
verification is out. Correct trade: al runs programs, doesn't certify theorems.
(3) If a genuine kind *ever* surfaces, it is written with a **symbol** (e.g. `*`),
decided then — never a name. Today: not needed, `"Type"` the checker hole is removed.

## D12 — refinement types: gradual now (unbuilt), solver-proof is an accepted hole

**Author-directed; not implemented.** A refinement is a type carrying a value-world
predicate, reusing all existing syntax:
```
Odd  = (Int & n % 2 == 1)
Even = (Int & n % 2 == 0)
```
The predicate lives in the *value* world (snake_case `n`, ordinary booleans); the
type is PascalCase. Casing law (D11) fully intact — this is why the author wanted it.

**Two tiers, one syntax, a pluggable enforcement strength:**
- **Tier A (intended, buildable, no solver).** At the *seam* — where a real-world
  value enters a refined type — evaluate the predicate: a compile-time-known value is
  checked at compile time (a literal failing → compile error); a runtime value gets a
  runtime check inserted (the Rust validating-ctor model). A predicate is *lost*
  through an operation (`a + b` on two `Odd` is plain `Int`), so re-entering a refined
  type requires a fresh check. Reuses the evaluator (predicate is a value-world bool)
  and the `&` clause. Fuel-bound (H4) guards a looping predicate.
- **Tier B (the goal; an accepted unbuilt hole, A9).** Prove predicates *survive*
  operations (`Odd + Odd ⟹ Even`) and *elide* the runtime checks — symbolic reasoning
  over a decidable predicate fragment, discharged by an external SMT solver (the
  F*/Dafny model, immune to the `Type:Type` inconsistency because soundness comes from
  the solver, not al's type system). Months-long, solver-grade; **not attempted.**

**The hole is an implementation seam, NOT reserved surface syntax.** Tier A and B
share one syntax; the difference is the checker's "can I discharge this obligation?"
call — Tier A always answers "no → runtime check", Tier B calls a solver. No Tier-B
vocabulary surfaces until a solver exists (do not reserve syntax for an unbuilt
capability — it would lie). The seam itself may want a marker (`trust`/`check` at the
boundary) — that is Tier A and real. Recorded so the door stays open and additive.
