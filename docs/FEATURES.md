# al — feature backlog

Planned features beyond the current untyped value fragment. Not yet built;
this is the design queue. Ordering is rough priority, not commitment.

## Guiding law: symbols vs keywords

**The algebra is symbolic; the engineering is keywords.**

- Symbolic (the math of the language): `| , -> + - * / % ^ : = .` — types,
  values, binding, projection. The fundamentals.
- Keyword (software-engineering scaffolding): visibility, modules, `async`,
  `const`, effects. Anything that is *tooling around* code rather than the
  value/type calculus itself.

Rule of thumb: if it would appear in a math paper about the type system, it's
a symbol. If it exists to organize or qualify code, it's a keyword.

## Types (deferred, then mandatory-annotation)

Runtime stays **dynamic** for now. When types land, the first cut is
**mandatory annotations** — no inference engine. `n: Int -> n + 1`. The
annotation slots already parse and are currently discarded. Inference
(Hindley-Milner over rows + existentials) is a later, large effort.

## Visibility

Keyword modifiers on bindings / record members: `pub`, `prv` (private), and
room for more (`pub(module)`-equivalents — TBD, keep it small).

```
Point = (
  pub  x: Int,
  pub  y: Int,
  prv  cached_norm: Int,
)
```

Visibility is a property of a *member*, which means it belongs to records (see
Modules). Default visibility (pub or prv) — undecided.

## Modules / namespaces — RESOLVED, no special case

**A module is a record. There is no `module` keyword.** A module is built by a
block that returns a record of its bindings; `.` projection (already in the
language) is member access. Three pieces, all already present or one small
shorthand:

1. **Block scope gives mutual reference.** A block (`{ ... }`) is a scope, so a
   binding can call its siblings — what record fields (independent expressions)
   cannot do.
