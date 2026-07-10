# al — one algebra, two levels

al has one idea: **the same operators build values and types.** `+ * ^` on
numbers; `| , ->` on types. They line up by *cardinality* `|·|` — the count of
values a type has:

| operator | values | types | cardinality |
|---|---|---|---|
| sum      | `1 + 2` | `A \| B` | `\|A\| + \|B\|` |
| product  | `3 * 4` | `A , B`  | `\|A\| * \|B\|` |
| function | `2 ^ 8` | `A -> B` | `\|B\| ^ \|A\|` |

`Void` (empty, `|Void|=0`) and `Unit` (single, `|Unit|=1`) are the identities:
`A | Void ≅ A`, `A , Unit ≅ A`. They are named types, not the numerals.

The goal: once `A -> B` and `a -> b` read as the *same operator at two
heights*, the wall between compile-time types and runtime values dissolves.

---

## Products are sets of types

`A , B` is a **set** of types — unordered, duplicate-free. A label in a record
type (`x: A`) mints a *fresh* type, so `x: Int` and `y: Int` are distinct
members and the set stays legal. Set uniqueness gives two rules free: `Int, Int`
is illegal (duplicate) and `x: Int` can't repeat.

A labeled type `x: Int` is a **distinct type, isomorphic to `Int`, with NO
subtyping** — the label is part of the structure, so `x: Int ≠ Int`, and the `Int`
comes out only by *explicit projection* (`.x`), never by implicit coercion.
(al's backbone is Fω, which has no subtyping; a coercion would be an undeclared
departure from it. See DECISIONS.md D1.)

(In a record *value* the fields use `=` — `(x = 1, y = 2)`; the type of that
record is `(x: Int, y: Int)`. `:` ascribes a type, `=` fills a value.)

---

## Generics, constructors, kinds — all just `->`

A *kind* classifies types like a type classifies values; base kind is `Type`.
A type parameter is an ordinary parameter of kind `Type`. What a thing
*returns* tells you which of two distinct constructs it is:

```
id  = (x: A) -> x: A                       // returns a VALUE → universal (∀)
Map = (k: Type, v: Type) -> (… : Type)     // returns a TYPE  → constructor (Fω)
```

- **Universal (∀):** a *value* whose type quantifies over `A`. The variable is a
  free PascalCase name in type position (one that names no declared type),
  **implicitly** quantified and inferred per call site — you never pass it
  (`id(5)`, not `id(Int)(5)`). `length : (List(A)) -> Int` can't inspect
  elements; the ∀ proves it.
- **Type constructor / HKT:** a type *function* — give it types, it builds one.
  Its parameter is **explicit** (`(k: Type, …)`) because you apply it by name
  (`Map(Str, Int)`), so its arity must be visible. Being able to take a
  parameter of kind `Type -> Type` is what Rust *lacks* (no HKT), which is why
  `Iterator`/`Future`/`Option` each reimplement `map`.

The asymmetry is the point: a universal's variable is *quantified and inferred*
(so it stays implicit and free); a type function's is *abstracted and applied*
(so it is bound explicitly and its arity shows). Same `Type`-kinded-parameter
machinery, opposite surface — because one is never written at the use site and
the other always is.

---

## Existentials (∃) — a product with a hidden type

Dual of ∀: the *producer* picks the type and hides it; the caller gets only the
interface. A closure is the everyday case — its captured environment's type is
existential. So is `dyn Trait` / `impl Trait` (return) in Rust.

```
Widget = exists A, (self: A, render: (A) -> Pixels)
ui = [button, slider, label]: List(Widget)    // different types, one list
```

∀ vs ∃ in one line: `(x: A) -> A` — caller picks `A`. `exists A, …` — producer
picked `A`, caller can't see it.

---

## Elimination = the exponent laws

The three exponent laws say how `->` meets `|` and `,`. The verbs:

| type | verb | how | law |
|---|---|---|---|
| `A -> B` | **call** | give an `A`, get a `B` | — |
| `A , B`  | **project** | `v.label` or `v.Type` | `C^(A·B) = (C^B)^A` |
| `A \| B` | **match** | apply a *product of handlers* | `C^(A+B) = C^A · C^B` |

**`.` is projection, and projection only** — eliminate a product by naming a
member: `record.x`, `module.member` (a module is a product of its children). The
selector is drawn from the left value's own structure; `.` never looks a name up
in outer scope, so a missing member is always an error, never a fall-through.

A product member is selected by **label** (`.x`) or, when unlabeled, by its
**type** (`.Int`). Type-selection needs a unique target, so an unlabeled product
may not repeat a type: `(Int, Int)` is illegal (a set has no duplicates and no
unique selector) — label them, `(x: Int, y: Int)`. There is no positional `.0`:
position is not a property of a set.

**Match is not a `.` operation — it is application.** The sum law is the payoff:
`(A | B) -> C ≡ (A -> C) , (B -> C)`. A function from a sum **is** a product of
one handler per case — so `match` is not a keyword and not a `.` form; a handler
record *is* a function `Sum -> C`, and you eliminate a sum by **applying** it:

```
Shape = circle: Int | square: Int
area = (circle = r -> 3 * r ^ 2, square = s -> s ^ 2)    // : Shape -> Int
my_shape |> area                                         // subject-first (idiomatic)
area(my_shape)                                            // same thing, forward
(circle = 5) |> (circle = r -> 3 * r ^ 2, square = s -> s ^ 2)   // inline
```

