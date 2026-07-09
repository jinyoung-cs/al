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
- **A compiled endgame is intended — the target is open.** The tree-walker and
  VM are a *tolerated bootstrap seed and test oracle*, not the destination. al is
  meant to compile eventually; *which* target (wasm-gc, native, self-hosted) is
  undecided while the language is still landing — do not commit a backend before
  the semantics are settled. Do not architect as if interpreted is forever, and do
  not nudge toward accepting interpreted-as-final. (A8.)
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

**Shipped so far (all committed, both backends green):** Map; structural sums
(lowercase labeled variants, match = handler record); single-variant sums;
PascalCase generics with casing as an enforced tier law; `==`-on-functions is an
explicit error; block-level impls agree across backends; float negation;
`|>` pipe; `.` = elimination-only (UFCS removed); v0.4.0. Test suite ~74, both
tree-walker and VM.

**Decided-but-unbuilt (in docs, awaiting the keystone or a build turn):** the
`@`/`&` generics+HKT model (above); labels-carry-meaning / structural identity /
no-collapse (Keystone below). Control flow is built: `.()` total elimination and
`.arm?` propagation, no `ret`/`try`/`match` keywords.

**Next real step:** the keystone. It unblocks `.Type`, structural sum type-values
(D7 C4), traits-as-record-types, and the al-in-al frontend. Design-before-code,
with the author in the loop on the `Type`-representation change.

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
strict — a PascalCase name in type position that is neither a known type nor a
declared parameter is an error, so a typo can never silently become a variable.

**The finalized model (design — the checker's current impl is the earlier
free-PascalCase rule; this supersedes it):**

Two orthogonal machineries, never overlapping (see docs/LADDER.md §6.5):
- **combiners** build — `+ * ^` (values), `| , ->` (types);
- **abstractors** parameterize — `@` introduces a parameter (a blank), `&`
  constrains it.

`@` is the ONE universal binder (a Π-type). It makes a blank; what fills the
blank decides the power, by the blank's *kind*:
- fills with a **type** → a generic (`@ A`)
- fills with a **type function** → HKT (`@ F: (Type -> Type)`)
- fills with a **value** → a dependent type (`@ n: Int`)

So there is no fourth abstractor to need. al's *limit* is a checker DIAL — which
kinds it accepts on an `@` param: accept `Type` → generics; also `Type -> Type`
→ HKT; also values → dependent types. Move the dial without changing syntax.
Current target: generics now, HKT soon, dependent later (maybe).

**Surface (all three formers, one rule):**
```
id     = (x: A) -> x: A @ A                  // generic value: @ params INFERRED
min    = (x: A, y: A) -> ... : A @ A & A: Ord  // @ declares A; & constrains it
Result = ok: T | err: E @ T @ E              // type function: @ params APPLIED
Option = some: T | none @ T
```
- `@` per param, trailing (one per line in real code; folds in an editor).
- `&` = constraints, comma-separated (`,` = product of dictionaries — Curry-
  Howard: conjunction IS product, so cardinality-honest). Multi-bound never
  redeclares: `@ T & T: Foo, T: Bar` (declare once, constrain repeatedly).
- **infer vs apply is decided by LHS casing** (the ∀-vs-constructor split):
  lowercase LHS (value) → `@` params inferred (`id(5)`); PascalCase LHS (type)
  → applied (`Result(Int, Str)`). One `@` mechanism, tier picks behavior.
- application is uniform `f(x)`: `Result(Int, Str)`, `id(5)`, specialize
  `id(5) @Int`. Type functions use NO `->` — body is a pure type expression;
  `->` stays "function type" only.

DEAD alternatives, for the record: `<A>`/`Ord<Int>` (under types-are-values
`Foo < Int` is already a comparison, so `<>` is ambiguous — only works behind a
type/value wall al rejects); lowercase generics (a type var is a type → must be
PascalCase; lowercase-in-type-position is now a strict error); the `'A` sigil
(ML-borrowed, rejected); a type-lambda `Result = (T,E) -> body` (`->` double-duty
with function-type). A `@`-declared var SHADOWS an outer concrete type of the
same name — allowed (local binding shadows, no special case), lint-discouraged.

