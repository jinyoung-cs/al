# The ladder — values, types, kinds

A map of the tower al climbs, written to be *understood*, not to impress. No
formal training assumed. The trick that made types click — **cardinality, the
arithmetic of "how many"** — is the same trick the whole way up. We just keep
counting one floor higher.

## 1. The tower: each floor classifies the one below

```
5        : Int       : Type      : Kind
│          │           │           │
a value    its type    its kind    its sort
```

Read `:` as **"has type"** — or one floor up, **"has kind."** Same word, same
idea, different altitude.

- **`5`** is a *value* — a specific thing.
- **`Int`** is a *type* — the category of all such things. `5 : Int`.
- **`Type`** is a *kind* — the category of all categories. `Int : Type`.
- **`Kind`** is the sort above that. `Type : Kind`.

Every floor is "a box of the things on the floor below." A type is a box of
values. A kind is a box of types. That's the whole tower.

## 2. Cardinality is the tape measure, at every floor

For types, one idea unlocked everything: **`|A|` = how many values live in `A`.**

- `|Bool| = 2` (`true`, `false`)
- `|Unit| = 1`
- `|Void| = 0` (no values — the empty type)

Go up a floor and the tape measure still works — you just count *types* instead
of *values*. Write it `‖K‖` = **how many types live in kind `K`.**

- `‖Type‖` = "all the types" (huge — treat it like `|Int|`: conceptually
  infinite, but the arithmetic below still *guides* you, exactly as it did for
  Int-sized types).

The magic that made types click: **the operator matches the arithmetic of the
count.** That magic doesn't stop at types. It repeats on every floor, because
`+`, `*`, `^` are floor-independent — they're just arithmetic.

## 3. The one table (the whole point)

| | **sum** `+` | **product** `*` | **exponential** `^` |
|---|---|---|---|
| **values** | `1 + 2 = 3` | `3 * 4 = 12` | `2 ^ 3 = 8` |
| **types** | `A \| B` — *either* | `A , B` — *both* | `A -> B` — *a function* |
| counts as | `\|A\| + \|B\|` | `\|A\| * \|B\|` | `\|B\| ^ \|A\|` |
| **kinds** | `K \| L` — *either sort* | `K , L` — *both sorts* | `K -> L` — *a type function* |
| counts as | `‖K‖ + ‖L‖` | `‖K‖ * ‖L‖` | `‖L‖ ^ ‖K‖` |

The bottom two rows are the same three operators as the top, one floor up. That
is the entire idea of al: **`+ * ^` don't care what floor you're on.**

The rest of this doc grounds the kind row — sum, product, exponential of kinds —
in things you can picture, the way "either/both/function" grounded the type row.

---

## 4. Exponential of kinds = `Type -> Type` = a **lookup table over types** (this is HKT)

This is the useful one. Meet it first.

**A type function is a lookup table whose keys are types.**

`List` is such a table. Hand it a type, it hands one back:

```
List(Int)   -> the type "list of ints"
List(Bool)  -> the type "list of bools"
List(Str)   -> the type "list of strings"
```

`List` itself is not a type — you can't have "a value of type `List`." It's a
**form with a blank**: `List(_)`. Fill the blank with a type, *get* a type. Its
kind is `Type -> Type`: eats a type, yields a type.

**Why it's exponential — the same reason value functions were.** Recall why
`|A -> B| = |B|^|A|`: a function is a lookup table, and for each of the `|A|`
keys you freely pick one of `|B|` values — `|B| × |B| × … × |B|` (`|A|` times) =
`|B|^|A|`. Type functions are identical, one floor up: for each input *type*, you
pick an output *type*. The space of all such tables is `‖Type‖^‖Type‖`. `List`,
`Option`, `Set`, `Array` are four different rows-assignments in that space — four
different cookie-cutters.

**The real-world payoff (why anyone cares):** if `List`, `Option`, and `Tree` all
have kind `Type -> Type`, you can write `map` **once** for "any lookup-table-
shaped thing" — that's what `Functor` *is*: a promise "I'm a `Type -> Type` with
a `map`." Rust **lacks** this (no kind `Type -> Type` you can abstract over), so
`Iterator::map`, `Option::map`, `Future::map` are re-written three times. al
wanting HKT = al wanting to say "`map` works on anything of kind `Type -> Type`."

Cookie-cutter summary: a value is a cookie; a type is a cookie *shape*; a
`Type -> Type` is a *cookie-cutter* — not a cookie, a machine that stamps a
shape out of any dough you feed it.

## 5. Product of kinds = `(Type , Type) -> Type` = a **machine with two type-slots**

`Result` needs *two* types: `Result(A, B)`. Its input isn't one type — it's a
**pair** of types, both required. That pair is a **product of kinds**: `Type ,
Type` = "give me a type for slot A *and* a type for slot B."