Why not `.` for match? `.` reads *into* a value by its own structure — the sum
in `my_shape |> handlers` is the *argument fed to* the handler-function, pointing
*outward*, not read into. Reusing `.` for both would be reverse-apply wearing
projection's glyph. So match rides application (`|>` or `f(x)`), and `.` stays
purely inward. (`.arm?` — propagating elimination — *does* keep `.`: it reads the
value's own label, no external handler, genuinely inward.) `,` builds a product
when you make data and splits a sum when you handle it — sum and product are
duals, and `,` sits on both sides of the mirror.

**Pipe `|>` is the idiomatic match surface.** `x |> f` is `f(x)`, feeding the
left *outward* as an argument. It is reverse-application sugar for left-to-right
reading (`xs |> map(f) |> filter(g)` over `filter(map(xs, f), g)`) — an admitted
convenience the algebra does not derive (H1). Match being spelled `|>` means the
core sum-eliminator rides that convenience: derivation genuinely fails for a
left-to-right sum eliminator without either a hole or reverse-apply sugar, so H1
carries it deliberately (A9). The un-sugared form is plain application `f(x)`.

**Caveat — the mirror is one-directional pedagogy, not a free algebra.** Only
`C^(A+B) = C^A · C^B` (function *from* a sum = product of handlers) holds.
The other exponent law does **not** transfer: `C -> (A | B)` is *not*
`(C -> A) , (C -> B)` — a function *into* a sum is a single function that
returns one branch, not a product. Likewise value `^` is not commutative-ish
with `->`: `A -> B` and `B -> A` are unrelated types. Use the cardinality
analogy to *remember* sum/product/function, not to *derive* identities — the
formal backbone is System Fω, and only the laws stated here apply.

---

## Prior art

- **Algebraic notation as syntax** — ADTs are named for this arithmetic
  (Haskell/ML/F# have the algebra; none spell it `| , ^`). al's niche.
- **System Fω** — the ∀/∃/kinds/type-functions backbone. al ≈ Fω with
  arithmetic notation and no ceremony.
- **1ML** — collapses modules and core so ∀/∃ are first-class and uniform;
  closest in spirit.
- **Idris / Agda** — type params *are* ordinary function params (the move al
  makes). The deep end is dependent types: types indexed by values
  (`Vec(n, a)`), where the value/type blur becomes total. al's value↔type
  operator mirror is a step toward this without committing to it.

---

## Two tiers, no third — and where cardinality still helps

```
5        : Int       : Type
a value    its type    the type of types (and of itself)
```

Read `:` as "has type." al has **exactly two named tiers** (the casing law, A3/D11):
snake_case is a value, PascalCase is a type. There is **no kind tier** — a
classifier-of-types cannot be a name, because Pascal already means "a type." So
`Type` is *just a type* that happens to classify types and itself: **`Type : Type`**.
The tower stops; no `Kind`, no universe hierarchy. (This forecloses proofs-as-programs
— `Type : Type` is inconsistent as a logic — which is the right trade for a language
that runs programs. Refinement-type verification, which leans on an external solver
rather than the type system being a sound logic, stays open; see DESIGN H5.)

Cardinality still guides *within* the type tier: `|A|` = how many values live in `A`
(`|Bool| = 2`, `|Unit| = 1`, `|Void| = 0`), and the A1 operators match the arithmetic
of that count. It just doesn't climb to a "kind floor" — there isn't one.

**A type function is a lookup table over types (this is HKT).** `List` is a form with
a blank — `List(_)` — that eats a type and yields one (`List(Int)`, `List(Bool)`),
so its type is `Type -> Type`. Note: that arrow is an **ordinary type expression**,
not a new tier — `Type -> Type` is a type like any other. **Using** a type function
(`List(Int)`, `Result(Int, Str)`) is everyday and needs nothing special. Only
*abstracting over which container* — writing one `map` for any `F` — is HKT, and even
then `F: (Type -> Type)` puts the higher kind in *annotation* position while the name
`F` stays PascalCase. Kinds dissolve into type expressions; they never become a
naming tier (the 1ML/Zig move). Rust lacks this, so `Iterator`/`Option`/`Future` each
rewrite `map`.

**Two machineries, never overlapping.** *Combiners* (`+ * ^`, `| , ->`) build a
bigger thing on the same tier. *Abstractors* (`@` introduces a parameter, `&`
constrains it) leave a hole. `@` is the one universal binder (a Π); what fills the
blank decides the power — a **type** → generic (`@ A`), a **type function** → HKT
(`@ F: (Type -> Type)`), a **value** → dependent type (`@ n: Int`). One binder; al's
limit is a *checker dial* — which of those it accepts — moved without changing
syntax. (Current: generics via the free-PascalCase rule; `@`/`&` surface is T12, not
yet built.)

---

## Prior art (again, for the tower)

- **Fω** — the ∀/∃/kinds/type-functions backbone; al ≈ Fω with arithmetic notation.
- **1ML** — first-class types, modules and core unified; closest in spirit.
- **Zig** — comptime types → native code, no RTTI; the phase-separation model A7
  adopts. **Idris/Agda** — type params *are* function params; the deep end
  (dependent types, `Vec(n, a)`) al gestures at without committing.
