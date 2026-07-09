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

## The tower — and why cardinality repeats up it

```
5        : Int       : Type      : Kind
a value    its type    its kind    its sort
```

Read `:` as "has type" — one floor up, "has kind." A type is a box of values; a
kind is a box of types. Cardinality is the tape measure at every floor: `|A|` = how
many values live in `A` (`|Bool| = 2`, `|Unit| = 1`, `|Void| = 0`); one floor up,
`‖K‖` = how many types live in kind `K`. The magic that made types click — *the
operator matches the arithmetic of the count* — doesn't stop at types, because
`+ * ^` are floor-independent. The type row and the kind row of the A1 table are the
same three operators, one floor apart.

**A type function is a lookup table over types (this is HKT).** `List` is a form with
a blank — `List(_)` — that eats a type and yields one (`List(Int)`, `List(Bool)`).
Its kind is `Type -> Type`. It is exponential for the same reason value functions
are: for each input type you pick an output type. `Functor` is exactly "I'm a
`Type -> Type` with a `map`" — which Rust can't abstract over (no HKT), so
`Iterator`/`Option`/`Future` each rewrite `map`. `Result` needs *two* types:
`(Type, Type) -> Type` — a product of kinds, two required slots.

**Two machineries, never overlapping.** *Combiners* (`+ * ^`, `| , ->`) build a
bigger thing on the same floor. *Abstractors* (`@` introduces a parameter, `&`
constrains it) leave a hole. `@` is the one universal binder (a Π), and what fills
the blank decides the power — a **type** → generic (`@ A`), a **type function** →
HKT (`@ F: Type -> Type`), a **value** → dependent type (`@ n: Int`). So there is no
fourth abstractor to want; al's limit is a *checker dial* — which kinds it accepts on
an `@` param — moved without changing syntax. (Current: generics via free-PascalCase;
`@`/`&` surface is T12, not yet built.)

**The top is an open fork.** `Type : Type` (collapse the tower — uniform, but
inconsistent as a *logic*, à la Girard) vs. an infinite universe hierarchy (sound,
but ceremony). al runs programs, doesn't certify proofs, so `Type : Type` is
available — *at compile time only* (A7: type-values are erased before running, the
Zig/1ML reading, not Idris's live runtime `Type`). Reconcile before a kind layer.

---

## Prior art (again, for the tower)

- **Fω** — the ∀/∃/kinds/type-functions backbone; al ≈ Fω with arithmetic notation.
- **1ML** — first-class types, modules and core unified; closest in spirit.
- **Zig** — comptime types → native code, no RTTI; the phase-separation model A7
  adopts. **Idris/Agda** — type params *are* function params; the deep end
  (dependent types, `Vec(n, a)`) al gestures at without committing.
