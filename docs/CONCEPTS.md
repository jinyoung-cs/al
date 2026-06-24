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

`A , B` is a **set** of types — unordered, duplicate-free. A label (`x: A`) is
a type operation that mints a *fresh* type, so `x: Int` and `y: Int` are
distinct members and the set stays legal. Set uniqueness gives two rules free:
`Int, Int` is illegal (duplicate) and `x: Int` can't repeat.

A brand is a **one-way subtype**: `x: Int` is-a `Int` (read its value), but an
`Int` is not an `x: Int` (you must apply the label to brand it).

---

## Generics, constructors, kinds — all just `->`

A *kind* classifies types like a type classifies values; base kind is `Type`.
A type parameter is an ordinary function argument of kind `Type`. Generics and
type constructors are the **same construct** — `->` with a `Type`-kinded
parameter — differing only in what they return:

```
Id  = a: Type -> a -> a          // returns a VALUE  → generic (universal, ∀)
Map = k: Type, v: Type -> Type   // returns a TYPE   → constructor (HKT)
```

- **Universal (∀):** the *caller* picks the type — `Id(Int)(3)`. Every generic.
  `length : a: Type -> List(a) -> Int` can't inspect elements; the ∀ proves it.
- **Type constructor / HKT:** give it types, it builds one. `Map(String, Int)`.
  Being a parameter of kind `Type -> Type` is what Rust *lacks* (no HKT), which
  is why `Iterator`/`Future`/`Option` each reimplement `map`.

---

## Existentials (∃) — a product with a hidden type

Dual of ∀: the *producer* picks the type and hides it; the caller gets only the
interface. A closure is the everyday case — its captured environment's type is
existential. So is `dyn Trait` / `impl Trait` (return) in Rust.

```
Widget = exists a, (self: a, render: a -> Pixels)
ui: List(Widget) = [button, slider, label]    // different types, one list
```

∀ vs ∃ in one line: `a: Type -> a -> a` — caller picks `a`. `exists a, …` —
producer picked `a`, caller can't see it.

---

## Elimination = the exponent laws

You never "apply" a sum or product. You apply *functions*, and the three laws
of exponents say how `->` meets `|` and `,`. The verbs:

| type | verb | how | law |
|---|---|---|---|
| `A -> B` | **call** | give an `A`, get a `B` | — |
| `A , B`  | **project** | `v.key` (label, or type if bare) | `C^(A·B) = (C^B)^A` |
| `A \| B` | **match** | a *product of handlers* | `C^(A+B) = C^A · C^B` |

The sum law is the payoff: `(A | B) -> C ≡ (A -> C) , (B -> C)`. A function from
a sum **is** a product of one handler per case — so `match` is not a keyword,
it's a product literal of functions, eliminated by calling it:

```
Shape  = Circle | Square
Circle = Float                  // branded scalar
Square = Float
area = r: Circle -> 3 * r^2, s: Square -> s^2     // : Shape -> Float
my_shape.area
```

`,` builds a product when you make data and splits a sum when you handle it —
sum and product are duals, and `,` sits on both sides of the mirror.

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

## Open

- ∀/∃ surface syntax — inline `a: Type ->` (no keyword) vs `forall`/glyph; is
  implicit `a` allowed, or must every type var be a visible binder?
- application direction — forward (`Map(K,V)`) vs reverse-pipe (`(K,V).Map`);
  one operator or two. `.` also wants reverse-apply + `op=` mutation (`x .= f`).
- float syntax if `.` is an operator (`3.14`).
- existential elimination (unpack) form.
- statement terminator — newline vs `;`.
