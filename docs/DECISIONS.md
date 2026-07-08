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