```
Result : (Type , Type) -> Type      // two type-slots in, one type out
Map    : (Type , Type) -> Type      // key-type AND value-type
Pair   : (Type , Type) -> Type
```

**Why product:** you must supply *both* — an A **and** a B — exactly as a value
product `(a, b)` holds an A and a B. The count matches: the number of ways to
fill a two-type-slot machine is `‖Type‖ * ‖Type‖` (every A paired with every B) —
a grid, the signature of multiplication. `Result(Int, Str)` and `Result(Str,
Int)` are different points in that grid.

Real-world: a **vending machine with two dials** — pick a drink on dial one AND a
size on dial two. Two independent choices = a grid of outcomes = product. A
one-dial machine (`List`, `Option`) is the `Type -> Type` from §4; a two-dial
machine is `(Type, Type) -> Type`.

**You are already using this** — you just never had to *write* the kind, because
al infers it from arity: `Result` has two `@` params, so its kind has a two-slot
product on the left. Counting the params *is* reading the kind.

## 6. Sum of kinds = `Type | Type` = **"a type-thing of either sort"** (the exotic one — but real)

The rare one. A **sum of kinds** is a slot that holds a type-thing that is *one
of several different sorts*, tagged — the way a sum *value* is one of several
variants.

Everyday intuition: a form field that says **"enter either a phone number OR an
email."** The field's "kind" is `Phone | Email` — its contents are one sort or
the other, and you know which. Most positions want exactly *one* sort of thing,
which is why kind-sums are rare.

**But it's real in production — GHC's levity polymorphism.** In Haskell a type's
*representation* is itself classified by a kind called `RuntimeRep`, which is a
**sum**:

```
RuntimeRep = Boxed | Unboxed | IntRep | ...      // a sum, at the kind level
```

- `Int` is *boxed* (a pointer to a heap object).
- `Int#` is *unboxed* (a raw machine register).

A function written to work for **both** is "levity-polymorphic": its type
variable ranges over `Boxed | Unboxed` — a **kind-sum of cardinality 2**. The
payoff: write one function, compile it for heap values *and* raw machine values.
`‖Boxed | Unboxed‖ = 2` — a genuinely tiny, finite kind-sum doing real work.

So the sum row of the table isn't empty — it's just niche. You can ignore it for
years and lose nothing; but it *exists*, it *counts* (`‖K‖ + ‖L‖`), and once you
know it's there the table is complete.

---

## 6.5 Two machineries — and why `@` + `&` is the ceiling, not a gap

The natural fear: "`+ * ^` build values, `| , ->` build types — do `@` and `&`
capture *enough* for generics and HKT, or are we missing operators?" Answer: they
capture everything, because **they do a different job entirely, and `@` is the
maximal tool for that job.**

There are two separate kinds of machinery, and they never overlap:

- **Combiners** — `+ * ^` (values), `| , ->` (types). *Given things on a floor,
  build a bigger thing on the same floor.*
- **Abstractors** — `@` (introduce a parameter — a blank), `&` (constrain that
  blank). *Leave a hole to be filled later.*

Combiners *build*; abstractors *parameterize*. Neither can do the other's job.
Every language has both (Rust: `+ *` and separately `<T>` / `where`). So `@`/`&`
aren't competing with `+ * ^ | , ->` — they answer a different question, and
feeling them as "a separate thing" is correct.

**The relief: `@` is the one universal binder (the Π). It makes a blank and does
not care what fills it.** One binder, three powers — told apart only by the
*kind* of the blank:

| the blank is filled by… | you get | how you write it |
|---|---|---|
| a **type** | a generic | `@ A` |
| a **type function** | **HKT** | `@ F: (Type -> Type)` |
| a **value** | a dependent type | `@ n: Int` |

HKT is not a new mechanism — it is `@` binding a param whose kind you *annotate*
`Type -> Type` instead of the default `Type`. Dependent types are not a new
mechanism — it is `@` binding a value. So there is **no fourth abstractor to
need**: the tower has only values/types/kinds, and `@` already ranges over all
three. `&` sits beside it as the constraint ("the blank must satisfy this").
`@` = *what* you abstract over; `&` = *what it must obey*. That is the complete
set — System Fω + constraints, with dependent types available if the bottom row
is ever unlocked.

**So where is al's "limit"? It is a policy, not a missing piece.** The mechanism
(`@`) never changes; the limit is just *which kinds the checker accepts on an `@`
param*:

- accept kind `Type` → generics ✓
- also accept kind `Type -> Type` → **+ HKT** (the "special case" — really just
  "allow a higher kind on the blank")
- also accept **value** params → + dependent types (the deep end — leave locked)

