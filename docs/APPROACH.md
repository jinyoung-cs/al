# How to work on al

Orientation for anyone (human or agent) picking up al's design. Read this before
proposing or committing anything. It is the *method*, the *mindset*, and the
*backlog* — in that order, because the method decides the backlog.

## The method — derivational, not observational

al has axioms (see CONCEPTS.md). Design proceeds by **deriving what the axioms
force, then finding where al does the opposite.** Not by checking "does the impl
match the docs" — that is observational and misses the deep bugs, because the
worst bugs are choices that match their own docs while contradicting the thesis.

The exemplar: al's checker was nominal (`Type::Named` compared by string). It
matched its own docs. It was still the deepest bug in the language, because it
makes `=` mint a fresh identity when the RHS is a type but not when it's a value
— a special-case keyed on the *height* of the operand. No observational audit
finds that. A derivational one does: "Axiom 2 says `=` means one thing; here it
means two."

The strongest finding always has this shape:

> **Axiom X forces Y. al does not-Y. Here is the runnable proof.**

Anything weaker (missing feature, doc drift, defensible tradeoff) is noise by
comparison. Report it separately; do not dress it as an incoherence.

## The rule on holes

Everything comes from the axioms. When an axiom is *fundamentally* incompatible
with a real-world need or a programming paradigm, you may cut a hole — but:

1. **Derive first, always.** Start from what the axioms force. Never start from
   "what's easy / familiar / Rust-like" and back-rationalize why it was needed.
   That inversion is the one thing the author will reject on sight.
2. **A hole is explicit, named, and admitted as a hole** — written down as "the
   algebra does not derive this; it is here for reason R." It is never the silent
   comfortable default that got chosen because it was convenient.
3. **A hole is a last resort**, taken only after the derivation genuinely fails,
   not because the derived answer is more work.

Example of a correct hole: the `|>` pipe. Piping feeds a value *outward* as an
argument; elimination reads *into* a value by its own structure — opposite
directions, so the algebra cannot unify them under `.`. `|>` is admitted as the
one non-derived convenience (left-to-right reading) and labeled as such. It was
*derived to be irreducible*, then cut deliberately.

Example of the anti-pattern (what we will not do again): picking nominal types,
or `Foo = bar: Int` single-variant sugar, because it was the easy parse, then
explaining afterward why it was fine. It was not fine — it violated the axioms.

## The mindset

- **We are mathematicians deriving axiomatic truths — and also building a
  practical language.** Both are real. The derivation is the ground truth; the
  practicality is why holes exist at all. Neither erases the other. Hold the
  tension; do not collapse it to "pure" (unusable) or "pragmatic" (incoherent).
- **Structural, not nominal.** `x = 5` and `y = 5` are indistinguishable; there
  is no difference between the two. The same holds one height up: `Point =
  (Int, Int)` and `Pair = (Int, Int)` are the *same type* — a declared name is a
  transparent alias, like Rust `type`. Nominal identity, when wanted later, is an
  explicit opt-in brand layered on top, never the default.
- **Fix at the root, not the symptom.** Most confirmed incoherences collapse into
  one root cause. Fix the root; the symptoms vanish together. A patch that treats
  one symptom while the root stands is throwaway work and will be rejected.
- **Be picky past the point of comfort.** The author will out-pick you if you
  stop early. "Look again" means there is another one — there usually is.
- **The compiled endgame is real.** The tree-walker and VM are a *tolerated
  bootstrap seed and test oracle*, not the destination. al will be fully
  compiled (wasm-gc target, then self-hosted). Do not architect as if interpreted
  is forever; do not nudge toward accepting interpreted-as-final.
- **No hacked or throwaway code.** Temporary scaffolding during a refactor is
  fine; a permanent hack is not. If it is not the style and structure the author
  wants, it will be found and sent back to rewrite or re-architect.

## Reinforcing snippets (verbatim — the source of the attitude)

Kept for post-compaction re-grounding. These are the author's own words that set
the bar; when in doubt, re-read them.

> "i want everything to come from our axioms, and when are axioms are so
> fundamentally incompatible with real world issues or programming paradigms,
> then we allow a very explicit hole. what I did not like was that we were sort
> of starting with the easy / comfortable / compatible way, then re-rationalizing
> why it was needed. it shouldn't be that way."

> "we are mathemeticians deriving axiomatic truths, but we do also want to make a
> practical language"

> "it is like x = 5 and y = 5, there is no difference between the two" — on why
> types are structural: equal structure is equal identity, at every height.

> "i am a little upset i uncovered this on my own even after the audit. you are
> not being picky enough despite my attempt to make you picky." — the standing
> bar. Observational auditing is not enough; derive.

> "Nominal would mean `=` mints identity when the RHS is a type but not when it's
> a value. That's a special-case on `=` keyed on the height of its operand." —
> the shape of a real incoherence, endorsed as the exemplar.

> "i eventually want it fully compiled. i completely despises interpretted
> languages ... wasm is an exception, and only if its compiled directly to wasm.
> i eventually want to bootstrap this language to al itself."

