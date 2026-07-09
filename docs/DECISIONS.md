# Autonomous session — decision log

A running, timestamped-by-commit log of every design fork resolved during the
unsupervised run on `experiment/structural-types-autonomous`. Each entry:
**the fork → the derivation → the adversarial check → the ruling → confidence.**
Written so the decisions can be audited by *why*, not just *what*. The method is
APPROACH.md's: derive from axioms first, cut a hole only when forced, and treat
my own conclusion as a suspect until independent agents fail to refute it.

## D4 — FULL B: types are first-class structural values (DEFINING COMMITMENT)

**Decided by the author.** al commits to **full B**: a type expression evaluates
via the *same evaluator* as ordinary values, producing a value that happens to be
a type. There is no separate type-language — generics, traits, modules,
parameterized types (`Result(Int)`) all fall out of ordinary functions and values
operating on type-values. This is what makes the mirror thesis (`| , ->` = `+ * ^`)
*literally true* rather than an analogy: they are the same operators at two heights
because there is one height.

**Non-negotiable constraint it must respect:** al compiles to **native machine
code** (no interpreter in the shipped artifact, no GC-boxed runtime type info).
Full-B and native compilation are *orthogonal* — the enemy of compilation is not
"types are values" but *lost phase separation* (not knowing statically when a
computation runs). Prior art proving coexistence: **Zig** (comptime types → LLVM,
tightest native code), **1ML** (first-class types → Fω elaboration → erased),
**Idris** (fully dependent → erasure analysis → native).

