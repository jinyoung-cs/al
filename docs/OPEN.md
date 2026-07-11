# Open issues

Every unresolved thread, ranked roughly by how load-bearing. "Settled" decisions
live in DECISIONS.md; this is only what is *not* decided. Each entry: the question,
where it stands, and the fork still to close.

---

## 1. Products: sets vs positional — the live argument (BLOCKING much else)

**The core unresolved thing.** Is a product a *set of labeled members* (unordered,
label-keyed) or does it also admit *positional* members (`(1, 2)`)?

- **Committed mid-conversation:** product = set, full stop. Bare unlabeled `(1, 2)`
  is illegal; multi-arg functions take labeled records (`sub = (lhs: Int, rhs: Int)`,
  called `sub(lhs = 10, rhs = 3)`); `.0`/`.1` positional projection goes away;
  ordered data (a real `(1,2)`) would need a future **tuple** construct/glyph that
  does not exist today.
- **Then reopened:** positional args are a common pattern; is a dedicated glyph
  worth it, OR is "a position is just a numeric label" (a tuple = a record whose
  labels are `0,1,…`) the reframe that gives positional back for free?
- **Unresolved tension:** "products dedup by *type* (`(Int,Int)` illegal)" and
  "positional args are legal/easy" **contradict**. Position-as-label makes
  `(Int,Int)` legal (labels `0,1` distinct) and keeps positional; strict type-set
  forbids both. Author currently leans *away* from positional-by-default but hasn't
  settled whether a glyph-introduced tuple is the escape.
- **NOT YET BUILT.** Runtime today is still positional (`(a,b) ->` binds by index,
  `.0`/`.1` work, `(Int,Int)` legal). The doc (CONCEPTS "products are sets") is
  aspirational and contradicts the runtime.
- **Fork to close:** (a) strict type-set, everything labeled, tuple is a future
  glyph; (b) position-is-a-label, positional survives, `(Int,Int)` legal, drop
  type-dedup; (c) hybrid. Author dislikes positional-by-default → leans (a)-ish but
  wants tuples reachable.

## 2. The pipe under products-as-sets — coupled to #1

**`|>` currently prepends positionally** (`x |> f(y)` = `f(x, y)`, x → first slot).
Products-as-sets has no "first slot," so the pipe must be redesigned.

- **Agreed direction (not built):** *fill-by-elimination* — the piped value fills
  the argument set's one remaining open slot, matched **by type**. Commutative for
  distinct types: `xs |> map(f)` ≡ `f |> map(xs)`. A same-typed collision
  (`10 |> sub(3)` — two Int slots) is an **error demanding a label**
  (`10 |> sub(rhs = 3)`).
- **Raw-value elision rule (derived):** a value elides into a slot iff its type
  uniquely identifies one open slot. Same-typed multi-arg → mandatory labels at
  every call site.
- **Blocked on #1** (what a product/argument-set *is*).

## 3. Generics syntax — the free-PascalCase incoherence (T12)

**A free PascalCase name that names no declared type silently becomes a type
variable** — so `A` works, but so does a typo `Itn`. A4 violation.

- **Surveyed:** F* (`#a:Type` implicit params), 1ML (`(a:type)`, `type:type`).
  Neither uses a sigil for "is a variable"; both make the type param an ordinary
  parameter, marking only *implicitness*.
- **Rejected:** bare `(A, x: A)` (Option 1 — ambiguous: `A` in a param slot is a
  value binder named A, not a type-param declaration); `A: Type` (author dislikes
  it, and it forces writing `Type`); the `[captures; generics & preds]` bracket
  (mixes runtime captures with comptime type-params — phase violation).
- **Leaning:** `@A` at use-site introduces a variable; bare `A` must refer to a
  declared type (else error). `@` says "introduce," not "is-a-type," so it dodges
  the `Type`-is-a-kind discomfort. Sub-fork: `@` mark-once vs mark-every-occurrence.
- **Author paused to read TAPL before deciding.** NOT built — checker still uses the
  free-PascalCase rule.

## 4. `main` entry point + top-level resolution model

**Author wants a `main` entry** (al stops running like a script, one entry point).

- **Design sketched, not built:** the entry file is a module (a record); `run
  foo.al` = load the module, project `.main`, apply `()`. Reuses module-projection +
  application, no new machinery. Declaration-oriented (Haskell/Elm), not
  statement-oriented (OCaml/today).
- **The deeper win found:** it dissolves the top-level resolution bug — today
  name resolution depends on *execution timing* (a fn called before a later binding
  errors "unbound"; forward-ref works only if the call runs after). A two-phase
  load (collect all definitions, then run `main`) makes resolution order-free.
- **Unresolved:** `main`'s signature (`() -> Unit` vs `() -> Int` exit code vs argv);
  whether top-level purity is *enforced* (needs the effect system) or *disciplinary*
  now; the `run`-requires-main vs `repl`-prints-value two-mode split.

## 5. Unordered blocks / rebinding / mutation — a three-way knot

