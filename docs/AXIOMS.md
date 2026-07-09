# al — axioms and theorems

Foundational laws (asserted) and their consequences (derived). Cross-references
point to DECISIONS.md for depth; do not relitigate settled entries.

---

## Axioms

Taken as given — design commitments the system is built on.

**A1. One algebra spans all floors.**
`+ * ^` on values mirror `| , ->` on types by cardinality: `|A|B| = |A| + |B|`,
`|A,B| = |A| * |B|`, `|A->B| = |B|^|A|`. The operators are floor-independent.

**A2. `:` means "has type". `=` means "has value". Uniformly, everywhere, no exceptions.**
A binding is `name = expr`; a type ascription is `expr: Type`; a record field is
`label = value`; a type field is `label: Type`. These never overlap, never
conditionally swap roles.

**A3. Casing is a tier law.**
`PascalCase` = type position; `snake_case` = value position. A lowercase name in
type position is a type error. A PascalCase binding holds a type-value. The tier
is the only permitted signal for infer-vs-apply (`@` params). (See CONCEPTS.md,
STYLE.md.)

**A4. Zero special-casing in principle.**
A construct's meaning must not depend on the height/case of an operand or the
syntactic shape of a neighbor. Any rule that fires on "the LHS is PascalCase" or
"the RHS looks like a product of functions" violates this axiom. (Author's words:
"I just want something that does not require special casing in terms of code, at
least not in principle.")

**A5. Structural identity — equal structure = equal identity, at every height.**
`x = 5` and `y = 5` are indistinguishable. `Point = (Int, Int)` and
`Pair = (Int, Int)` are the same type. A declared name is a transparent alias,
never a fresh identity. Nominal identity is a future explicit opt-in brand, not
the default.

**A6. Full B — a type is a first-class value produced by the one evaluator.**
There is no separate type language. Generics, traits, type functions, and
parameterized types fall out of ordinary functions and values operating on
type-values. The compile-time type evaluator *is* the value evaluator run at
compile time — one engine. (See D4.)

**A7. Phase-separation invariant (load-bearing constraint of A6).**
A type-value may occupy only compile-time positions (type annotation, PascalCase
module-scope binding, comptime-parameterized argument). It must never appear as a
runtime list element, map value, or any position reachable via a runtime-varying
index. The backend erases every type-value before codegen. Break this and A6
degrades to runtime RTTI — incompatible with native compilation. (Verified, D4.)

**A8. Interpreted is not assumed permanent — but the compile target is open.**
The tree-walker is the reference semantics; the VM is a parity oracle. Architecture
must not bake in "interpreted forever". *Which* compiled target (wasm-gc, native,
self-hosted) is an open endgame direction, deliberately undecided while the language
is still landing — committing a backend before the semantics are settled is the
inversion APPROACH warns against. Feasibility of compiling full-B natively is argued
in D4; the *commitment* to a specific target is not yet made.

**A9. Holes are explicit, named, and last-resort.**
When an axiom is fundamentally incompatible with a real-world need, a hole is
permitted — but only after derivation genuinely fails, never because the derived
answer is more work. Every hole is recorded as "not derived; here for reason R."
(See APPROACH.md.)

---

## Theorems

Derived — what the axioms force. Each states the claim and the axiom(s) it follows from.

**T1. A labeled type `l: T` is distinct from `T`, isomorphic to `T`, with no subtyping.**
Derived from A5 (the label is part of the structure, so `l: T ≠ T`) and A4 (al's
backbone is Fω, which has no subtyping — introducing it would be an undeclared
departure). The `T` comes out only by explicit projection (`.l`), never implicit
coercion. CONCEPTS.md §2 "a brand is a one-way subtype" contradicts this — it is
wrong; see D1.

**T2. Constructors are lowercase values.**
The injection `T → Sum` is a function from a type to a sum — it is a *value*, so
it is `snake_case`. Derived from A3 (casing is a tier law: values are lowercase)
and D1 (a sum variant is a labeled type whose constructor is the injection). This
*derives* the constructor-casing rule; it is not ad-hoc.

**T3. `=` is case-uniform — no LHS-case reinterpretation.**
`name = expr` evaluates `expr` and binds `name`, regardless of `name`'s casing.
Directly forced by A2 (`=` means one thing) and A4 (meaning must not depend on
the LHS's case). The former `single_variant_decl` parse-time rewrite violated
both; it is deleted. (D2.)

**T4. Sum-ness lives in the RHS `|`, never in the binder's case.**
A one-variant sum has no literal until types are evaluated values — there is
nothing for `|` to separate. Forced by T3 and A4. The interim nominal wrapper is
a one-field product brand `Id = (wrap: Int)`, which is parseable, structurally
sound (T1), and forward-compatible. (D2.)

**T5. ∏{x} ≅ ∐{x} — a one-member product and one-variant sum are isomorphic to the bare atom.**
A categorical fact, not a collapse: `Product([t])` normalizes to `t` (projection-
eliminated, matches the bare atom); `Sum([t])` never normalizes (match-eliminated,
distinct representation). The asymmetry is enforced at construction. (D-repr,
adversarially verified — the ≅-vs-= distinction was caught and corrected in review.)

**T6. The labeled-type `l: T` is the single fundamental type-former atom.**
A record field and a sum variant are the *same construct*. `,` combines labeled
types multiplicatively (product); `|` combines them additively (sum). Forced by D1
cascade: one atom, two combiners.

**T7. Sum construction is the labeled-value literal `(label = value)`.**
Mirror of the labeled-type former `(label: Type)` — derived from D1 (`=` fills a
value, `:` ascribes a type). `ok(5)` requires a callable injection, which only
works by adding a special case (sibling-injection or name-resolution magic); that
violates A4. Disqualified. (D6.)

**T8. Branching is application of a handler record, not a `.` construct.**
`A | B -> C ≡ (A -> C) , (B -> C)`: a function from a sum *is* a product of
handlers. Forced by A1 (the exponent law `C^(A+B) = C^A · C^B`). A handler record
being a function `Sum -> C`, match is ordinary *application* — idiomatically the
subject-first pipe `sum |> handlers`, or plain `handlers(sum)`. `if`/`match`/`is`
are not keywords. `.()` is NOT the syntax: reusing `.` for match would be reverse-
apply wearing projection's glyph (the sum is fed outward as an argument, not read
inward). Match therefore rides `|>` (H1) deliberately — see D8, and A9 (derivation
of a left-to-right sum eliminator fails without a hole or reverse-apply sugar).
(CONCEPTS.md, STYLE.md, D8.)

**T9. Projection is one operation across values and types — and only projection.**
`record.x` (value member) and `Record.X` (type member) are the same `.` operator,
applied at different tiers. Forced by A1 and A3. `.` is **projection only** — a
product member or module child; not match (that is application, T8) and not
reverse-apply (that is `|>`). `.arm?` keeps `.` because it reads the value's own
label (inward, projection-like), not an external handler. UFCS is removed. Type-
position projection (`.Type`) waits on the structural runtime model (D-set,
deferred — forward-compatible).

**T10. The compile-time type evaluator is the value evaluator.**
Directly from A6 (full-B). One engine evaluates both type-expressions and value-
expressions; self-hosting reuses it. This collapses the need for two separate
interpreters. (D4, verified.)

**T11. Traits are declared record types — structurally verified at impl sites.**
A trait is a `Product` of labeled function types; an impl ascription `(…): Ord(Int)`
must name a *declared* type and structurally unify with its shape. Forced by A5
(structural identity) and A4 (shape-recognition-as-category is the same sin as
`single_variant_decl`). An undeclared trait that checks clean by checking nothing
is smuggled nominalism. (D3.)

**T12. A type variable is PascalCase, declared by `@`, constrained by `&`.**
Forced by A3 (PascalCase = type tier) and A4 (a free PascalCase name in type
position that names no declared type must not silently become a variable — that is
shape-keyed meaning). `@` is the one universal binder (Π); `&` constrains it.
(APPROACH.md, LADDER.md §6.5.)

**T13. `|>` is a hole, not a derived construct.**
Pipe feeds a value *outward* as an argument; `.` projection reads *into* a value
by its own structure — opposite directions, so the algebra cannot unify them under
`.`. `|>` is reverse-application sugar admitted as the one non-derived convenience
(left-to-right readability). Derived to be irreducible, then cut deliberately. This
same directional argument is why match (application of a handler record) is `|>`,
not `.` — the sum is the outward argument. So `|>` carries the core sum-eliminator
by design (T8, D8). (APPROACH.md, CONCEPTS.md.)

---

## Admitted holes (not axioms, not theorems — explicit exceptions)

**H1. `|>` pipe.** Non-derived convenience; see T13. Deliberately carries the core
sum-eliminator: match is `sum |> handlers` (application of a handler-function),
since a left-to-right sum eliminator does not derive without a hole (T8, D8, A9).

**H2. `List` as a primitive type.** Dissolving `List` into `nil | cons: (A, List(A))`
requires recursive-type equality — a separate task. Kept primitive. (D-repr
sub-fork.)

**H3. `Fn` nominal hole.** Higher-order parameters annotate `f: Fn`, treated as
compatible-with-anything. Either a real function type or an explicit hole — not
yet decided. (APPROACH.md TODO.)

**H4. Fuel-bounded decidability.** Full-B makes type expressions call the
evaluator; a looping type expression could hang the checker. A `MAX_DEPTH` guard
degrades to `Unknown` rather than hanging — sound-ish, not complete (deeply
recursive but valid type expressions get rejected). Totality checking is the
nicer long-term target. (D4.)