2. **Field shorthand** (DONE): a lone variable in a record labels itself —
   `double` desugars to `double: double` (like Rust's field init shorthand).
   This kills the re-export wart. Works in any record literal, not just
   modules — orthogonal, not special-cased.
3. **Visibility is structural — two levels, no keyword.** Public = "in the
   returned record." Private = "not in it." The export list *is* the public
   surface.

```
math = {
  helper = n: Int -> n + 1          // private — not exported
  double = n: Int -> helper(n) * 2
  quad   = n: Int -> double(double(n))
  double, quad                       // public surface (shorthand)
}
math.double(10)   // 20
math.quad(3)      // 18
// math.helper → unbound; never exported
```

A single-export block returns that value bare (`{ ...; double }` is `double`,
not a one-field record) — a one-symbol module collapses to its symbol.

Why only two visibility levels: `pub(crate)`-style intermediate levels need a
containment hierarchy (crate/package/file) to attach to. al has none yet — a
module is a value, not a tree node. Add a third level only when compilation
units exist. Read-vs-write visibility is a *separate axis* that rides with
mutation (`.=`), not a third point on this scale. ML and Go both ship binary
visibility; it is sufficient.

### Multifile — the filesystem IS the namespace (DONE)

No `import` statement. The project is one ambient record rooted at the
directory containing **`.seed.al`** (the project marker, itself written in al).
Names resolve scope-chain first, then against the root tree:

- `<root>/std/` (a directory) → a lazy `Dir` namespace value
- `<root>/std/math.al` (a file) → its module record, evaluated once and cached

`.` projection walks both, so `std.math.gcd` is: ambient `std` (dir) → `.math`
(file/module) → `.gcd` (record field). No import, no boilerplate.

```
std.math.gcd(48)(36)        // 12 — std/ resolved from the project root
```

`.seed.al` defines the root and holds project config as an al record
(`name`, `version`, `prelude`). The root is found by walking ancestors for
`.seed.al`; absent a marker, the entry file's own directory is the root.

Footgun (accepted): a bare PascalCase `Foo` resolves to `<root>/Foo.al` if it
exists, *before* falling back to a bare constructor — filesystem contents can
shadow constructors. Natural consequence of "filesystem is the namespace";
PascalCase filenames are unusual, so it rarely bites.

### Prelude = explicit dependency declaration (DONE)

al is **dumb by default**. Local project files resolve via the directory chain
(your own structure), but root-level namespaces — `std` and external **pods**
(the dependency unit; a seed pod holds modules) — resolve *only* if listed in
`.seed.al`'s `prelude`. A declared pod is bound into the root scope, so it is
available — qualified, e.g. `std.math.gcd` — in every file.

```
// .seed.al
prelude = ["std"]        // pods this project depends on
```

Remove `std` from the prelude and `std.*` stops resolving. This keeps
dependencies explicit (Cargo-like) while local structure stays ambient.

A declared pod is found by walking the project root and its ancestors, so a
nested project (e.g. `examples/calc/` with its own `.seed.al`) shares an
ancestor's pods — the repo's `std/` — without copying. Sibling `.al` *files*
resolve ambiently at every level including the project root; sibling
*directories* resolve as pods only below root (so `std` must be prelude-named,
never picked up implicitly).

Open: a folder's own bindings (a `mod.al`-style self file); type members in
records (needs the type layer); real pod fetching/versioning beyond local std.

## Typeclasses / "traits" = record dictionaries

al needs **no dedicated trait feature**. A trait is a *record of functions* (a
dictionary); an impl is a *value* of that record for one type; a generic
function takes the dictionary as an argument. This is precisely what Rust
traits and Haskell typeclasses desugar to (Wadler & Blott 1989: typeclasses =
explicit dictionary passing), and it works in al **today** — see
`examples/traits`:

```
int_show  = (show: (n) -> "Int(" + show(n) + ")")   // an impl = a record value
display   = (dict, x) -> dict.show(x)                // generic over the dict
display(int_show, 42)                                // "Int(42)"

int_ord = (lt: (a, b) -> a < b, eq: (a, b) -> a == b)
min_by  = (ord, a, b) -> ord.lt(a, b).(True -> a, False -> b)
min_by(int_ord, 9, 4)                                // 4
```

So the design map (same collapse as modules=records, generics=functions):
- **trait** = a record *type* (a product of function signatures)
- **impl**  = a record *value* for a specific type
- **bound** = an ordinary argument (the dictionary)
- **method call** = `.` projection on the dictionary — already how al works

What's missing without the type layer is only the **implicit** selection —
"find the right `Ord` for this type and pass it automatically." Today the
dictionary is passed by hand (explicit, like an ML functor). When types land,
implicit dictionary resolution is sugar layered on top; the runtime model
above is unchanged. There is no separate trait machinery to design — just
records + (later) inference-driven selection.

## Mutation & ownership — purity makes ref/move invisible (RESOLVED)

Move-vs-copy-vs-ref is only observable under *mutable aliasing*. al is pure
(rebinding + capture-by-value), so there is no mutation to leak through an
alias — the distinction vanishes. It is an **invisible implementation
optimization** (small values copied, large values shared by refcount, escape
analysis where it pays), never surfaced as `&`/`move`/`ref` syntax. The "color
of a reference" only returns with the `state` effect, which rides with effects.

### Loops as functions — `for` is `each` (DONE)

al has no loop construct. `for` lives in `std/list.al` as an ordinary
function: apply a body to each element for its effect, return Unit. The
functional shape of `for x in xs: body`, no imperative control flow, no
mutable accumulator. Accumulation uses `fold`; iteration-for-effect uses
`for`/`each`.

```
list.for(words)(w -> print(w))
```

## Mutation — rebinding, not mutation (RESOLVED)

al stays **pure**. What looks like mutation is **rebinding** (shadowing): `x =
x + 1` introduces a new immutable binding named `x`, it does not change a cell.
Like Rust's `let x = 1; let x = x + 2;`.

- **Closures capture by value.** A closure snapshots the values it references;
  later rebindings of those names do not affect it. This is what makes
  "rebinding, not mutation" observable and keeps functions pure.
- **No mutable cells, no loops.** Accumulation is `fold`; iteration-for-effect
  is `for`. Both pure.
- The enemy is **monads**, not purity — Haskell's pain was monadic effect
  encoding (return-type wrappers, `do`-notation, transformer stacks), not
  immutability itself. al avoids it by tracking effects on the *arrow* (see
  below), not by wrapping return types.

Genuinely stateful algorithms (shared mutable state) are deferred to the
`state` algebraic effect, not a mutable cell or loop. Only add it when a real
program needs it.

**Implementation caveat (current code):** the evaluator presently uses a
shared `RefCell` scope chain with late binding — which is *not* capture-by-
value, but is what makes recursion work today. Switching to true
capture-by-value requires immutable scope frames where rebind pushes a
shadowing frame (so recursion still resolves the name at call time). Recorded
as a known gap; not yet observable since no example captures a then-rebound
variable.

## const & async — design day one, build later

Both are **effects**, and effects are the cure for function coloring.

### The coloring problem (Nystrom)

When `async` (or `const`) is a *fixed* part of a signature, it infects callers:
async can only be called by async; const fn can only call const fn. The world
splits in two ("red/blue functions"). Writing `map` once that works in both
worlds becomes impossible — you need `map` and `async_map`.

### The cure: effect polymorphism

Color is **not** a fixed attribute. A function's color is the **union of the
effects of the operations in its body**, inferred. A higher-order function
inherits its argument's color:

```
map(f)   // async iff f is async; const iff f is const. Written ONCE.
```

- `const` = the **bottom**: empty effect set, pure, compile-time evaluable. A
  pure function is usable in *every* context.
- `async` = adds a `suspend` effect. `io` = adds an `io` effect. etc.

Effects are a **set/lattice, not a scale.** `const` is not "less async" — it is
"no effects." A function may be `async` and `io` but not `const`. There is no
single color axis; there is a set of effect flags, and a signature carries
their union.

### al-native notation

Effects ride on the arrow, composing like the rest of the algebra:

```
A -> B               // pure  (no effects)
A -> B ! {async}     // may suspend
A -> B ! {async, io} // suspends and does IO
A -> B ! {}          // explicitly pure == const-eligible
```

The `!` and effect set are the only new syntax; the arrow is unchanged.
Effects compose along `->` and are inferred for un-annotated bodies, so a
single definition is async/sync/const-polymorphic when its body permits.

### Prior art to steal from

- **Koka** — algebraic effects + effect inference; the reference design.
- **Rust keyword generics** (`?async`, maybe-const) — the same goal bolted onto
  a fixed-color language; shows the retrofit pain al avoids by designing it in.
- **Algebraic effect handlers** (Eff, OCaml 5) — if effects become first-class
  enough to *handle*, not just track.

## Smaller / unsorted

- I/O beyond `print` (read, file access) — needs the `io` effect above.
- String operations (split, slice, length) as builtins or prelude.
- Float literals — blocked on resolving the `.` operator overload (decimal vs
  projection vs reverse-apply).
- `.=` mutation (`x .= increment`) — the `op=` rule applied to `.`.
- Existential unpacking — eliminate `exists a, …`.
- Sum-type enforcement — make `Shape = Circle | Square` actually constrain
  construction/match (gateway to the type layer).
- **Lists: primitive `[]` vs ADT.** `[a, b, c]` is currently a built-in
  primitive (added pragmatically so the prelude's map/filter/fold had a
  collection). The cohesive, al-native alternative is a recursive sum —
  `List(a) = Nil | Cons(a, List(a))` — with `[...]` as sugar. Decide whether
  lists stay primitive or become an ADT once sum types are enforced. The
  algebra argues for ADT; pragmatism argued for the primitive.
- Match is type-dispatch (DONE, dynamic form): an arm annotation `n: Circle`
  dispatches on a tagged value's constructor (binding its payload); against a
  primitive the annotation is an ignored type hint that always matches. This
  unifies typed params (`n: Int -> ...`) and tag-match arms (`r: Circle ->
  ...`) into one construct. When types land, the annotation becomes enforced.