> "i just want something that does not require special casing in terms of code,
> at least not in priciple." — Axiom 5, in the author's words.

> "if you write code that is hacked or throw away ... i will find it and ask you
> to re-write or worse re-architect it."

## How to sequence the backlog

Order by **root-first**, not cheap-first. If N items collapse into one keystone,
the keystone is the next task even if it is the largest — because patching the N
symptoms first is throwaway. Cheap independent bugs (genuinely orthogonal to the
keystone, genuinely bugs) may be knocked out in parallel, but never *instead of*
the root as a way to show motion.

Before committing any change, run it through the derivational lens on your own
diff: does this honor the axioms, or did I just do the comfortable thing? The
single-variant-sum commit failed this check and shipped A1–A3. Do not repeat it.

---

# TODO

Grouped by the root they share. `[keystone]` items collapse into structural
types and should be designed together, not patched piecemeal.

## Keystone: types are evaluated structural values

The root of A1–A6. A type is not syntax the parser rewrites by LHS case; it is a
value you evaluate, whose identity is its structure. Designing this dissolves the
whole A-cluster at once. **Design before code.**

**DECIDED — labels carry meaning, structurally.** `celsius: Int`, `fahrenheit:
Int`, and `Int` are three *distinct* types (the label is part of the structure).
But identity is the structure, not the declaration site: `celsius: Int` written
in any project is the *same type* as `celsius: Int` in any other — no nominal,
no generativity. Consequences, all accepted: (1) a one-variant sum does NOT
collapse to its payload (`hit: Int ≠ Int`); (2) `?`-early-exit works for genuine
sums (Result/Option) but a raw value must be wrapped in a sum to early-exit —
there is no bare `"zero"?`; (3) getting the payload out is explicit projection
(`x.celsius`), not coercion. This is fully structural — the same rule record
fields already obey — and it is NOT subtyping (no auto-coercion `celsius <: Int`)
and NOT nominal (no per-site identity).

**OPEN — traits are unchecked string labels (real coherence hole).** `Ord` in
`(...): Ord(Int)` is defined *nowhere*; the ascription conjures a trait from the
name. A typo (`Odr(Int)`) checks clean; an impl with wrong fields checks clean —
nothing is verified. A trait is a record *type*, so `Ord` must be a declared
binding (`Ord = (lt: (A,A) -> Bool, eq: (A,A) -> Bool)`) and the impl ascription
must be structurally checked against it. Today it is smuggled nominalism that
"works" by checking nothing. Tied to the Fω-honesty item.

**DECIDED — the `&` clause declares every type variable.** A function's explicit
value parameters are `(...)`; its implicit *type* parameters are the `&` clause.
A type variable is a variable iff it is named in `&`; a bound is just a
constrained declaration there. This makes genericity locally transparent and
strict — a PascalCase name in type position that is neither a known type nor
declared in `&` is an error, so a typo can never silently become a variable.

```
id  = (x: A) -> x: A & A                 // generic over A, unconstrained
min = (x: A, y: A) -> ... : A & A: Ord   // generic over A, bounded
map = (xs: List(A), f: (A) -> B) -> ... & A, B
```

This SUPERSEDES the earlier "free PascalCase = variable" rule (which needed
non-local knowledge). `<A>` / `Ord<Int>` were considered and are DEAD: under
types-are-values `Foo < Int` is already a comparison, so `<>` is genuinely
ambiguous and only works in languages that wall types off — the wall al rejects.
Type *application* stays `Ord(Int)` (it is ordinary application).

