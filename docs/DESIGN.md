# al — design: method, axioms, theorems

How al is designed (the method), the laws it is built on (axioms), and what those
force (theorems). Read this before proposing or committing anything. Depth and
timeline for each decision: `DECISIONS.md` (+ git history).

---

## Method — derivational, not observational

Design proceeds by **deriving what the axioms force, then finding where al does the
opposite.** Not "does the impl match the docs" — that misses the deep bugs, because
the worst bugs match their own docs while contradicting the thesis.

The exemplar: al's checker was once nominal (types compared by name-string). It
matched its own docs. It was still the deepest bug, because it made `=` mint a
fresh identity for a type but not a value — a special-case keyed on the *height* of
the operand. No observational audit finds that; a derivational one does ("Axiom 2
says `=` means one thing; here it means two").

The strongest finding always has the shape: **Axiom X forces Y. al does not-Y.
Here is the runnable proof.** Anything weaker (missing feature, doc drift,
defensible tradeoff) is noise by comparison — report it separately.

**On holes.** Everything comes from the axioms. When an axiom is *fundamentally*
incompatible with a real need, you may cut a hole — but only after derivation
genuinely fails, and only written down as an explicit named hole ("the algebra does
not derive this; it is here for reason R"). Never the silent comfortable default.
Starting from "what's easy/familiar/Rust-like" and back-rationalizing is the one
inversion the author rejects on sight.

**Mindset.** We are mathematicians deriving axiomatic truths *and* building a
practical language — hold both. Structural, not nominal (`x = 5` and `y = 5` are
indistinguishable). Fix at the root, not the symptom (most incoherences collapse
into one root; patch the root and the symptoms vanish). Be picky past comfort —
"look again" means there is another one. The compiled endgame is real; the
tree-walker/VM are a tolerated oracle. No hacked or throwaway code.

---

## Axioms — the commitments al is built on

**A1. One algebra spans all floors.** `+ * ^` on values mirror `| , ->` on types by
cardinality: `|A|B| = |A|+|B|`, `|A,B| = |A|·|B|`, `|A->B| = |B|^|A|`. Operators are
floor-independent.

**A2. `:` means "has type", `=` means "has value" — uniformly, no exceptions.** A
binding is `name = expr`; ascription is `expr: Type`; a record field is `label =
value`; a type field is `label: Type`. They never overlap or conditionally swap.

**A3. Casing is an absolute two-tier law.** snake_case → a value; PascalCase → a
type. Followable ignorantly, no third rule. Under full-B a type is a value, so the
tiers partition: PascalCase = a value that classifies other values; snake_case = one
that does not. There is **no kind tier** — a classifier-of-types cannot be a name
(Pascal already means "a type"), so `Type` is just a type and classifies itself
(`Type : Type`); a genuine kind, if ever needed, is a *symbol*, never a name. A
lowercase name in type position is an error. Casing is the only signal for
infer-vs-apply. (D11.)

**A4. Zero special-casing in principle.** A construct's meaning must not depend on
the height/case of an operand or the shape of a neighbor. Any rule firing on "the
LHS is PascalCase" or "the RHS looks like a product of functions" violates this.

**A5. Structural identity — equal structure is equal identity, at every height.**
`Point = (Int, Int)` and `Pair = (Int, Int)` are the same type; a declared name is a
transparent alias. Construction does not brand: a value *is* its structure, with no
hidden identity. (Nominal identity, when wanted, is a future explicit opt-in brand.)

**A6. Full-B — a type is a first-class value produced by the one evaluator.** No
separate type language; generics, traits, type functions fall out of ordinary
values operating on type-values. The compile-time type evaluator *is* the value
evaluator run at compile time — one engine. (D4.)

**A7. Phase separation (load-bearing constraint of A6).** A type-value may occupy
only compile-time positions (annotation, PascalCase module-scope binding, comptime
arg). It must never appear as a runtime list element, map value, or
runtime-varying-indexed position. The backend erases every type-value before
codegen. Break this and A6 needs runtime RTTI — incompatible with native
compilation. (Verified, D4.)

**A8. Interpreted is not assumed permanent; the compile target is open.** The
tree-walker is the reference semantics; the VM a parity oracle. al is meant to
compile eventually — *which* target (wasm-gc, native, self-hosted) is deliberately
undecided while the language is still landing. Committing a backend before the
semantics settle is the inversion the method warns against. Feasibility of
compiling full-B natively is argued in D4; the *commitment* is not yet made.

**A9. Holes are explicit, named, last-resort.** Admitted only after derivation
genuinely fails, never because the derived answer is more work. Recorded as "not
derived; here for reason R."

---

## Theorems — what the axioms force

**T1. `l: T` is distinct from `T`, isomorphic, no subtyping.** The label is part of
the structure (A5), and Fω has no subtyping (A4) — introducing it would be an
undeclared departure. `T` comes out only by explicit projection (`.l`). (D1.)

**T2. Constructors are lowercase values.** The injection `T → Sum` is a function, so
a value, so snake_case (A3 + D1). Derives the constructor-casing rule.

**T3. `=` is case-uniform.** `name = expr` evaluates `expr` regardless of `name`'s
case (A2 + A4). The old `single_variant_decl` rewrite violated both; deleted. (D2.)

**T4. Sum-ness lives in the RHS `|`, never the binder's case.** (T3 + A4.) The
interim nominal wrapper is a one-field product brand `Id = (wrap: Int)`. (D2.)

**T5. ∏{x} ≅ ∐{x}.** A one-member product normalizes to the bare atom (projection-
eliminated); a one-variant sum does not (match-eliminated, distinct). Categorical
fact, enforced at construction. `≅` is not `=`. (D-repr.)

**T6. The labeled type `l: T` is the single fundamental type-former atom.** A record
field and a sum variant are the same construct; `,` combines them multiplicatively
(product), `|` additively (sum). One atom, two combiners. (D1.)

**T7. Sum construction is the labeled-value literal `(label = value)`.** Mirror of
the labeled-type former `(label: Type)`. `ok(5)` needs a callable injection, which
requires a special case (A4) — disqualified. (D6, D10.)

**T8. Branching is application of a handler record, not a `.` construct.** A handler
record is a function `Sum → C` (the exponent law `C^(A+B) = C^A·C^B`), so match is
*application*: `sum |> handlers` or `handlers(sum)`. `.()` was killed (D9) — reusing
`.` for match feeds the sum outward as an argument, which `.` (inward projection)
cannot mean. `if`/`match`/`is`/`ret`/`try` are not keywords. (D9.)

**T9. Projection is one operation across values and types — and only projection.**
`record.x` and `Point.X` are the same `.`, one floor apart. `.` is projection only
(member or module child), not match, not reverse-apply. `.arm?` keeps `.` because it
reads the value's own label (inward, projection-like). (D5, D9.)

**T10. The compile-time type evaluator is the value evaluator.** Directly from A6 —
one engine for type- and value-expressions; self-hosting reuses it. (D4.)

**T11. Traits are declared record types, structurally verified at impl sites.** A
trait is a product of labeled function types; an impl `(…): Ord(Int)` must name a
declared type and structurally unify. Shape-recognition-as-category is the
`single_variant_decl` sin (A4); an undeclared trait that checks clean is smuggled
nominalism. (D3.)

**T12. A type variable is PascalCase, declared by `@`, constrained by `&`.** (A3 +
A4: a free PascalCase name that names no declared type must not silently become a
variable.) `@` is the one universal binder (Π); `&` constrains it. *(Surface not yet
built — the checker still uses the free-PascalCase rule.)*

**T13. `|>` is a hole, not a derived construct.** Pipe feeds a value outward; `.`
reads inward — opposite directions, cannot unify under `.`. Admitted as the one
non-derived convenience (left-to-right reading). This same directional argument is
why match rides `|>` (T8): the sum is the outward argument. So `|>` deliberately
carries the core sum-eliminator (A9). (D9.)

---

## Admitted holes

- **H1. `|>` pipe** — non-derived convenience (T13); deliberately carries match.
- **H2. `List` primitive** — dissolving into `nil | cons` needs recursive-type
  equality; kept primitive for now.
- **H3. `Fn` type** — higher-order params annotate `f: Fn`, treated as
  compatible-with-anything; a real function type or an explicit hole, undecided.
- **H4. Fuel-bounded decidability** — full-B lets a type expression loop; a
  `MAX_DEPTH` guard degrades to `Unknown` (sound-ish, not complete).
- **H5. Solver-proven refinements (Tier B)** — refinement types `(Int & n > 0)`
  are intended gradually (check at the value→type seam; runtime-check what isn't
  comptime-known — D12 Tier A). *Proving* predicates survive operations and eliding
  the checks (`Odd + Odd ⟹ Even`) needs an SMT solver — an accepted unbuilt hole.
  The seam is an implementation gap behind shared syntax, never reserved surface
  syntax. (D12.)

---

## Open roots (the backlog that matters)

- **Sum-dissolve C4** — remove the last `Tagged`/`Ctor` machinery (unblocked by D8).
- **D-set** — product set-semantics: order-independent labeled equality, duplicate-
  label/duplicate-type rejection, `.Int` by-type selection replacing positional
  `.0`. Needs the runtime product model.
- **`@`/`&` generics surface** (T12) — the checker's free-PascalCase rule is the
  interim; `@`-declared parameters + `&`-constraints are the target. HKT is `@`
  binding a `Type -> Type` param; dependent types `@` binding a value — one binder,
  a checker dial for which kinds it accepts. (See CONCEPTS.md for the full ladder.)
- **Self-host** — lexer then parser in al (`Str -> List(Token) -> AST`); the
  north-star that earns v1.0. Backend stays Rust.
- **Compile target** (A8) — undecided, deferred until the semantics land.