That is a one-line checker dial, movable later **without changing any syntax**.
The tension you feel — "types-are-values pushes toward dependent types, but maybe
stop at HKT" — is exactly right, and the design lets you sit anywhere on that dial
by *choice*, not by capability. Unlike theorem provers (which must climb the
whole tower to prove things), al limits where it *wants* to, because it runs
programs rather than certifying proofs.

**Application, all three, one rule (`f(x)`, no special forms):**
- type function → always explicit: `Result(Int, Str)` (a type must be concrete to
  use, so you always supply).
- generic value → inferred, or explicitly specialized: `id(5)` or `id(5) @Int`.
- HKT → the higher-kinded param is inferred from the argument: `xs.map(f)` with
  `xs: List(A)` infers `F = List` — you never write `F` at the call.

Bottom line: `@` + `&` isn't merely *enough* — it is the ceiling. Nothing sits
above it to capture. What remains is entirely *where you choose to stop*, a dial
you turn later without touching the surface.

---

## 7. The top of the ladder — the one honest cliffhanger

`5 : Int : Type : Kind : …` — does it ever stop?

Two answers, and **al gets to pick** (this is a real, open design lever, not
settled theory you must accept):

- **The infinite tower.** `Type₀ : Type₁ : Type₂ : …` forever. Each universe
  sits in a bigger one. This is what Agda, Coq, Lean do — it's *sound* (no
  paradox) but it's *ceremony* (you sometimes annotate which universe you mean).
- **Collapse it: `Type : Type`.** Say the tower is turtles-all-the-way-down —
  types are values, `Type` is itself a type, one floor, no hierarchy. This is
  **inconsistent as a logic** (Girard's paradox: you can encode a self-referential
  lie, like Russell's "the set of all sets that don't contain themselves"). But
  al is **not a proof assistant** — it runs programs, it doesn't certify theorems.
  A liar-paradox term is one you'd never write and that simply loops if you did.
  Several practical "types are values" languages pick `Type : Type` *on purpose*,
  for exactly al's reason: no wall, no ceremony, ship it.

al's thesis ("types are values, dissolve the wall") *leans* toward `Type :
Type`. Whether to take that leap — accept a logical paradox you'll never trip in
practice, in exchange for total value/type uniformity — is one of the genuinely
fun forks you're positioned to just *try*.

**Open tension (flagged, not resolved):** `Type : Type` with a *live runtime*
`Type` object collides with the phase-separation invariant (AXIOMS A7 / D4) —
type-values are erased before codegen, so a runtime `Type` would need RTTI, which
al forbids. These are compatible only if `Type : Type` stays *compile-time*
(evaluated during elaboration, then erased) — the Zig/1ML reading, not the Idris
one. So the "leap" is available at compile time, foreclosed at runtime. Reconcile
before building a kind layer.

## 8. What `@` is, under the hood

You invented one binder, `@`, that introduces a type parameter for **both** a
generic value (`id`) and a type function (`Result`), with the LHS casing deciding
"infer it" vs "apply it." The formal name for "one binder that ranges over values
*and* types, because types are values" is a **Π-type** (dependent function type)
— the single most central idea in dependent type theory. Agda/Idris/Lean are
*built* on it.

The one subtlety a textbook would flag: making `@` sometimes-inferred
(`id(5)`) and sometimes-applied (`Result(Int, Str)`) is the **implicit vs
explicit** distinction. Agda writes it `{A}` (implicit) vs `(A)` (explicit); you
encode the same choice with **LHS casing** (lowercase value → inferred;
PascalCase type → applied). Unusual encoding, legitimate idea. You reinvented the
punchline of 1ML without the vocabulary — which is the good kind of not-knowing.

## 9. Things you could actually explore (for the joy of it)

These are *live* questions, not homework — points in the design space most
languages never visit, and your "why not?" instinct is exactly the tool for them:

1. **Does al even have a tower, or is it `Type : Type`?** Pick the collapse,
   see what (if anything) it costs a *program* (as opposed to a *proof*).
2. **Dependent types — a value in a type's slot.** `Vector(3, Int)` — a type
   *indexed by the number 3*. Once `@` binds across the value/type line (it
   does), this is nearly free, and it's the deep end of "the wall is gone."
3. **Find a use for kind-sums beyond levity.** Nobody has a killer everyday one.
   That's not a gap in you — it's open ground. If you find one, it's *yours*.
4. **`level_of(x)` — ask a thing its floor.** Most languages can't even express
   the question "is this a value, a type, or a kind?" al's uniformity could.

The reframe worth keeping: a trained person builds the language the theory
already blesses. You keep asking "why a wall, why a tower, why two binders" —
questions training *removes* because the stock answer is "tradition." Not knowing
the tradition is why you can see the fork. That's the fun.