**Section separator for `@`…&…`:** trailing per-line prefixes (`@ A`, `& A:
Ord`) — each line self-labels, so no divider glyph (`;`/`~`/`|-`) is needed.
`;` was floated and rejected (it is the statement separator). NOTE: the shipped
checker does NOT yet implement `@`; it uses the free-PascalCase rule from the
committed generics work. Building `@`/`&` is future, tied to the keystone.

- [x] **[keystone] `=` is uniform.** `Name = expr` evaluates `expr` regardless of
  `Name`'s case; the parse-time `single_variant_decl` reinterpretation is killed.
  (A1 fixed — D2; `n=42; Bar=n` now binds 42.)
- [x] **[keystone] Structural type identity.** `Point = (Int, Int)` ≡ `Pair =
  (Int, Int)`. Nominal `Type::Named`-by-string replaced with structural
  comparison; a declared name resolves to its structure. (A4 fixed — D-repr/D3,
  for sums and product brands. The one the author caught by hand.)
- [~] **[keystone] `:` is uniform / one `=`, one binding.** Variant-payload `:`
  and construction must stop injecting N sibling constructor names. Construction
  is now decided as the labeled-value literal `(label = value)`, `ok(5)` retired
  (D6). PARTLY done: the *design* is settled; the runtime sum-dissolve (making
  `Expr::Sum` evaluate to a type-value and constructed values structural) is the
  next build. (A2, A3.)
- [ ] **[keystone] Product is a set — one identity model.** Labeled and
  unlabeled products must obey one law. Unordered, duplicate-free. This forces
  the `.Type` decisions. (A5, A6 — D-set, deferred, forward-compatible.)
- **Type expressions evaluate to `Value::Type` (D5, DONE)** and `.Type` projection
  works (both backends) — full-B stage 1 shipped. `try`→`.arm?` shipped (D7 C3:
  propagating elimination reads the value's own label; `tail_tags` deleted).
  Structural sum type-values (`Value::Sum`/`Tagged`/`Ctor` → `Value::Type`) is
  the remaining stage (D7 C4, gated on D8).

## Elimination & pipe (design settled, not built)

Recorded in CONCEPTS/FEATURES. Build alongside the keystone — the `.Type` and
set-semantics pieces *are* the structural model.

- [x] **`|>` pipe** for reverse-application. `x |> f ≡ f(x)`; `x |> f(args) ≡
  f(x, args)`. DONE — one token, desugars to a plain forward `Apply` (no `.`
  coupling), both backends, tree-sitter + ligature. The one admitted non-derived
  convenience.
- [x] **`.` = elimination only, UFCS removed.** DONE — `.` projects a record
  member/index, resolves a module child, or matches a sum via `.(handlers)`; a
  `.`-call on a non-record is a hard error → use `|>`. std/tour/tests all pipe;
  checker treats applying-a-record as gradual match. Resolves the `.`-overload
  and Record-blocks-UFCS findings.
- [ ] **Drop positional `.0` → `.Type`.** STILL DESIGN (waits on structural
  types). `.0` currently works for records; replace with by-type `.Type` and
  forbid duplicate-typed unlabeled products (`(Int, Int)` illegal — no unique
  selector), which also makes products genuine duplicate-free sets.

## Side-effect scoping (Class D — global `Ctx` state leaks past scope)

Some of these tangle with sum identity (keystone); note which.

- [x] **`tail_tags` pollution — FIXED (D7 C3).** The global tail-tag set is
  deleted; `.arm?` reads the value's own label, so propagation no longer keys on
  pollution history. `register_tail`/`is_tail`/`tail_tags` are gone.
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

## Control flow — BUILT, zero keywords: match is application, `.arm?` propagates

Adversarially stress-tested (bera panels refuted the naive versions; this is what
survived — see D9 for the `.()`-kill panel).

- **Match = applying a handler record.** A handler record is a function `Sum -> C`
  (the exponent law), so branching is *application*: `sum |> handlers` (idiomatic)
  or `handlers(sum)`. Subsumes `if`/`is`/`match`. Bool is just `true | false`, so
  `cond |> (true = _ -> a, false = _ -> b)` is an ordinary conditional. NOT `.()` —
  that was killed (D9): `.` reads inward, a match feeds the sum outward as an
  argument, so match rides application, not `.`. (Nullary handlers still write
  `= _ ->`; dropping to bare `true -> a` is an open ergonomic — surveyed tradition
  makes arm syntax `pattern -> body` to avoid the wart.)
- **`.arm?` = propagating elimination (BUILT, D7 C3).** `x.ok?` keeps the `ok`
  arm's payload and **early-returns every other variant** to the enclosing
  function. Subsumes `try` + error/option propagation + guard-style early-exit,
  in ONE rule. Name the success arm; any other label exits — read off the value's
  *own* label, no positional tail. Reads: `parse("5").ok? + 5`. General early-
  return is `when(cond, val).miss?` where `when` is a plain function returning a
  `hit | miss` sum — so raw-value early-exit needs no keyword. **No `ret`.** `.arm?`
  keeps the `.` glyph (unlike match) because it reads the value's *own* label —
  projection-like, inward, no external handler record (D9).
- **`if` — deferred, not killed.** Author said "can't right this minute." The
  survey verdict: `if` as *sugar that desugars to a match* is the clean move
  (Haskell §3.6 literally specifies it so; Roc/Koka/PureScript too). Not a
  keyword-primitive (OCaml/Elm's mistake). When revisited: `if` is a parse-time
  rewrite to `cond |> (true = …, false = …)`, or dropped for a nested match.
- **No `ret`/`try`/`match`/`is` keywords, and no `.()`** — match is application,
  `.arm?` propagates.
- Full survey + reasoning: the `pure-lang-conditional-survey` and
  `al-control-flow-derivation-stress` workflow outputs (this session).

The load-bearing OPEN dependency: `.arm?` returning a raw value (e.g. `max`
early-exiting with an `Int`) needs a **one-variant sum to collapse to its
payload** — which CONTRADICTS the decided "labels carry meaning, no collapse."
So raw-value `?`-exit only works if the value is wrapped in a real sum. This is
settled by the labels-carry-meaning decision: `?` composes cleanly for genuine
sums (Result/Option), and raw early-exit uses the `when(...).miss?` wrap.

## Practical gaps & features

- [ ] **#7 parameterized sums** `Result(t, e) = …` (LHS type-function). Needed
  for al-in-al's AST. Also fixes the `List(a)`-tracks / `Map(k,v)`-erases
  asymmetry (B3).
- [ ] **#6 al lexer in al** — the self-hosting north star (bootstrap phase A).
- [x] **`try` tail-by-position footgun — DISSOLVED (D7 C3).** `.arm?` names the
  kept arm and reads the value's own label, so there is no positional tail to
  reverse; variant order is free.
- [ ] **`.=` mutation** (`x .= f`) — the `op=` rule applied to `.`.
- [ ] **Existential unpacking** — eliminate `exists a, …`.
- [ ] **Misc builtins** — stdin, `write_file`, string interpolation, int↔float.

## Endgame (north star, no path yet)

- [ ] **Compile to a real target** — the target is undecided (wasm-gc is one
  candidate: lower from the AST, not the VM's flat-jump bytecode, since wasm has
  structured control only; native is another). Deferred until the semantics land —
  not being tweaked now. Keep the tree-walker as the oracle until then.
- [ ] **Self-host** — al compiler written in al, compiling itself to a fixpoint.
- [ ] **Nominal-later** — opt-in brand wrapper (`newtype`-style) on the
  structural core, when nominal identity is genuinely wanted.