A `&`-declared variable **shadows** an outer concrete type of the same name —
allowed by the language (a local type-param binding shadows like any local
binding, no special case), discouraged by the linter (don't shadow a real type).

`Result = ok: T | err: E` (a sum *declaration*) needs no `&` — its variables are
introduced by the declaration itself, the LHS being the binding site. `&` is for
*function* type-parameters. (Confirm: is that asymmetry right, or should sum
decls also list their vars? — the one open sub-question.)

- [ ] **[keystone] `=` is uniform.** `Name = expr` evaluates `expr` and binds
  `Name`, regardless of `Name`'s case. Kill the parse-time `single_variant_decl`
  reinterpretation. A sum declaration must be *an evaluated value*, not a
  syntactic rewrite. (Fixes A1: `n=42; Bar=n` currently drops 42.)
- [ ] **[keystone] `:` is uniform.** Variant-payload `:` must mean the same
  "has type" as ascription — not silent constructor *introduction* that ignores
  an existing binding and any type mismatch. (Fixes A2.)
- [ ] **[keystone] One `=`, one binding.** Declaring a sum must not mutate N
  sibling names in scope as a side effect. (Fixes A3.)
- [ ] **[keystone] Structural type identity.** `Point = (Int, Int)` ≡ `Pair =
  (Int, Int)`. Replace nominal `Type::Named`-by-string with structural
  comparison; a declared name resolves to its structure. (Fixes A4 — the one the
  author caught by hand.)
- [ ] **[keystone] Product is a set — one identity model.** Labeled and
  unlabeled products must obey one law. Unordered, duplicate-free. This forces
  the `.`/`.Type` decisions below. (Fixes A5, A6.)
- [ ] **[keystone] Redo single-variant sums** on the evaluated-value mechanism
  once the above lands (the *feature* is wanted; the *mechanism* was wrong).

## Elimination & pipe (design settled, not built)

Recorded in CONCEPTS/FEATURES. Build alongside the keystone — the `.Type` and
set-semantics pieces *are* the structural model.

- [ ] **`.` = universal elimination only.** Project product member or match sum
  via inline handler record; never resolve a name in outer scope; missing
  selector is a hard error. Removes the Record-blocks-UFCS asymmetry (B1).
- [ ] **Drop positional `.0`.** Position is not a set property.
- [ ] **`.Type` projection** for unlabeled members; an unlabeled product may not
  repeat a type (`(Int, Int)` illegal — no unique selector).
- [x] **`|>` pipe** for UFCS. `x |> f ≡ f(x)`; `x |> f(args) ≡ f(x, args)`. DONE
  — lexed as one token, desugars to a plain forward `Apply` (no `.` coupling),
  both backends, tree-sitter + ligature. The one admitted non-derived convenience.

## Side-effect scoping (Class D — global `Ctx` state leaks past scope)

Some of these tangle with sum identity (keystone); note which.

- [ ] **`tail_tags` pollution.** A sum declared in a discarded block permanently
  registers its tail globally; `try` keys on pollution history, not the value's
  type. Needs sum identity → **depends on keystone.**
- [ ] **Trait dispatch broken for all user sums.** `value_kind(tagged "red")`
  returns `"red"`, but impls register under the sum name `"Color"` → `f(red)`
  fails "no impl". Traits work only on 8 hardcoded primitives. **Depends on
  keystone** (sum identity).
- [ ] **Backends disagree on block-level impl registration.** Tree-walker
  registers, VM silently ignores, checker rejects — three answers, a real parity
  break. **Independent of keystone** — pick one behavior and make all three
  agree.
- [ ] **`==` not reflexive for functions.** `f == f` → false. Functions have no
  observable structure, so equality is a genuine hole: make it an *explicit*
  error ("functions are not comparable"), not a silent false. **Independent.**

## Type-system philosophy (threads, not yet decisions)

- [ ] **Visibility as ∃ / member-of-identity.** `pub`/`prv` is part of the
  member triple `(vis, label, type)`, so it shapes structural identity; private =
  existential (present, opaque, unforgeable from outside). Default visibility
  must be decided (recommend `pub`). Discussed, not designed.
- [ ] **Fω honesty gap.** CONCEPTS sells kinds/HKT/∀/∃; the checker does almost
  none. Decide per-feature: build toward it, or relabel as target-not-present.
  A doc describing unbuilt features in present tense is itself an incoherence.
- [ ] **`Fn` nominal hole** — higher-order params annotate `f: Fn`, which the
  checker treats as compatible-with-anything. Either a real function type or an
  admitted hole.
- [ ] **`List` primitive vs ADT** — the core collection is a hardcoded
  `Type::List`, not `nil | cons`. The algebra wants ADT; pragmatism took the
  primitive. Decide once sums are enforced.
- [ ] **`Char` = `Str`** — `kind("x")` says `Char` but the checker folds Char
  into Str. Align (cheap) or make Char real.

## Keyword aversion (author flagged, deferred)

- [ ] **Reconsider `if / else / is / ret / try` as keywords.** Author dislikes
  keywords in general; whether control flow can be glyphs or ordinary functions
  is an open thread. `unless` already shows control flow needs no keyword. Not
  yet decided — do not act without the author.

## Practical gaps & features

- [ ] **#7 parameterized sums** `Result(t, e) = …` (LHS type-function). Needed
  for al-in-al's AST. Also fixes the `List(a)`-tracks / `Map(k,v)`-erases
  asymmetry (B3).
- [ ] **#6 al lexer in al** — the self-hosting north star (bootstrap phase A).
- [ ] **`try` tail-by-position footgun** — reversed `err | ok` inverts silently.
  Document-and-guard, or rethink with sum identity.
- [ ] **`.=` mutation** (`x .= f`) — the `op=` rule applied to `.`.
- [ ] **Existential unpacking** — eliminate `exists a, …`.
- [ ] **Misc builtins** — stdin, `write_file`, string interpolation, int↔float.

## Endgame (north star, no path yet)

- [ ] **Compile to wasm-gc**, lowering from the AST (not the VM's flat-jump
  bytecode — wasm has structured control only). Keep the tree-walker as the
  bootstrap oracle until self-hosting; then retire it.
- [ ] **Self-host** — al compiler written in al, compiling itself to a fixpoint.
- [ ] **Nominal-later** — opt-in brand wrapper (`newtype`-style) on the
  structural core, when nominal identity is genuinely wanted.