- **Unordered blocks:** with no mutation, a block is a resolvable equation system
  (Haskell `let rec`). But this **collides with rebinding** (`x = x + 1`), which al
  ships and documents as its mutation-substitute — rebinding is inherently ordered.
  Unresolved: keep rebinding (blocks stay ordered) vs kill it (unordered, ML-style
  fresh names). Author leans keep-rebinding, get resolution-freedom at the
  *top-level/module* layer only (ties to #4).
- **Mutation (the real kind, #2-shared-state):** deferred to a `state` algebraic
  effect (a captured capability, not ambient cells). Author is *suspicious* that
  "programs need mutation" is under-served — reframed as three things: rebinding
  (have it), sequenced effects (have it, eager blocks, no monad), shared mutable
  state (deferred to `state` effect). The last is the only genuine gap; not designed.

## 6. Laziness — three spellings, no primitive

**al has three deferral syntaxes doing one job:** `_ -> body` (match arm, a lambda),
`[caps]() -> body` (explicit thunk), and `{ block }` in argument position
(parser-inserted auto-thunk — invisible, position-dependent). The last is
position-dependent hidden laziness — an A4 smell the author called "a mistake left
uncorrected."

- **Unresolved:** one deferral primitive — visible-and-marked (a `~expr`/`^expr`
  sigil, kill the implicit block-thunk) vs invisible-and-conventional (match arms
  are *just lazy*, `true = 10` works, no `_ ->` wrapper). Not designed.

## 7. Early-exit that returns a *bare* value (the `classify` guard)

**Flat guard-style early-exit** — `(iff(n==0, ...)).else?` propagating cleanly —
works, but the propagated value carries its variant wrapper (`(hit = "zero")`, not
`"zero"`), because D1 says a one-variant sum does not collapse to its payload.

- **The unlabeled-variant fix (SHIPPED, ba0e4b4)** now makes `(Str | else: ())` —
  an *unlabeled* success arm — *expressible*, which reopens collapse-without-a-`ret`
  primitive. But it needs the selection layer (#8) to actually pull the bare value
  out via `.arm?`/`.Type` on an unlabeled variant.
- **Unresolved:** does al admit a distinct collapsing value-early-exit (a `ret`-shaped
  thing, deliberately killed once), or does the unlabeled-arm route (#8) suffice?

## 8. `.Type` selection + duplicate rejection (the rest of "D-set")

**Unlabeled variants now parse (ba0e4b4), but you can't SELECT them yet.**

- `foo.Int` (by-type selection on a product OR an unlabeled sum variant) — **not
  built**. `foo.0` positional works today (pending #1's fate).
- Duplicate rejection: `(Int | Int)` and `(Int, Int)` — should be illegal *iff*
  products/sums dedup by type (blocked on #1). Labeled dup (`(x=1, x=1)`) — also not
  rejected at parse today.
- **Blocked on #1** (is selection by type, by position, or by label?).

## 9. Refinement types (D12) — Tier B is an accepted hole

- **Tier A (intended, not built):** `(Int & n % 2 == 1)` — a type carrying a
  value-world predicate, checked at the value→type seam (comptime-known → compile
  error; runtime → inserted check). Reuses `&` + the evaluator.
- **Tier B (accepted unbuilt hole, H5):** prove predicates survive operations
  (`Odd + Odd ⟹ Even`) and elide checks — needs an SMT solver (F*/Dafny). The seam
  is an implementation gap behind shared syntax, never reserved surface syntax.
- **Author wants Tier B as the north-star**, Tier A as the reachable now. Neither
  built.

## 10. The universe question — `Type : Type` (settled-ish, flagged)

**D11 committed `Type : Type` (no kind tier, casing law is two-tier absolute).**
Author later reopened ("did I actually want no kinds, or was I agreeing without
understanding?"). Unmushed into: ① kind *naming tier* (killed, ceremony) — settled;
② kind-*checking*/HKT (available under `Type:Type`, not built) — open, fine; ③
universe hierarchy for machine-checked proofs (foreclosed by `Type:Type`) — the only
real cost, and author disowns dependent proofs. **Recommendation on the table: keep
`Type:Type`, it's reversible if a concrete need for dependent proofs ever appears.**
Not finally re-confirmed after the reopen.

## 11. D8 tail — primitive names as type-values in value position

**Settled:** undeclared PascalCase `Foo` → error (shipped). **Open:** which primitive
names (`Int`, `Str`, `Bool`, …) should resolve as type-*values* when used in value
position (`t = Int`)? Today a bare `Int` in value position — does it error or yield a
type-value? Mirror the checker's `named_type` set, or not? The retired `kind` is
gone; a future comptime `level_of` (Zig `@TypeOf`) is the readmission path *if* a
need appears. Not built.

---

## Smaller / parked

- **`Fn` type (H3):** higher-order params annotate `f: Fn`, treated as
  compatible-with-anything. A real function type or an explicit hole — undecided.
- **`List` primitive (H2):** hardcoded, not the `nil | cons` ADT the algebra wants.
  Needs recursive-type equality. Deferred.
- **`.=` mutation** (`x .= f`) — the `op=` rule applied to `.`. Mentioned, not designed.
- **Existential unpacking** — `exists a, …` elimination form. Mentioned, not designed.
- **Parameterized sum declarations** — `Result(t, e) = …` (LHS type-function). Needed
  for al-in-al's AST; not built. Ties to #3 (generics surface).
- **Self-hosting** — lexer then parser in al. The v1.0 north-star. Not started.
- **Compile target (A8)** — wasm-gc vs native vs self-hosted, deliberately undecided
  until the semantics land.
- **`true`/`false` capitalization** — asked, answered NO (they're values, lowercase;
  capitalizing = Haskell's rejected constructor-namespace). Settled, noted here only
  because it recurs.
