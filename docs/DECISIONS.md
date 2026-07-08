# Autonomous session — decision log

A running, timestamped-by-commit log of every design fork resolved during the
unsupervised run on `experiment/structural-types-autonomous`. Each entry:
**the fork → the derivation → the adversarial check → the ruling → confidence.**
Written so the decisions can be audited by *why*, not just *what*. The method is
APPROACH.md's: derive from axioms first, cut a hole only when forced, and treat
my own conclusion as a suspect until independent agents fail to refute it.

---

## D1 — What is a labeled type `l: T`? (the keystone-under-the-keystone)

**Fork.** Is `l: T` a subtype of `T` (implicit label-strip coercion, per
CONCEPTS.md:30 "a brand is a one-way subtype"), or a *distinct* type isomorphic
to `T` with only *explicit* projection (per the keystone "labels carry meaning,
NOT subtyping")? The two are in direct contradiction in the current docs.

**Derivation (Fω + cardinality mirror, al's stated backbone).**
- `|l: T| = |T|` — the map `v ↔ (l = v)` is a bijection. So `l: T` is *isomorphic*
  to `T`, but the label is part of the structure ⟹ *not identical*: `l: T ≠ T`.
- A subtype relation with equal cardinality on both sides collapses to identity,
  which contradicts distinctness. So "subtype" is already self-defeating here.
- Implicit `(x: Int) → Int` does not generalize: `(x: Int, y: Int) → Int` has no
  canonical projection (which field?). Coercion only looks sane in the degenerate
  one-field case; it breaks the moment products exist.
- al's declared backbone is **System Fω**, which has *no* subtyping. Subtyping is
  F<: — a different, heavier system (variance, join/meet, undecidable inference
  under bounded quantification) al never claimed and whose machinery contradicts
  "minimal, structural, no special-casing."
- Steelman for coercion — units-of-measure ergonomics (`celsius(20) + celsius(5)`
  without projecting). But units-of-measure (F#) *preserves* the unit through
  arithmetic (`celsius + celsius = celsius`, `celsius + fahrenheit` = error); it
  never *strips* it. That is the opposite of coercion, and a richer separate
  feature. Plain subtyping gives neither safety nor the unit algebra — strictly
  worse than both. Steelman collapses.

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
- **Representation consequence.** A labeled type is `(Option<label>, payload)`.
  A product and a sum are both *collections of labeled types*, distinguished only
  by their combiner. The `Type` enum must encode this (see D-repr, pending).

**Adversarial check.** PENDING — refutation workflow before this is load-bearing.
**Confidence (pre-check).** 82%.