**The load-bearing invariant — ADVERSARIALLY VERIFIED (panel, 82%, "yes-with-
invariant").** Phase separation: a type-value may occupy only *compile-time
positions* — a type annotation, a PascalCase module-scope binding, or a comptime-
parameterized function argument. It must NEVER appear as a runtime list element,
map value, sum-constructor payload, or any position reachable via a runtime-varying
index. The casing law (PascalCase = type) is the syntactic anchor; the checker
enforces the boundary by rejecting a type-value that flows into a runtime slot.
The backend then unconditionally **erases** every type-value before codegen — no
type descriptor survives. This is structurally identical to Zig's `comptime`
invariant. Break it and full-B degrades to Idris (types are live runtime heap
values → needs RTTI → contradicts the no-boxed-runtime-type-info constraint). The
panel could not break full-B under this invariant; the breaking programs it found
(`kinds = [Int, Str]` stored + runtime-dispatched) are *exactly* the ones the
invariant forbids.

**The gift (confirmed):** the compile-time type evaluator *is* the value evaluator
run at compile time — one engine. Self-hosting reuses a single evaluator. Full-B
*collapses* two engines into one.

**Two decisions it FORCES (from the verification):**
1. **Decidability = fuel-bounded, forced NOW (not later).** Full-B makes
   `type_of_annotation` *call the evaluator*, so a looping type expression
   (`omega = (T) -> T(T)`) could hang the checker. The existing `MAX_DEPTH`
   guard `bail!`s (unrecoverable); before full-B lands, wire the depth-exceeded
   path to emit `TypeError("type expression exceeded evaluation depth")` +
   degrade to `Unknown`. Totality checking is the nicer long-term target; fuel is
   the sufficient safety net to ship. Cost: checker is sound-ish, not complete
   (deeply-recursive-but-valid type exprs get rejected) — acceptable pre-lockdown.
2. **Representation = a dedicated `Value::Type(types::Type)` variant.** NOT plain
   `Record`/`Ctor`: `Type::Var("A")` (a generic) and `Ctor("A")` would both be
   `Ctor("A")` at the plain-value level — generics couldn't round-trip. Dedicated
   variant is lossless; eval and the checker already share `types::Type` (it is
   `pub`), so zero new coupling. Keep the existing `Value::Sum(Vec<String>)` for
   now (it is a partial tag-name-only type-value); add `Value::Type` alongside to
   not disturb the 79 tests.

**Honest cost (accepted):** generic containers are monomorphized, not runtime-
parameterized (`kinds = [Int, Str]` illegal — use a user-defined sum, as every
systems language forces); type functions are compile-time only; the phase boundary
needs a real kind distinction (`Type::Kind` replacing the `"Fn"|"Type" => Unknown`
gap at types.rs) and confusing errors if the boundary is fuzzy. The mirror thesis
survives *syntactically*; semantically, type-level functions carry a phase +
termination constraint value-level ones don't. Full-B is sound given the
invariant — not free.

**Smallest first step (when building resumes):** add `Value::Type(types::Type)`;
change the `Expr::Ascribe` eval arm so a bare type expression (`Point = (x: Int,
y: Int)`) *evaluates* to `Value::Type(...)` instead of crashing on "unbound
variable x". One variant, one arm, one test, zero changes to the 79. Immediately
unblocks declaring `Ord`/`Point` in the tour. Full staged plan: KEYSTONE.md.

---

## At-a-glance (current state — read AXIOMS.md for the laws, this log for the why)

On `master`, both backends green (80 tests), clippy/fmt clean.

**Shipped:**
- **`=` is case-uniform** (A1) — no `single_variant_decl`. [D2]
- **Structural type identity** (A4) — no nominal `Named`; `Point ≡ Pair` by
  shape, sums and product brands. [D-repr, D3]
- **Bool dissolved** to `true | false` (one identity model).
- **Traits are declared, structurally-checked record types**; undeclared gradual.
  [D3]
- **Control flow has no keywords, and match is application** — `ret`/`if`/`else`/
  `is`/`match`/`try` all removed; `.()` killed too (D9). A handler record is a
  function `Sum -> C`, so match is applying it: `sum |> handlers`. `.` is
  projection-only. Propagation is `.arm?` (reads the value's own label, keeps `.`;
  `tail_tags` deleted). `?` is the only control glyph. [D7 C3, D9]
- **Full-B stage 1** — a type expression evaluates to `Value::Type`; `.Type`
  projection works (`Point.x` → `Int`). [D4, D5]
- **Sum-dissolve C0–C3** — construction is the labeled-value literal `(ok = 5)`;
  `ok(5)` retired at runtime (checker still types it, dormant, until it learns
  `(ok = 5)`); `Expr::Sum` binds nothing, registers no tail (A3 dead). `.arm?`
  replaces `try`; `tail_tags`/`register_tail`/`is_tail` deleted. `compatible`
  gained injection (`(ok = 5): Result` checks, bogus variant caught). [D6, D7]
- **6 soundness bugs** an adversarial review caught. [R1]

**Design settled + adversarially refuted:** D1, D-repr, D2, D3, D4, D5, D6, D7, D9
— each survived a panel; where my reasoning was unsound or a proposal throwaway,
the correction is recorded in place.

**Open / next:**
- **D7 C4** — dead-code sweep: remove `Value::Tagged`/`Ctor`, fold `Value::Sum`
  into `Value::Type`. Gated on D8. (KEYSTONE.md stage 3.)
- **D8 (PARTLY RULED)** — undeclared PascalCase `Foo` → **error** (author ruled:
  a name with no structure is a brand-without-structure, forbidden). Open: which
  primitive names resolve as type-values in value position; what `kind` returns
  (punted — wants a panel). `Foo(5)` → error follows. Unblocks C4.
- Deferred: D-set (product set-semantics, `.Int` selection), the `@`/`&` generics
  model (checker still uses free-PascalCase), `Fn`/`List`/`Char` holes.

---

## D1 — What is a labeled type `l: T`? (the keystone-under-the-keystone)

**Fork.** Is `l: T` a subtype of `T` (implicit label-strip coercion, per
CONCEPTS.md:30 "a brand is a one-way subtype"), or a *distinct* type isomorphic
to `T` with only *explicit* projection (per the keystone "labels carry meaning,
NOT subtyping")? The two are in direct contradiction in the current docs.

**Derivation (Fω, al's stated backbone).**
- `|l: T| = |T|` — the map `v ↔ (l = v)` is a bijection. So `l: T` is *isomorphic*
  to `T`, but the label is part of the structure ⟹ *not identical*: `l: T ≠ T`.
- **The formal kill for coercion: al's backbone is System Fω, which has _no_
  subtyping.** Subtyping is F<: — a strictly heavier system (variance, join/meet,
  undecidable inference under bounded quantification) al never claimed and whose
  machinery contradicts "minimal, structural, no special-casing." Introducing it
  would be an *undeclared break from the foundation*, not a derivation. One
  premise, done.
- The ergonomic kill (secondary, and labeled as ergonomic): implicit
  `(x: Int) → Int` does not generalize — `(x: Int, y: Int) → Int` has no canonical
  projection (which field?). Coercion looks sane only in the degenerate one-field
  case; it breaks the moment products exist.
- Steelman for coercion — units-of-measure (`celsius(20) + celsius(5)` without
  projecting). But units-of-measure (F#) *preserves* the unit through arithmetic
  (`celsius + celsius = celsius`, `celsius + fahrenheit` = error); it never
  *strips* it. That is the opposite of coercion, and a richer separate feature.
  Plain subtyping gives neither safety nor the unit algebra. Steelman collapses.

**Ruling.** `l: T` is a **distinct type, isomorphic to `T`, with NO subtyping.**
The `T` comes out by **explicit projection** (`.l`, or `.T` when unlabeled),
never implicit coercion. CONCEPTS.md:30 is wrong and must be rewritten.

**Cascade — what D1 forces, all derived from one construct:**
- **The labeled type `l: T` is al's single fundamental type-former atom.** A
  record field (`x: Int`) and a sum variant (`circle: Int`) are the *same*
  construct. `,` combines labeled types multiplicatively (product); `|` combines
  them additively (sum). Maximal cohesion — one atom, two combiners.
- **A value of `l: T` is `(l = v)`.** Construction `circle(5)` is sugar for the
  injection; `circle` as a function is `T → Sum`, a *value* ⟹ **lowercase**.
  This *derives* the constructor-casing law the author flagged as previously
  ad-hoc — it is no longer asserted.
- **No collapse.** `Id = wrap: Int`; a value is `(wrap = 5)` ≠ `5`. Confirms the
  keystone by derivation.
- **The atom carries NO combiner** — the combiner is a property of a *collection*
  of ≥2 atoms (see the ∏{x}=∐{x} resolution below). Representation: an atom is
  `(Option<label>, payload)`; product and sum are `Vec<atom>` under different enum
  variants, and a 1-element product/sum *normalizes* to the bare atom.

**Adversarial check — three lenses tasked to refute. Result: survives-with-
amendment (synthesis confidence 87%). Each lens adjudicated on its merits, the
adversary included:**

1. **Type-theory lens — ACCEPTED, my derivation was unsound.** The step "equal
   cardinality + subtype ⟹ identity" is *false*: `Int <: Number` are equicardinal
   and distinct; width-subtyping `{x,y} <: {x}` is equicardinal under Cantor
   pairing yet strict. The *conclusion* (no subtyping) was right; the *proof* was
   wrong. Fixed above — the kill is now Fω-has-no-subtyping (one premise), and the
   multi-field-ambiguity point is demoted to an explicitly *ergonomic* argument.
   This is the "right answer via wrong reasoning is not acceptable" bar, applied.

2. **Coherence lens — RAISED a real question, proposed the WRONG fix; overridden
   with a derivation.** It argued: if an atom is `(label, payload)`, then a
   one-field product `circle: Int` and a one-variant sum `circle: Int` are
   structurally identical, forcing a collapse — so bake the combiner into the atom
   (`(combiner, label, payload)`) and *declare it a hole*. **Rejected.** The
   collapse it fears is a *theorem, not a bug, and needs no stipulation:**
   - ∏{x} ≅ ∐{x} ≅ x — a product of one object and a coproduct of one object both
     *equal* that object (a standard categorical fact). So at arity 1, product and
     sum genuinely coincide; there is nothing to distinguish, hence nothing to
     stipulate. A one-element product/sum *is* the bare labeled atom.
   - Its "forced collapse" conflates *multiple-inhabitation* with *type-identity*.
     `(circle = 5)` inhabits both `circle: Int` and `Shape` — exactly as `5`
     inhabits both `Int` and any superset. Different inhabitant *sets* ⟹ distinct
     types. No collapse.
   - At arity ≥ 2 the combiner is a syntactic node (`,` vs `|`) in the type tree,
     so product and sum are structurally distinct *automatically* — no hole.
   Resolution: the atom carries no combiner; ∏{x}=∐{x} is enforced as a
   *construction-normalization invariant* (build a 1-element Product or Sum → get
   the bare atom), making the theorem structural rather than a comparator hack.
   This is the payoff of judging the adversary and not just adopting it — the
   proposed combiner-triple was unnecessary machinery for a non-problem.

3. **Ergonomics lens — ACCEPTED as an honest caveat, not a refutation.** "No
   collapse ⟹ `.celsius` projection everywhere, and the type-safety payoff (a
   `circle` tag scoped to its declaring sum, no cross-sum collision) is
   *keystone-gated* — today's runtime still uses global string tags (FEATURES.md
   §Known Issues)." True. But this is the newtype tax — the *price* of the safety,
   not an argument against it — and the deferred payoff is something the keystone
   already owns. **Declared implementation gap:** until sum identity ships, D1's
   distinct-types guarantee is unenforced at runtime; the design is correct, the
   enforcement is future.

**Confidence (post-check).** 87%.

---

## D-repr — the structural `Type` representation

**Given.** D1: atom = `(Option<label>, payload)`; product/sum are collections of
atoms under distinct combiners; the atom carries no combiner; a 1-element
collection normalizes to the bare atom; identity is structural (no `Named`-by-
string). `Type` is fully encapsulated in `types.rs` — only `check_program`
crosses the module boundary, so this is an internal rewrite with a clean radius.

**What `Type::Named(String)` did (traced), and its structural replacement:**
- *declared sum* (`Result`, `Shape`) → its structure `Sum[..]`. A name resolving
  to a sum is looked up in an env and replaced by structure. Identity = structure.
- *brand* (`Circle = Int`) → under D1 this is `Sum[circle: Int]` (a 1-variant sum
  = the labeled atom), NOT `Int`. No longer `Named`.
- *opaque markers* `Fn` / `Type` → these are genuinely different: `Fn` is "some
  function, shape unknown" (a gradual function type) and `Type` is the *kind* of
  types (one level up). Neither is a labeled-type atom. They do NOT fold into the
  structural core; they stay as their own `Type` variants (`Fn` unified with the
  arrow type; `Type` is a kind, parked until the kind layer).

**The representation (derived):**
```rust
enum Type {
    Unknown,                       // gradual dynamic — compatible with anything
    Int, Float, Str, Bool, Unit,   // primitive atoms (see sub-fork below)
    List(Box<Type>),               // the one built-in container (see sub-fork)
    Fn(Box<Type>, Box<Type>),      // arrow; |B|^|A|
    Var(String),                   // ∀ type variable, PascalCase, unification slot
    Labeled(Option<String>, Box<Type>),  // THE atom: l: T (label may be absent)
    Product(Vec<Type>),            // A , B , …  — members are Labeled or bare
    Sum(Vec<Type>),                // A | B | …  — members are Labeled (variants)
}
```
- **Product/Sum hold `Vec<Type>` whose members are normally `Labeled`.** An
  unlabeled product member is a bare `Type` (or `Labeled(None, T)` — normalized to
  bare). Structural identity = derive `PartialEq`/a structural `equal`, recursing.
  `Named`-by-string is gone; two structurally-equal types are equal, period —
  this is A4's fix, falling out of the representation for free.
- **Normalization invariant (the ∏{x}=∐{x} theorem, enforced at construction):**
  `Product(vec![t])` and `Sum(vec![t])` both reduce to `t`. A constructor
  `labeled_collection` enforces it so no comparator special-case is needed. This
  is why `Id = wrap: Int` is *both* the one-field product and the one-variant sum
  and they coincide — exactly D1's cascade.
- **Order/duplicates (products are sets — CONCEPTS "Products are sets of types"):**
  structural equality on `Product` must be **order-independent and duplicate-
  rejecting** for the *labeled* case; an all-unlabeled product compares
  positionally (a tuple). Duplicate labels illegal; duplicate unlabeled types
  illegal (`(Int, Int)` — no unique `.Type` selector). This is A5/A6. **DEFERRED
  within this task to a follow-up (D-set)** — it needs the projection/`.Type`
  design, and the enum above is forward-compatible with it. Flagged, not smuggled.

**Sub-fork (D-repr-a): how far do the primitives dissolve?**
- *Position A — keep `Int/Float/Str/Bool/Unit/List` as dedicated variants.*
  Bool is *morally* `true | false` and List *morally* `nil | cons: (A, List(A))`,
  but the algebra treating them as sums buys nothing the checker uses today, and
  costs real machinery (recursive-type equality for List, literal-pattern handling
  for Bool). Pragmatic, matches the current runtime.
- *Position B — dissolve Bool → `Sum[true, false]`, keep Int/Float/Str/List
  primitive.* More algebraically honest (Bool stops being special), and it makes
  `cond.(true = …, false = …)` type-check against the actual sum. List/Int stay
  primitive (dissolving List needs recursive types = a separate large task).
- **Ruling: Position B, but STAGED — land the enum with primitives intact first
  (A1/A4 fix, zero behaviour change), then dissolve Bool as a separate derived
  step.** Reason: A1/A4 are the keystone's load-bearing fixes and must land on a
  green tree with minimal blast radius; folding Bool in the same change couples an
  algebra-purity improvement to a structural-identity bugfix, violating "split
  unrelated changes." Bool-dissolution gets its own derivation + check.

**Adversarial check — three targeted attacks. Result: survives-with-amendment
(synthesis 91%), after TWO fatals were fixed and one of my own errors was caught.**

**⚠ Self-error caught by the panel (recorded deliberately).** In D1 I rejected
the coherence lens's "combiner-in-atom" fix by asserting `∏{x} ≅ ∐{x} ≅ x`, then
using that isomorphism as *identity* to claim a 1-element product and a 1-element
sum *coincide as the same type*. The `≅` is true; the `=` is false. **This is the
exact ≅-vs-identity conflation the type-theory lens corrected me on in D1's
subtyping argument — re-committed one decision later.** The panel's refutation:
a 1-variant sum value is `wrap(5)` (a `Tagged`, eliminated by *match*); a 1-field
product value is `(wrap = 5)` (a `Record`, eliminated by *projection*). Different
representation + different eliminator ⟹ distinct types, isomorphic but not equal.
Correction below. The combiner-in-atom *triple* is still correctly rejected — the
combiner lives in the `Sum`-vs-`Labeled` enum variant, not a field on the atom.

**FATAL 1 (fixed) — the checker's registration maps keyed on the sum's name
string.** `impls: (Trait,TypeName)→impl`, `head_payload: SumName→payload`,
`tag_type → Named(name)`, `require_impls` extracting a string key. Deleting
`Named` orphans all four: a structural `Sum[..]` hits the `_ => continue` arm, so
coherence checks silently pass, `try` always yields `Unknown`, etc. **Clean
structural fix (no hybrid name-carrier — my pre-derived Option B, panel-
confirmed):**
- `declared_types: HashSet<String>` → `HashMap<String, Type>` (store the built
  `Sum[..]`/product structure at `register_sum`).
- `impls: HashMap<(String,String),String>` → `HashMap<(String, Type), String>`
  (resolve the AST tag-arg through `declared_types` at registration; fall back to
  `Unknown` = gradual if undeclared).
- `head_payload: HashMap<String,Type>` → `HashMap<Type, Type>` keyed on the full
  structural sum. `register_sum` runs before `register_impl` already, so ordering
  holds.

**FATAL 2 (fixed) — Sum normalization.** See the self-error above. Ruling:
`Product(vec![t]) → t` (a 1-tuple *is* its element; projection-eliminated, matches
the bare atom). `Sum(vec![t])` **never** normalizes (match-eliminated, distinct
representation). Asymmetric, enforced in the construction `normalize` fn.

**Gradual-fallthrough sites (accepted, must be explicit not silent):** every arm
matching `Named(_)` as gradual (`Neg`, `Apply`-callable, `infer_if` branch-guard,
`infer_bin` numeric) → replace with `Sum(_) | Product(_)`. One behaviour change is
*more correct, not a regression*: a branch returning a sum vs a branch returning
`Int` now errors where `Named` used to suppress it — structural types *should*
catch that. Noted, kept.

**Bool staging — confirmed HONEST / zero-behaviour-change.** The `Dot` arm gates
on `recv == Record(_)`; a Bool receiver fails that regardless of whether Bool is a
primitive or a sum, falling to `Unknown`. The `Apply(Record)` arm returns
`Unknown` unconditionally. So `cond.(true=…,false=…)` is untyped-dispatch *today*
and stays exactly that under staging — the gap pre-exists, is not widened. Bool
dissolution is a clean separate later step.

**Fn / Type opaque markers:** with `Named` gone, bare `Fn` and `Type` annotations
→ `Unknown` (gradual). The `Fn`-nominal-hole is already a flagged TODO; parking
`Type` until the kind layer. Not smuggled — logged.

**Also removed: `Type::Record`.** It folds into `Product(Vec<Type>)` with
`Labeled` members — a record field and a product member are the *same construct*
(D1's cascade). `records_compatible`/`unify`/`apply_subst` port to `Product`.

**Deferred, flagged (D-set):** product set-semantics — order-independent labeled
equality, duplicate-label rejection, `(Int,Int)` illegal (no unique `.Type`
selector). Needs the projection/`.Type` design; the enum is forward-compatible.

**Final representation (for the log):**
```rust
enum Type {
    Unknown,                              // gradual
    Int, Float, Str, Bool, Unit,          // primitive atoms (Bool dissolves later)
    List(Box<Type>),                      // one built-in container
    Fn(Box<Type>, Box<Type>),             // arrow
    Var(String),                          // ∀ variable (PascalCase unification slot)
    Labeled(Option<String>, Box<Type>),   // THE atom: l: T
    Product(Vec<Type>),                   // A , B , …   (normalize [t] → t)
    Sum(Vec<Type>),                       // A | B | …   (NEVER normalize)
}
```

**Confidence (post-check).** 88%. Raised from 70 — the two fatals are fixed and
mechanism-verified; the residual gap is D-set (deferred, forward-compatible) and
the scope of the maps refactor being larger than "delete Named."

---

## D2 — what does `Foo = <expr>` mean when `Foo` is PascalCase? (root of A1)

**Fork.** The parser's `single_variant_decl` fires on a PascalCase LHS: if the
RHS is variant-shaped (`bar` or `bar: Int`, no `|`), it rewrites the binding into
a one-variant `Sum`. This is a **parse-time reinterpretation keyed on LHS case** —
the A1 incoherence. Concretely `n = 42; Bar = n` prints `n`: the value 42 is
dropped and `Bar` becomes `Sum[n]`. `=` means two different things by LHS height.

**Empirics first (theory-free):** `single_variant_decl` is used **nowhere** in
`std` or the tour — grep finds zero single-variant PascalCase decls in real code.
It is exercised only by tests. So the blast radius of changing it is tests only.

**Options.**
- **A — status quo.** Keep the case-keyed rewrite. Rejected: it *is* A1.
- **B — `=` is uniform; drop the rewrite entirely.** `Foo = bar: Int` evaluates
  its RHS like any binding. But then what is `bar: Int` as a *value* expression?
  Today `bar` is an unbound `Var` → `Ctor("bar")`, and `: Int` ascribes it. So
  `Foo = bar: Int` would bind `Foo` to the constructor value `bar` — NOT a type.
  You could no longer declare a one-variant sum without a `|`.
- **C — `=` is uniform; a sum needs an explicit sum former.** Multi-variant
  already requires `|`. Make one-variant explicit too — a *trailing* `|`
  (`Foo = bar: Int |`) or a leading one (`Foo = | bar: Int`), or simply "there are
  no one-variant sum literals; write the product brand `Foo = (bar: Int)` and, if
  you truly need a distinct one-variant sum, it falls out of the types-as-values
  work later." The point: the sum-ness comes from the *syntax of the RHS*, never
  from the *case of the LHS*.

**Derivation.** Axiom 2: `=` means "has value," one meaning. Axiom 5: no special-
casing in principle. The case-keyed rewrite violates both — the LHS case is
metadata the RHS's *meaning* must not depend on. So the rewrite must die (kills
A1, A2-in-part, A3). That is forced. What is NOT forced is *how a one-variant sum
is spelled* once the crutch is gone — that is a surface-syntax choice, and it
should be decided by "sum-ness lives in the RHS," not smuggled back via case.

**Ruling (proceeding autonomously; flagged as author's-loop-worthy).**
- **Kill `single_variant_decl`.** `=` is uniform: a `Name = expr` binding
  evaluates `expr` regardless of `Name`'s case. (A1 dies.)
- **A bare `Foo = bar: Int` (no `|`) now means what it says:** bind `Foo` to the
  value `bar` ascribed `Int`. Under the casing law a PascalCase binding *should*
  hold a type, so a lint later flags "PascalCase bound to a non-type"; but that is
  a *lint*, not a parse-time meaning change. The runtime is uniform.

**Adversarial check — three angles. The kill SURVIVES unanimously; my leading-`|`
replacement was REFUTED and I changed my mind. Synthesis 82%.**

- **The kill is forced and safe.** Verified by tracing every downstream path
  (eval `Expr::Sum`, vm `make_sum`, checker `register_sum`): all are variant-
  count-agnostic, so a one-variant `Expr::Sum` is handled identically to multi-
  variant. Blast radius = tests only (`single_variant_decl` has one call site,
  zero corpus use). `n = 42; Bar = n` binding `Bar = 42` is the correct uniform
  result.
- **Leading-`|` is REJECTED — it is throwaway, the category the author forbids.**
  The decisive argument (angle 2; even the dissenting angle conceded the
  mechanism): al's `|` is strictly *infix* (a separator); a *leading* `|` invents
  a new unary-prefix role that does NOT fall out of the existing `sum()` grammar.
  It has **no value-level mirror** (the mirror pairs type-`|` with value-`+`;
  there is no unary-`+`-as-sum-former), so `| x` has no axiomatic home. And under
  the types-as-values endgame the one-variant sum literal becomes bare
  `Foo = bar: Int` (RHS structurally evaluated) — so leading-`|` would be ripped
  out later. A committed throwaway sigil is worse than no feature.
- **Corrected ruling — no one-variant sum literal, deliberately.** Kill
  `single_variant_decl`; `=` is uniform. There is **no** one-variant sum literal
  until the keystone (types-as-evaluated-values) ships — at which point bare
  `Foo = bar: Int` becomes it, for free, with no sigil. The interim bridge for a
  one-field nominal wrapper is the **one-field product** `Foo = (bar: Int)`:
  already parseable, structurally sound (D1: `bar: Int ≠ Int`), forward-
  compatible. This is a *deliberate gap*, recorded as such — not an oversight.
- **Precedent confirms:** Haskell `newtype`, OCaml `type` (leading `|` is
  stylistic-only), Rust `enum` — all put sum-ness in the *RHS former*, none key
  on the binding-name's case.

**Consequence for tests.** The single-variant-sum tests (`Id = wrap: Int`,
`Foo = bar: Int`) migrate — the no-collapse property (D1) is demonstrated with a
*two-variant* sum (unambiguous) instead.

**Confidence (post-check).** 82%. The kill is ~99%; the residual is that "no one-
variant literal" is a UX gap some may dislike — but it is the only non-throwaway
option, so it stands until the keystone.

---

## A-cluster status check (after A1, A4, Bool, Named)

Honest audit of what the keystone cluster (A1–A6) looks like now, so the next
session knows exactly what is done vs diagnosed-but-deferred. No claiming a fix
that isn't real.

- **A1 — `=` case-keyed. FIXED.** `single_variant_decl` killed; `=` is uniform.
  Regression guard: `binding_is_case_uniform`.
- **A4 — nominal `Named`-by-string identity. FIXED for sums.** Structural `Type`;
  a declared name resolves to structure. Guard: `checker_structural_sum_identity`,
  `checker_labeled_type_no_collapse`. **NOT yet for product brands** — product
  type-declarations aren't registered as `declared_types` (only sums are), so a
  `Point` annotation is still gradual. Gated on A2/A3's root below.
- **Bonus — Bool dissolved, `Named` deleted, `Type::Record` folded into
  `Product`.** One identity model for Bool; structural core is `Labeled` +
  `Product` + `Sum`.
- **A2 — `:` means variant-introduction vs has-type. DIAGNOSED, NOT FIXED.**
  Inside an `Expr::Sum` variant list, `ok: Int` parses as `Variant{tag,payload}`,
  a *different* parse-time meaning of `:` than ascription's `Ascribe`. Under D1
  they are the *same* construct (`Labeled(ok, Int)`), so `:` should be the one
  labeled-type former everywhere. Fixing it means the sum *literal* `a | b` must
  become `|` applied to two labeled-type values built by `:` — i.e. `Expr::Sum`
  dissolves into ordinary operator application. That is the types-as-values
  keystone.
- **A3 — one `=` binds N sibling names. DIAGNOSED, NOT FIXED.** Declaring
  `Result = ok: Int | err: Str` injects `ok`, `err` AND `Result` into scope from
  one `=`. Under types-as-values the RHS is a sum *value* and the constructors
  are injections *out of it* (`Result.ok`), not independent siblings. Same root
  as A2.
- **A5/A6 — product set-semantics / duplicate labels. DEFERRED (D-set).** Needs
  the `.Type` projection design. Enum is forward-compatible.

**The remaining root (A2+A3+product-A4+A5/A6) is ONE change: sum/product literals
become evaluated structural type-values, so `|`, `,`, `:` are real operators and
`Expr::Sum`/the parse-time forms dissolve.** This is the large "types are
evaluated values" keystone the author explicitly wants to be in the loop on
(value-representation change across parser+eval+vm). The autonomous run has taken
every forced, safe, high-confidence step *up to* that boundary — A1 and A4(sums)
are the load-bearing bugfixes, done and guarded — and correctly stops short of
ramming the representation change through unsupervised. Next session: design that
change with the author, using D1/D-repr/D2 as the settled foundation.

---

## D3 — traits are declared, structurally-checked record types

**The hole (real, confirmed).** `int_ord = (...): Ord(Int)` registers an impl, but
`Ord` is defined *nowhere*. The ascription conjures a trait from the name. Empiric:
a typo `Odr(Int)` checks clean; an impl with wrong fields (`wrong = ...`) checks
clean. Nothing is verified. This is smuggled nominalism that "works" by checking
nothing — flagged in APPROACH as the trait/Fω-honesty hole.

**Independence check.** The *runtime* evaluation of a product-type literal is
keystone-entangled (`Point = (x: Int, y: Int)` doesn't evaluate — `Var("x")` is
unbound). But the *checker's* registration of a declared type is not: the checker
reads structure from the annotation via `type_of_annotation` without running it,
exactly as the impl registry is already checker-only. So D3 (and the checker side
of product-A4) is genuinely keystone-independent.

**Derivation.** A trait is "a record of function signatures" (Wadler-Blott
dictionary; already how al frames it in FEATURES/CONCEPTS). Under structural types
that is literally a `Product` of `Labeled` function types. So:
- `Ord = (lt: (A, A) -> Bool, eq: (A, A) -> Bool)` *declares* the trait shape,
  parameterized by the free type variable `A`.
- An impl `int_ord = (lt = …, eq = …): Ord(Int)` must (1) name a *declared* trait
  (`Ord` known, else "no such trait `Odr`"), and (2) structurally match the trait
  shape with `A := Int` — same field labels, each field's function type compatible.
- A bound `& A: Ord` requires `Ord` declared and, at a call, an impl registered for
  the concrete `A`.

**Adversarial check — the panel unanimously (91%) confirmed my own pre-check
worry: my shape-recognition proposal IS the same sin as `single_variant_decl`.**
Rejected. The winning path is strictly better.

- **My proposed fork (recognize "PascalCase = product-of-function-types" as a
  trait) is REJECTED — same sin.** It keys a binding's *semantic category* on its
  RHS shape; checker-vs-parser is not a real distinction, the principle is "shape
  must not determine meaning." Decisive counterexample: `Dispatcher = (on_message:
  (Msg) -> Unit, on_error: (Err) -> Unit)` — an all-function-field record — would
  be silently mistaken for a trait, and a stray `& T: Dispatcher` would "work."
- **Usage-driven wins.** A name is checked as a trait *iff used as one* (in an
  impl ascription or a bound). The declaration is an *ordinary structural type
  binding*. Concretely: generalize `register_sum` → `register_type_binding` — any
  top-level `Bind(name, _, value)` with a PascalCase `name` and a type-expression
  RHS (`Expr::Sum` OR `Expr::Record`) is registered into `declared_types` via
  `type_of_annotation`/`sum_type`. No trait map, no heuristic. **This dissolves
  the trait hole AND product-A4 (checker side) in one uniform change.**
- **Impl check = unify-then-substitute (not flat compatible).** `register_impl`
  looks the trait name up in `declared_types`; absent → "no such type `Ord`";
  present → `unify(stored_trait_type, impl_record_type, subst)` to bind the trait's
  free `Var("A")` to the concrete arg, then `apply_subst` and field-by-field
  `compatible`. `unify`/`apply_subst` already exist.
- **Multi-param gap (concrete, must fix):** `type_arg_name` only matches a bare
  `Expr::Tag`, so `Convert(Int, Str)` is silently dropped. The impl key must carry
  the full resolved type-arg(s); since the trait's structure already encodes its
  params, keying `(trait_name, resolved_trait_type_with_args)` subsumes arity.
- **Pre-pass scope timing (noted, mitigated):** the impl check runs before
  `check_stmt` populates value scope, so it must be *type-annotation-based only*
  (compare declared field types), never infer lambda-body types — else it degrades
  to vacuous for impls calling other top-levels. Keep it structural-only.

**The check/run gap (I raised it; the panel didn't — adjudicated safe).**
Registering `Point = (x: Int, y: Int)` makes it *check-clean* while it *run-fails*
("unbound variable x", because a product-type literal doesn't evaluate). But that
divergence is **pre-existing** (it check-cleans and run-fails today, unregistered)
and registration only makes `Point` *resolvable*, fixing product-A4 identity — it
does not widen the gap. The bare-product-type-decl-as-statement not evaluating is
a *separate* keystone issue (product literals as values). Noted, not smuggled.

**Ruling.** Generalize `register_sum` → `register_type_binding` (sum OR product
RHS → `declared_types`). `register_impl` requires the trait to be a declared type
and does unify-then-substitute-then-compatible. Fix multi-arg type resolution.
Keep the impl check annotation-based. Runtime untouched, keystone-free.

**Confidence (post-check).** 90%. The residual: multi-param key ergonomics and the
single-unification-overwrite latent deficiency (a var appearing in multiple fields
with conflicting concrete types — the later `unify` write silently wins; fine for
`Ord`, noted for the future).

---

## R1 — adversarial correctness review of the structural rewrite

After the structural `Type` rewrite passed 79 self-written tests, an adversarial
review (3 hunting lenses over compatibility / registration / annotation, each
finding independently verified by reading the code + running it) found **8 real
defects the happy-path tests missed**. Recorded for audit; all dispositioned.

Fixed (regressions the rewrite introduced):
1. **`sum_compatible` accepted distinct multisets** (`a|a|b ≡ a|b|b`) — a one-
   directional existential, not a bijection. Now consumes each match once.
   *Soundness.*
2. **`product_compatible` stripped labels on mixed pairing** — a labeled
   `(x:Int,y:Str)` matched positional `(Int,Str)`, violating D1. Mixed
   labeled/positional now incompatible. *Soundness.*
3. **impl key order-sensitive** — derived `Hash`/`Eq` on `Product` is positional
   but `compatible` is set-based, so a reordered labeled product missed its impl.
   `canonicalize` (sort labeled members) at both key sites. *Correctness.*
4. **`free_var` bound only the first trait variable** — others stayed gradual,
   silently accepting a mismatched later field. `free_vars` binds all.
   *Correctness.*
5. **`Dot` on a single-field record failed** — `product()` normalizes to a bare
   `Labeled`, which the `Dot` arm didn't accept. Now treats it as a one-member
   product. *Correctness.*
6. **`if…is` bound the payload as `Unknown`** (pre-existing, not a regression) —
   now binds the variant's declared payload type via `variant_payload`. A bonus
   the structural rewrite unlocked. *Correctness.*

Dispositioned as keystone-gated (not fixed — would require the value-repr change):
7. **Forward-ref to a bare type ALIAS** (`A = foo: B`, `B = Int`) leaves `B` a
   gradual `Var`. A bare-name-RHS binding isn't registered as a type alias —
   whether `B = Int` is an alias or a value binding is the types-as-values
   question. Gradual, not wrong. See KEYSTONE.md.

Refuted (1): a suspected `try`-uses-`first()` checker/runtime disagreement — the
checker's `first()` (head = first-declared) actually *matches* the runtime, which
also keys on declaration order. It is the known tail-by-position footgun, not a
checker bug.

**Lesson (durable):** green self-written tests are not correctness. An adversarial
read found soundness holes (#1, #2) in a change that looked clean. The review is
not optional polish — it is where the real bugs surfaced.

---

## D5 — keystone stage 1: type expressions evaluate to `Value::Type`

**Goal.** A type expression evaluates (via the one evaluator) to a runtime value
that *is* a type — closing the gap where `Point = (x: Int, y: Int)` fails with
"unbound variable x" (eval tries to read `x` as a value). This is full-B's first
brick (D4), and the smallest one: it must not disturb the 79 tests.

**The representation (from D4, verified).** Add `Value::Type(checker_type)` — a
dedicated variant carrying the checker's structural `crate::check::types::Type`.
NOT a plain record/sum: `Type::Var("A")` (a generic) and `Ctor("A")` collide at
the plain-value level, so generics couldn't round-trip. eval and the checker
already share `types::Type` (it's `pub`), so this is a re-use, not new coupling.

**How a type expression is recognized (NOT a new special-case — derived).** The
distinction is already in the AST shape, the same one the checker's
`register_type_binding` uses:
- a *value* record field is `label = value` → `Field{label: Some, value}`
- a *type* member is `x: Int` → `Field{label: None, value: Ascribe(Var("x"), _)}`
So `eval` of `Ascribe(Var(name), ty)` in a context where `name` is unbound is a
*labeled type member*, evaluating to `Value::Type(Labeled(name, ty-as-type))` —
it does not try to read `name` as a value. This is the A2 unification (`:` is one
thing) falling out.

**The fork (D5-a): when does `Ascribe(v, t)` mean "ascribe value v" vs "labeled
type l: T"?** Today `Ascribe` is overloaded: `5: Int` (ascribe the value 5) vs
`x: Int` (a type member). Resolution, derived from full-B: evaluate the value
side; if it resolves to a value, it is an ascription (`5: Int` → 5); if the value
side is an *unbound lowercase name*, it is a labeled-type member (`x: Int` →
`Value::Type(Labeled("x", Int))`). The label is the name that would-be-unbound.
This is coherent because in full-B a type IS a value — `x: Int` where `x` is
unbound is not an error, it is the *type-value* "a field x of type Int".

**Staging (what stage 1 does NOT do — deferred, flagged):**
- Does NOT dissolve `Expr::Sum` yet (A2/A3 full) — sum decls keep their current
  eval (bind constructors + register tail). Stage 1 only makes *product-type* and
  bare *type-annotation* expressions evaluate to `Value::Type`.
- Does NOT erase/compile — `Value::Type` is a runtime value for now (the erasure
  discipline D4 verified applies at the compile stage, which doesn't exist yet).
- Does NOT change the checker — it already handles these structurally.
- `.Type` projection, trait-decls-as-runtime-values, one-variant literals: all
  later stages, each their own step.

**Fuel-bound (D4 forced-now item):** deferred to when `type_of_annotation` calls
the evaluator. Stage 1's eval of a type expression does NOT recurse through
arbitrary type-level computation yet (no type functions), so the checker can't
diverge from this change alone. Wiring MAX_DEPTH→TypeError stays on the list for
when type functions land, not blocking stage 1.

**Adversarial check — panel found my eval-time fork FATAL; corrected to parse-
time shape. Two fatals, both fixed:**

1. **My "unbound lowercase Var ⟹ type-member" eval-time rule was wrong.** It (a)
   breaks the `binding_is_case_uniform` test — `Foo = bar: Int` must error
   "unbound", but the rule would silently make it a `Value::Type`; (b) misfires on
   typos (`n = typoo: Int` → silent type-value); (c) is undermined by ambient
   resolution (a stray `x.al` makes `Var("x")` resolve, so "unbound" isn't simple).
   **Root:** the rule reconstructs at eval time what the *parser already encoded*.
   **Fix:** discriminate on **parse-time AST shape** — a type-member is
   `Field{label: None, value: Ascribe(Var(_), _)}` (a `:` field always has
   `label: None`; a `=` field always `label: Some`). No env lookup. The `Ascribe`
   eval arm is UNCHANGED, so `5: Int`, `n = expr: Int`, and the `Foo = bar: Int`
   unbound-error are all preserved.
2. **`Value::Type` carries the raw annotation `Expr`, NOT a resolved
   `types::Type`.** Resolving needs the checker's `declared_types` (else `Int` →
   `Var("Int")`, wrong), which would couple `runtime` → `check`. For stage 1 the
   type-value is inert; carry `Box<Expr>` and defer resolution to a later stage.

**Corrected ruling.** Add `Value::Type(Box<crate::front::ast::Expr>)`. In the
`Expr::Record` eval arm only: if ALL fields match `Field{label: None, value:
Ascribe(Var(_), _)}`, return `Value::Type(Box::new(record_expr.clone()))` without
evaluating any field — this is the type-record. Otherwise the existing value-
record path. `Ascribe`/`Sum`/checker all unchanged. Mixed `:`/`=` records defer to
a parse-time reject later (they currently fall to the value path and error on the
unbound `:` field, which is acceptable).

**Confidence (post-check).** 88% — the parse-time-shape rule is the same guard the
checker's `register_type_binding` already uses, so runtime and checker agree by
construction; scoped to the Record arm, the 79 tests are traced safe.

---

## D6 — sum construction is the labeled-value literal `(label = value)`

**Author-driven.** `ok(5)` is retired. It *looks* like a function call but is
incoherent: for `ok` to be a callable injection it must be **bound somewhere** as
a function — the only source is the sum declaration injecting `ok`/`err` into
scope (A3, the sibling-injection we are killing) or a name-resolution special-case
("unbound lowercase name applied ⟹ injection"). Either way `ok(5)` only works by
*adding back* a special case. Haskell survives `Ok 5` via a separate capitalized
constructor namespace; al deliberately has none (the thesis). So the defense that
works there does not transfer. `ok(5)` is disqualified — incoherent without
special-casing.

**Ruling — one former, derived from D1.** A value of the labeled type `l: T` is
`(l = v)` (D1). So construction is the **labeled-value literal `(label = value)`**,
the exact mirror of the labeled-*type* former `(label: Type)`. `=` means "has
value" uniformly; `(ok = 5)` reads "the `ok` label has value 5" — identical to a
record field, because sum construction and record construction are *one former*
(∏{x}≅∐{x}: a one-member record and a one-variant sum coincide). Stored
structurally as `Labeled("ok", 5)` — anonymous, **no link to any sum** unless
ascribed `(ok = 5): Result`. (Exactly "store structurally, no link if
unspecified.")
- `:` for construction (`ok: 5`) is REJECTED — `:` means has-type, and `5` is a
  value; it also collides with the variant declaration `ok: Int`.
- Statement-level `ok = 5` is a *binding*; a labeled value in expression position
  takes parens `(ok = 5)`, same as a record literal. Consistent.

**Point-free injection is recovered without magic (author's insight).** If you
want a callable injection, you *write one* — an ordinary function:
```
ok = (value: T) -> (ok = value): (ok: T) @ T     // ok : (T) -> (ok: T)
xs |> map(ok)                                     // point-free, no built-in
```
The injection `T → (ok: T)` is written in plain al; nothing is conjured. The label
`ok` and the function name are **independent** (the label is not a bound name —
this is why A3 dies for real). The mirror is exact: `(ok: T)` the labeled type,
`(ok = v)` the labeled value, the function maps between them. Verified this works
today (as records): `xs |> map((v) -> (ok = v))` → `[(ok = 1), …]`.

**What this reshapes for the sum-dissolve.** Not "make `ok(5)` and `(ok = 5)`
coincide" — rather: `(label = value)` IS the value, `ok(5)` goes away. Sum
construction stops binding constructor names (A3 dies); a constructed value is a
structural `Labeled`, matched by `.()` on its label as today. The eliminator side
(`.()`) is unchanged; only the construction side changes.

**Adversarial check.** Deferred (cleanly derived, author-steered, context-limited).
Flag for a panel before implementing the runtime change.
**Confidence.** 85%.

---

## D7 — the sum-dissolve: retire Tagged/Ctor, `.arm?` replaces `try`/tail_tags

Implements D6's `(label = value)` construction end-to-end. Panel-refuted (87%),
5-commit staircase. **Ruling:**

**Value::Tagged / Value::Ctor / Value::Sum GO.** A constructed sum value is a
one-field `Record([(Some(label), payload)])` — the same thing `(ok = 5)` already
builds. Keeping Tagged/Ctor as a parallel repr is permanent debt across ~8 match
sites. `Expr::Sum` eval stops binding constructor names (kills A3) and registering
`tail_tags` (kills the global-pollution special-case); it evaluates to a
`Value::Type` (the sum's type-value).

**`.arm?` needs NO sibling knowledge** (the key finding). `x.ok?`: if the value is
a one-field record whose label is `ok` → `Flow::Value(payload)`; if it's a one-
field record with any *other* label → `Flow::Propagate(whole value)` (the
enclosing fn returns it); else runtime error. Propagate carries the *whole* value
(so the caller can dispatch on its label). This is `?` generalized — unconditional
propagate-on-mismatch — and strictly better than `try`: no global `tail_tags`, no
declaration-order footgun. Parse: in `postfix`, after `Dot(recv, Var(label))`,
peek `?` → `Expr::ArmProp(recv, label)`; `Op::ArmProp(String)` in the VM.

**Nullary variants** are one-field Unit records: `(none = ())`, `(true = ())`.
Display special-cases a single-label Unit record to show just the label. `boolean()`
returns a Record. **Prerequisite (C0): `value_kind`/`kind` must unwrap a one-field
record to its label** — else `Ord(Bool)` trait dispatch returns `"Record"` not
`"true"`/`"false"` and breaks. This is why C0 comes first.

**Staircase (each green both backends except C2 atomic):**
- **C0** — `value_kind`/`kind` unwrap a one-field labeled record → its label;
  Display shows a single-label Unit record as the bare label. Zero behavior change
  (no such records exist yet).
- **C1** — `dispatch` + `eval_try` accept a one-field `Record` as a sum scrutinee
  (extract `(label, payload)`), reject multi-field records explicitly. Additive,
  zero behavior change (record-match currently errors).
- **C2 (ATOMIC)** — `Expr::Sum` eval → `Value::Type`, binds nothing, no tail;
  kill `Op::Sum`/`make_sum`/`register_tail`/`is_tail` both backends; `boolean()` +
  `map_get` return Records; migrate every `ok()`/`err()`/`some()`/`none`/`wrap()`
  site in std/core + tour + ~38 test snippets to `(label = value)`; drop the
  cross-arm nullary equality in `value_eq`. Must land as one commit.
- **C3** — add `.arm?`: `Tok::Question`, `Expr::ArmProp`, parser fold, `Op::ArmProp`,
  eval + VM arms, checker gradual arm. Retire `Expr::Try`/`Op::Try` (migrate
  remaining `try` sites).
- **C4** — dead-code sweep: remove `Value::Tagged`/`Ctor`/`Sum`, `tail_tags`,
  `register_tail`/`is_tail`, and all their match arms.

**Checker:** no changes for C0–C2 (the `ok(5)` special-case in `Expr::Apply` stays
gradual — it goes dormant once `ok(5)` is gone; a follow-up teaches it to recognize
`(ok = 5)` as sum construction). C3 adds one gradual `ArmProp` infer arm.

**Confidence.** 87%. Atomic C2 is the risk; it is bounded (~60 mechanical lines).

---

## D7 progress — C0–C3 shipped (construction dissolved, `.arm?` in), C4 remains

**Done (both backends green, 80 tests, clippy/fmt clean, tree-sitter regenerated):**
- **C0** — `value_kind`/`kind` unwrap a one-field labeled record to its label;
  single-label Unit records display as the bare label. Prereq for trait dispatch.
- **C1** — `dispatch` accepts a one-field record as a sum value (additive).
- **C2 (atomic)** — `Expr::Sum` stops injecting constructor names (A3 dies);
  `ok(5)` retired at runtime; construction is `(ok = 5)`. `boolean()`/map builtins
  → records; nullary variants are Unit records showing as the bare label. Migrated
  std/core + tour + ~30 test sites. Sum values display as `(ok = 5)`.
  - **Bonus soundness (injection-compatibility):** `compatible` now accepts a
    labeled value against a sum that *contains* that variant — so `(ok = 5):
    Result` checks, `(ok = "x"): Result` is rejected (payload mismatch), and
    `(nope = 5): Result` is rejected (no such variant). Constructing a bogus
    variant is now *caught* — C2 tightened soundness, didn't just preserve it.
- **C3** — `.arm?` propagating elimination replaces `try`. `Tok::Question`,
  `Expr::ArmProp(recv, label)` folded in `postfix` after `Dot(recv, Var/Tag)`,
  `Op::ArmProp`, `eval_arm_prop` (both backends), checker returns the named arm's
  payload. `Expr::Try`/`Op::Try`/`eval_try` and `tail_tags`/`register_tail`/
  `is_tail` all deleted. Migrated std/core doc, 1 tour site, ~10 test snippets.
  Tree-sitter grammar: `try_expr` → `arm_prop_expr` postfix, parser.c + wasm
  regenerated, zed highlights synced. `.arm?` reads the value's own label — no
  positional tail, no global set. **Checker semantics tightened:** `.ok?` returns
  the `ok` arm's payload specifically (old `try` returned the *first* variant's).

**Remaining (C4, gated on D8):**
- Remove `Value::Tagged`/`Value::Ctor` and fold `Value::Sum` into `Value::Type`.
  Blocked because they are still LIVE via the *bare-PascalCase-constructor* path
  (see D8): unbound `Foo` → `Value::Ctor`, `Foo(5)` → `Value::Tagged`, `kind()` →
  `Value::Ctor` for a type name. D8 (below) decides that path; C4 follows.

**Historical note (superseded):** an earlier claim that `Value::Tagged`/`Ctor`
were no longer constructed post-C2 was FALSE — they survive via the bare-
PascalCase path. **This is the same `ok(5)` sin D6 retired, surviving under
PascalCase** — flagged as an open decision (see D8 below): under A3+A6 an unbound
`Foo` becomes an error; `Foo(5)` an error; `kind` is re-examined. C4's Tagged/Ctor
removal is blocked on that ruling.

---

## D8 — bare PascalCase `Foo` / `Foo(5)`: the same sin as `ok(5)` (PARTLY RULED)

**Surfaced by the cleanup audit.** An unbound PascalCase name `Foo` evaluates to
`Value::Ctor("Foo")` (eval's `Expr::Tag` fallback); applying it `Foo(5)` builds
`Value::Tagged("Foo", 5)` (the `apply` arm `Ctor(tag) => Tagged`). This is
**structurally identical to the retired `ok(5)`**: an unbound name silently
becomes a callable tag, then application constructs. D6 disqualified that for
lowercase (A4: needs special-casing); the *same mechanism* survives for PascalCase.

**The A5 sharpening (author, this session).** The recorded recommendation was
"unbound `Foo` → `Value::Type(Tag("Foo"))`". **Overruled — that reintroduces
nominalism.** A5's slogan "`x = 5` and `y = 5` are indistinguishable" is loose:
the *values* are indistinguishable, the *bindings* (names) are not — a name is a
handle with identity. The real commitment underneath A5 is **construction does not
brand** (D6: "stored structurally, no link unless ascribed") — a value *is* its
structure. A `Value::Type` whose identity is *just a name string with no
structure* is a **brand-without-structure** — precisely what "construction doesn't
brand" forbids. So an undeclared `Foo` as a type-value is not merely an A5-slogan
issue; it contradicts the load-bearing commitment. It also silently swallows
typos (`Poitn` → a valid abstract type), the `single_variant_decl` sin (D2) and
T12 in another guise.

**Ruling (author):**
- **Undeclared PascalCase `Foo` → error** ("unbound variable Foo") — same rule as
  lowercase. No brand-without-structure. A *declared* `Foo = …` still resolves to
  its structure (D5), and known primitives resolve as type-values.
- `Foo(5)` → error follows (nothing callable to apply).
- Then `Value::Ctor`/`Value::Tagged` have no producer → removed in C4.

**Still open (punted — wants a panel):**
- Which primitive names resolve as type-values in value position (`Int`, `Str`,
  `Bool`, …) — mirror the checker's `named_type` set, or trim.
- What `kind` returns. Today `Value::Ctor(name)` — a stopgap from before types
  were values. Candidates: a structural `Value::Type`; kill it as misnamed (it
  returns the *type of a value*, i.e. `type_of`, not a *kind*); or flag as a
  phase-violating reflection hole (A7) surviving as a bootstrap-oracle affordance.
  Contested by A7-vs-reflection — the exact tension a refutation panel is for.

---

## D9 — `.()` sum-match killed: match is application, `.` is projection-only

**Author-surfaced (atomicity).** al is named for the atom; no construct should be
redundant sugar over another. Three forms all produced identical results and
routed to ONE `dispatch`: `sum.(handlers)`, `sum |> handlers`, `handlers(sum)`.
The eval code for `.()`-on-a-sum was *literally* `apply(handlers, receiver)` with
operands flipped — verified. So `.()`-match was reverse-apply wearing a glyph.

**Derivation.** (a) A handler record IS a function `Sum -> C` (T8, the exponent
law), so eliminating a sum is *application* — the atom. (b) T13 direction: `.`
reads INTO a value by its own structure; in `sum.(handlers)` the sum is the
*argument fed outward* to the handler-function — `.`'s glyph lied about the
direction. Both point the same way: kill `.()`; `.` becomes projection-only;
match is `sum |> handlers` (idiomatic) or `handlers(sum)` (un-sugared).

**Adversarial panel (4 antagonistic lenses tasked to REFUTE; adjudicated on
merits, 78% kill).** Two lenses (direction, ergonomics) refuted — downgraded to
*real costs, not defeaters*:
- **Semantic-difference lens — OVERRULED.** Claimed match ≠ application via
  propagation-transparency. Verified false: `.()` and `handlers(sum)` both run the
  arm transparently (an early-exit inside a handler unwinds to the enclosing fn on
  both) — the property lives in `dispatch`/`run_closure_body`, not the glyph.
- **Direction lens — PARTIAL.** The sum governs dispatch (reads its own tag), but
  the handler record is *active and external* (supplies the computation), unlike
  `record.x` which reads already-stored data. So direction is genuinely mixed —
  not enough to save `.()`.
- **Ergonomics lens — PARTIAL (forced amendment).** Match now has no derived
  first-class surface: `handlers(sum)` reads backwards, `sum |> handlers` rides
  H1. Real cost — but H1 was admitted for exactly this left-to-right need (A9), so
  it is a recorded deliberate hole, not a defeater.
- **`.arm?` self-consistency lens — ACCEPTED, decisive.** `.arm?` is NOT the same
  class: it reads the value's OWN label (structural, no external handler —
  projection-like), so it *keeps* `.`. The kill's blast radius is narrower than
  "all `.`-on-a-sum": only the external-handler form dies. C3's `.arm?` stands.

**Ruling.** Kill `.()`-for-sums. `.` is projection-only (record member, module
child); a `.`-on-a-record is an error pointing to `|>`. Match is application,
idiomatically `sum |> handlers`. Forced amendments carried out: T8 rewritten (no
longer cites `.()`); `.arm?` explicitly kept (projection-like); H1/T13 record that
`|>` deliberately carries the core sum-eliminator (A9). Checker's `Apply` arm
learned `check_match` so a handler record applied to a known sum keeps the payload
precision `.()` had — migration loses no checking.

**Migration.** ~41 corpus + ~45 test `.()` sites → `|>` (uniform `.( ` → ` |> (`).
Both backends error on `.()` now (regression + vm_error_parity cover it). Tree-
sitter unaffected (it never had a `.()` rule — match was always "a record applied").

**Confidence.** 78% (panel) — residual is the ergonomics cost (match rides H1),
accepted as an A9 hole, not a hidden option C.

---

## D10 — construction is structural (A + B only); builtins pared to the non-derivable core

**Author-ruled.** Two linked decisions.

**Construction.** The only ways to make a value: (A) a literal — `(label = value)`
records/sums, `[...]` lists, scalars; (B) a literal ascribed to pin its type
(`(ok = 5): Result`). A callable injection is a function you *write*
(`ok = (v: T) -> (ok = v): (ok: T)`), not a language feature. REJECTED: `.ok`
projected injectors and `Result(ok = 5)` type-application (options D/E) — sugar
that reintroduces a second construction path. Structural all the way: a value IS
its structure (A5), so there is nothing to construct *but* the literal. This is
the shipped D6 state, now locked so the sugar doesn't creep back.

**Builtins.** The rule: if al can express it in al, it is not a builtin. Cut:
`kind` (D8 panel — misnamed, unused, can't survive erasure), `show` (overlaps
`print`), `size`/`len` (std/str + std/core express them via `chars`/`fold`), and
the whole `Map`/`set`/`get`/`has`/`keys` keyed-collection subsystem (`Value::Map`
included — zero corpus use, and `Map(...)` construction was the `ok(5)` sin
surviving as a Rust builtin). Kept: list access (`first`/`rest`/`prepend`/`empty`),
string internals (`chars`/`split`/`slice`/`join`), I/O (`print`/`read`/
`read_float`/`read_file`) — al genuinely cannot express these. 21 → 12 builtins.
If self-hosting needs a map, it is written in al as a sum type, not readmitted as
a builtin. (These crept in across unsupervised sessions; this is the sweep.)
