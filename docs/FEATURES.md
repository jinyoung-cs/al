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

## Types (checked statically; runtime stays dynamic)

Runtime stays **dynamic**. `alda check` is a separate pass that **requires every
bound function to annotate its parameters *and* its return type** (via trailing
body ascription, `-> body: Ret`). There is no loose mode — full annotation is
the law, not an opt-in; later we may *relax* rules via config (a `clippy.toml`
analogue), never loosen the default. Anonymous lambdas are exempt (types obvious
from context, like Rust closures vs `fn` items). Bindings never *need* a
left-hand type — the right-hand expression fully qualifies itself inline (`x =
5: Int`), so the type lives with the value, not the name.

**Precise framing — "no global inference" ≠ "no unification".** Mandatory
annotations dodge full Hindley-Milner *whole-program inference* (you never
have to guess a binding's type from its uses). But the ergonomic features
below all require **local unification / constraint solving**, and the earlier
claim that they're "just sugar over no inference" was wrong:

- **Implicit trait/dictionary selection** is type-directed: to pick the `Ord`
  for `min(a, b)` the checker must unify the dictionary's type parameter with
  `a`/`b`'s type. That is local inference.
- **Effects** are *not* inferred (see Capture groups): a capability is captured
  explicitly in a `[...]` group and visible in the signature. No row inference,
  no bubbling — coloring is accepted as the price of avoiding global inference.
- **Existential elimination** and **HKT kind-checking** need
  skolemization / a kind-checking pass — not free.

So the honest plan is **bidirectional type checking with local unification**,
not "annotation-checking only". Annotations are mandatory at *binding
boundaries* (function params, top-level bindings); within an expression the
checker propagates and unifies. The traits-implicit / effects / HKT features
are gated on this, and on a **coherence story** (which impl is *the* `Ord
Int`?) that the module-as-record design still needs a plan for — orphan/overlap
rules are the genuinely hard part, not sugar.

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
  helper = (n: Int) -> n + 1          // private — not exported
  double = (n: Int) -> helper(n) * 2
  quad   = (n: Int) -> double(double(n))
  double, quad                        // public surface (shorthand)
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

### `src/` layout (DONE)

A structured project keeps its sources under **`src/`** (Rust-like): the
manifest `.seed.al` sits at the project root, sources live in `src/`, and the
ambient namespace ceiling is `src/` — so `lib.math` from `src/main.al` resolves
`src/lib/math.al` without naming `src`. Pods (`std`, external deps) and the
manifest stay at the *project* root, outside `src/`, reached by the same
walk-up. When `src/` is absent the root *is* the namespace ceiling, so flat
single-file scripts (`alda run foo.al`, no project) keep working unchanged.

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
nested project shares an ancestor's pods — the repo's `std/` — without copying.

Within a project, **both `.al` files and subdirectories resolve ambiently** at
every level of the directory chain, so a project organizes its own code into
folders freely (`lex/`, `parse/`): `lex.scan.scan(src)` walks `lex/` →
`scan.al` → its `scan` binding. External pods like `std` live *outside*
the project (reached by walking up) and stay prelude-gated — al is dumb about
*dependencies*, not about its own code.

### Folder self-module — `name.al`, not `mod.al` (DONE)

A folder may carry a **same-named** file that *is* the folder's module: `geo/`
with `geo/geo.al` resolves `geo` to that file's module value, not a directory of
files. So `geo.area` projects the self-module's own exports — the file is the
folder's public surface and encapsulation boundary, re-exporting siblings as it
chooses. This is al's answer to Rust's `mod.rs`/`mod.al`, but named after the
folder (never the fixed `mod.al`) and **never required**: a folder without a
self file stays an ambient `Dir` where each `.al` resolves directly
(`lex.scan.scan`). Enforced from day one — only
`name.al` is recognized; there is no `mod.al` special case.

Open: type members in records (needs the type layer); real pod
fetching/versioning beyond local std.

## Generics — type variables, containers, bounds (BUILT)

Three levels, kept distinct. A **universal** is a *value* whose type quantifies
over a type variable; a **type function** is a *type* parameterized by a type;
a **kind** classifies type functions and stays invisible (inferred from arity,
never written) until HKT.

```
// universal value — `A` is a free, implicitly-quantified type variable
id  = (x: A) -> x: A                 // ∀A. A -> A
min = (x: A, y: A) -> x: A & A: Ord  // ∀A. (A,A) -> A, where A is Ord

// type functions — Ord and HashMap are siblings, both `Type -> ... -> Type`
Ord     = (lt: (A, A) -> Bool, eq: (A, A) -> Bool)
HashMap = (buckets: List(List((K, V))), size: Int)
```

**Casing carries the distinction, strictly enforced:** in *type position* a
PascalCase name that names a declared type (`Int`, `Shape`) is that type; a
PascalCase name that names none (`A`) is a fresh type variable; a lowercase name
is a *value*, which is a type error there. A variable resolves per call site by
**local unification** — `id(5)` checks as `Int`, `id("hi")` as `Str`, no
whole-program inference. (`src/types.rs`: `Type::Var`, `unify`, `apply_subst`.)

**Containers** are type variables applied to a constructor: `List(A)`, and a
parameter may be annotated with a function type, `(A) -> B`. Element and result
types flow through the same unification.

### Bounds — `&`, not `where`

A constraint clause trails the function value with `&` (no keyword): `&` reads
as "and also", conjoining the return-type ascription with one or more
`var: Trait` constraints.

```
min = (x: A, y: A) -> x: A & A: Ord            // one bound
foo = (x: A, y: B) -> x: A & A: Show, B: Show  // independent vars, comma-sep
```

Same-vs-different type is expressed by **reusing or not reusing** the variable
name (`(x: A, y: A)` same; `(x: A, y: B)` different) — strictly more expressive
than `impl Trait` (which can't say "same"), as expressive as Rust's `<T> where`,
in one form. Cross-variable and return-only constraints (the cases inline-on-a-
param can't reach) are exactly what the trailing `&` clause is for.

### Traits, impls, coherence (BUILT)

A **trait** is a record *type* (the dictionary shape); an **impl** is a record
*value* registered by a trailing ascription to the applied trait type; a
**bound** desugars to an implicit dictionary parameter.

```
int_ord = (                              // an impl: a value of type Ord(Int)
  lt = (x: Int, y: Int) -> x < y: Bool,
  eq = (x: Int, y: Int) -> x == y: Bool
): Ord(Int)                              // trailing ascription REGISTERS it

min = (x: A, y: A) -> (x |> lt(y)) |> (true = _ -> x, false = _ -> y): A & A: Ord
min(3, 5)   // never `min(int_ord, 3, 5)` — the impl is found and threaded
```

The checker registers `(Ord, Int) -> int_ord`; a second impl for the same pair
is an **overlap (coherence) error**. At a bounded call, the type each bound
variable resolves to must have a registered impl, else an error names the
missing `Ord(Int)`. Unresolved variables stay gradual.

**Implicit resolution runs (DONE).** A bounded call resolves its dictionary by
the argument's runtime type and threads the impl's methods into the call scope,
so `min(3, 5)` runs — no explicit `min(int_ord, 3, 5)`. This is the Wadler-Blott
implicit-dictionary desugaring, applied at the call boundary (`thread_dictionaries`
in `eval.rs`).

**Coherence under structural typing** is the subtle part: al records compare by
shape, so *any* `(lt: …, eq: …)` record structurally *is* an `Ord(Int)`. The
trailing `: Ord(Int)` ascription is what promotes a plain record into *the*
registered impl — restoring nominality exactly at the registration boundary
without making all records nominal. Still **deferred**: the orphan rule (an impl
must live in the module owning the trait or the type) needs cross-module
visibility the single-file checker lacks. Also deferred: resolution keys on the
*argument's* runtime type, so a bound whose variable appears only in the result
(return-position trait polymorphism) can't resolve yet.

## Typeclasses / "traits" = record dictionaries

al needs **no dedicated trait feature**. A trait is a *record of functions* (a
dictionary); an impl is a *value* of that record for one type; a generic
function takes the dictionary as an argument. This is precisely what Rust
traits and Haskell typeclasses desugar to (Wadler & Blott 1989: typeclasses =
explicit dictionary passing), and it works in al **today** — see
`examples/traits`:

```
int_show  = (show = (n) -> "Int(" + show(n) + ")")   // an impl = a record value
display   = (dict, x) -> dict.show(x)                // generic over the dict
display(int_show, 42)                                // "Int(42)"

int_ord = (lt = (a, b) -> a < b, eq = (a, b) -> a == b)
min_by  = (ord, a, b) -> ord.lt(a, b) |> (true = _ -> a, false = _ -> b)
min_by(int_ord, 9, 4)                                // 4
```

So the design map (same collapse as modules=records, generics=functions):
- **trait** = a record *type* (a product of function signatures)
- **impl**  = a record *value* for a specific type
- **bound** = an ordinary argument (the dictionary)
- **method call** = `.` projection on the dictionary — already how al works

The explicit form (passing the dictionary by hand, like an ML functor) works
today; the *runtime* model never changes. What's missing is **implicit
selection** — "find the right `Ord` for this type and pass it automatically" —
and that is **not** mere sugar. It needs two non-trivial pieces from the type
layer: (1) type-directed *local unification* to pick the dictionary from the
argument types, and (2) a **coherence system** — orphan/overlap rules so there
is exactly one `Ord Int`. The module-as-record design *complicates* (2): if a
module is just a value, what boundary forbids two modules each defining `Ord
Int`? That's an open design problem, not a layer of sugar. The explicit
dictionary stays available regardless.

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
  immutability itself. al avoids it with explicit **capture groups** (see
  below) — an effect is a captured capability, not a return-type wrapper — and
  eager block order for sequencing, so no `>>=`.

Genuinely stateful algorithms (shared mutable state) are deferred to the
`state` algebraic effect, not a mutable cell or loop. Only add it when a real
program needs it.

**Implementation (DONE):** each statement-level binding threads a fresh scope
frame — the binding's own name is in scope while evaluating its value (so
functions self-recurse), but a later rebinding pushes a new frame earlier
closures never see, giving capture-by-value. `eval_program` returns the
resulting env; the REPL threads it for binding persistence, and prelude
bindings are promoted into the shared root scope so modules see them.

## Capture groups — explicit capture, effects, laziness (design; build later)

One construct `[...]` in front of a lambda's params lists what the closure
**closes over**. It unifies three things that are all "the environment a
closure carries":

```
plain  = [x](n: Int) -> x + n: Int        // capture a value explicitly
effect = [io](n: Int) -> { io.print(n) }  // capture a capability (an effect)
lazy   = [x, y]() -> x + y                // capture + defer — a thunk, forced when called
```

A capability like `io` is just a captured value (a record of effectful
functions); an effect *is* a capture. A thunk is a nullary lambda whose `[...]`
snapshots what it will need when forced. Same mechanism, three uses.

### The rule — optional, but all-or-nothing when present

Capture stays **implicit by default** (capture-by-value, as built). `[...]` is
**not required**. But *if* a closure writes a `[...]` group, it must list
**every** capture explicitly — no mixing implicit and explicit. This ratchets
one way on purpose: strict-when-present can later relax to a lint-only or
inferred mode; a lenient default could never tighten without breaking code.

```
f = (n: Int) -> x + n: Int       // fine — implicit capture of x
f = [x](n: Int) -> x + n: Int    // fine — explicit, complete
f = [](n: Int) -> x + n: Int     // ERROR — declared a group, omitted x
```

### Effects: explicit, not inferred

al does **not** infer-and-bubble effects (that would be the cross-function
inference al rejects for types). An effect is a capability you capture and
pass; it is **visible in the signature** because it sits in the `[...]` group.
The cost is coloring — a caller that wants `io` must itself capture `[io]` to
thread it — accepted deliberately as the price of legibility over inference.

```
log_all = [io](xs: List(t)) -> { xs.for([io](x) -> io.print(x)) }: Unit
```

### Laziness: opt-in thunks, never pervasive

Pervasive laziness (Haskell/Nix) divorces *when* code runs from *where* it is
written — hard to read, hard to debug. al stays **eager**; laziness is an
explicit thunk `[caps]() -> body`, forced by calling it. Sequencing of effects
is just block order (`{ a; b; c }` runs top-to-bottom) — no `>>=`, no monad,
because eager evaluation already orders the effects.

### Prior art

- **Koka / OCaml 5 effect handlers** — for *handling* effects at the edges
  (installing a mock `io` in a test); a capability handle is the natural
  injection point. Rows-on-the-arrow inference (Koka-style) is deliberately
  *not* adopted — it needs the global inference al avoids.
- **Rust closures** `move |x| ...` — explicit capture; `[x]` is the same idea,
  reused for effects and thunks.

## Smaller / unsorted

- **Floats (DONE).** `3.14` literals — the lexer resolves the `.` overload at
  lex time (digit-dot-digit is a decimal; otherwise `.` is projection).
- **Pipe `|>` (DONE).** `x |> f` ≡ `f(x)`; `x |> f(args)` ≡ `f(x, args)` (the
  piped value is prepended as the first argument). Left-associative, looser than
  every value operator, so a whole expression pipes as one argument. Desugars at
  parse time to a plain forward `Apply` — it shares no machinery with `.` (the
  pipe feeds a value *outward*; elimination reads a value's own structure), so it
  is future-proof against the `.`-purity change below. The one admitted
  non-derived convenience (left-to-right reading).
- **`.` = projection, not reverse-application and not match (DONE).** `.` projects
  the left by the right: a product member by label (`r.x`) or index (`r.0`), or a
  module child (`dir.child`). It never resolves a name in outer scope, never
  reverse-applies, and never matches — a `.`-on-a-record is a hard error directing
  you to `|>`. Match is *application* of a handler record (`sum |> handlers`), not
  a `.` form (D9): a handler record is a function `Sum -> C`, and `.` reading
  *into* a value can't be the outward feeding a match is. UFCS is fully gone; std,
  the tour, and tests all pipe. Projection also works one height up: `Point.x` on a
  *type*-value yields that member's type (`Int`) — the mirror of `point.x` (D5).
  `.arm?` keeps `.` (reads the value's own label — projection-like). STILL DESIGN:
  replace positional `.0` on unlabeled products with by-type selection (`.Int`) and
  forbid duplicate-typed unlabeled products (`(Int, Int)`) — the D-set piece.
- **String ops + file I/O (DONE).** `split`, `slice`, `chars`, `join`,
  `read_float`, `read_file` are builtins; `std/str` derives `size`, `lines`,
  `take` in al. No effect system was needed — the natives are plain functions.
- **Typed sum payloads (DONE).** `Result = ok: T | err: E`; `.arm?` infers the
  named arm's payload type. The *parameterized* form `Result(T, E) = …` (an
  LHS type-function) is still future.
- Still wanted: stdin/`write_file`, string interpolation, int↔float conversion.
- `.=` mutation (`x .= increment`) — the `op=` rule applied to `.`.
- Existential unpacking — eliminate `exists a, …`.
- Sum-type enforcement — make `Shape = circle: Int | square: Int` actually
  constrain construction/match (gateway to the type layer).
- **Lists: primitive `[]` vs ADT.** `[a, b, c]` is currently a built-in
  primitive (added pragmatically so the prelude's map/filter/fold had a
  collection). The cohesive, al-native alternative is a recursive sum —
  `List(a) = nil | cons: (a, List(a))` — with `[...]` as sugar. Decide whether
  lists stay primitive or become an ADT once sum types are enforced. The
  algebra argues for ADT; pragmatism argued for the primitive.

## Known issues (from adversarial review)

Confirmed but deferred, mostly to the type layer:

- **Constructor tags are global strings — no nominal scoping.** `ok`, `err`,
  `true`, `some` collide across unrelated sums; a `true`-tagged value matches a
  `true = …` handler regardless of which sum it "belongs" to, and a nullary tag
  handler matches a same-named payload-carrying value. Needs the type layer to
  scope constructors to their declaring sum.
- **Multi-param destructuring is positional, ignores labels.** `(a, b) ->`
  applied to `(b: 2, a: 1)` binds `a=2, b=1`. Acceptable while products are
  positional tuples at call sites; revisit if record-style argument passing is
  wanted.
- **`f g(x)` juxtaposition trap** stands (style-guide-only ban). A lint, or
  making application require parens, would close it.
- **Directory-chain resolution is dynamic-scope-like:** a file's bare-name
  resolution depends on what files exist on disk, and a module resolves names
  from *its own* directory, not the caller's. Predictable but not lexical.

Resolved since this list was written: error handling (`std`'s `Result`/`Option`
+ `.arm?` for propagation); multi-way conditionals (now a handler record applied
to a sum, `sum |> handlers` — the `if`/`else`/`is`/`ret`/`match`/`try` keywords
are all removed, and `.()` too: match is application, `.` is projection-only, D9);
circular imports (caught with a clear error via the `loading` set, not the depth
guard). The **global-string-tags** issue above is the target of the sum-dissolve
(D6/D7): construction becomes the labeled-value literal `(ok = 5)` stored
structurally, so constructors stop being global names.

## Bootstrap (north star) — graduates al to v1.0

Self-host: rewrite the front end (lexer + parser) in al — it is string→tree
transformation al can express — keeping the backend in Rust. The bytecode VM
already exists (`src/vm/`) and runs the compiled AST. Most prerequisites are now
in place: string processing (`chars`/`split`/`slice`), file I/O (`read_file`),
sums + records for the token/AST types, recursion. The realistic sequence: (1)
lexer in al (`Str -> List(Token)`); (2) parser in al (`List(Token) -> AST`). A
symbol table, if one is wanted, is written in al as a sum type (not a builtin —
the speculative `Map` builtin was removed; construction stays structural). When
al lexes and parses al, it has earned
**v1.0.0**. The backend stays Rust indefinitely; front-end-first is the standard
bootstrap path.
