# al

A small symbolic language where one algebra spans values and types. `al`
(Korean 알, "seed") is the indivisible unit — the atom of a program. The
toolchain is `alda` (알다, "to know").

## The idea

The value operators `+ * ^` mirror the type operators `| , ->`, lined up by
*cardinality* — how many values a type admits:

| operator | values  | types    | cardinality     |
| -------- | ------- | -------- | --------------- |
| sum      | `1 + 2` | `A \| B` | `\|A\| + \|B\|` |
| product  | `3 * 4` | `A , B`  | `\|A\| * \|B\|` |
| function | `2 ^ 8` | `A -> B` | `\|B\| ^ \|A\|` |

`match` is not a keyword. By the exponent law `(A | B) -> C ≡ (A -> C), (B -> C)`,
a function from a sum *is* a product of one handler per case — so you eliminate
a sum by calling a product of handlers on it. `docs/CONCEPTS.md` has the full
treatment (generics, kinds, ∀/∃).

## Two laws that explain most of the syntax

- **`:` means "has type", `=` means "has value"** — everywhere, no exceptions.
  A binding is `name = value`; pin its type by ascribing the value,
  `n = 5: Int`. A record field is `label = value`; a record *type* is the same
  shape with `:` fields, `(x: Int, y: Int)`.
- **snake_case is a value, PascalCase is a type.** In type position a lowercase
  name (`a` in `(x: a)`) is a fresh type variable; PascalCase (`Int`, `Circle`)
  is concrete.

## Run

```sh
cargo run -- run examples/tour/src/main.al   # run a program
cargo run -- check <file.al>             # type-check (ALDA), no run
cargo run -- repl                        # interactive, multi-line aware
cargo test                               # integration suite
```

Built, the binary is `alda`: `alda run`, `alda check`, `alda repl`.

## A taste

```
add = (a: Int, b: Int) -> a + b: Int   // params annotated, body ascribed
point = (x = 3, y = 4)                  // a record: fields use =
twelve = 10.inc.inc                     // the `.` pipe: recv.fn is fn(recv)
area = (r: Circle -> 3 * r ^ 2, s: Square -> s ^ 2)   // a match is a product of arms
id = (x: a) -> x: a                     // a generic: lowercase `a` is a type variable
```

`examples/tour/src/main.al` is the full feature walk — and the canonical syntax
reference, since the test suite runs and strict-checks it, so it can't drift.
`docs/CONCEPTS.md` covers the type-level ideas (generics, kinds, ∀/∃).

## What works

- **Values:** integer arithmetic (`+ - * / % ^`), comparison (`== < >`), unary
  minus, records and projection, lambdas and application, the `.` pipe (UFCS),
  blocks, recursion, lists, string/list concatenation, `?` propagation.
- **Sums:** declarations (`A | B`), constructors with payloads, match (bare and
  payload-binding arms, literal patterns, `_`).
- **Types (ALDA, `alda check`):** a gradual checker. Type variables with
  per-call-site unification, generic containers (`List(a)`), function-type
  parameter annotations (`(a) -> b`), trait bounds (`& a: Ord`) with impl
  registration and coherence. Every bound function must annotate its parameters
  and return type — al is a dictator on style (the whole shipped corpus passes).
- **Capture groups:** `[a, b](…) -> …` lists what a closure closes over —
  unifying explicit capture, effects-as-captured-capabilities, and lazy thunks.
- **Multifile:** the filesystem is the namespace. A project roots at `.seed.al`;
  `std.math.gcd` resolves `std/` → `math.al` → `gcd` by `.` projection, no
  import. Modules and directories are plain records.

Builtins (Rust): `len`, `first`, `rest`, `prepend`, `empty`, `print`, `show`,
`chars`, `join`, `read`, `kind`.

## Not yet

The runtime is still a tree-walking interpreter; sum declarations don't yet
constrain construction at runtime, trait dictionaries are passed explicitly
(implicit threading is checker-only so far), and there are no floats, no
existential unpacking, no `.=` mutation. The plan is to harden ALDA to
soundness, then compile a strict-clean subset to a bytecode VM. See
`docs/FEATURES.md`.

## Layout

```
.seed.al          project marker + config (an al record); defines the root
src/lexer.rs      tokenizer (bracket-aware newline handling)
src/ast.rs        expression tree (types are expressions too)
src/parser.rs     recursive descent; precedence in the module header
src/eval.rs       tree-walking evaluator; ambient filesystem namespace
src/types.rs      ALDA — the gradual type checker
src/builtins.rs   native functions
src/main.rs       the `alda` CLI
std/              standard library in al — core.al (always loaded), math/list/str (opt-in)
docs/             CONCEPTS, FEATURES, STYLE, HIGHLIGHTING, ALDA
editors/          tree-sitter grammar + Zed extension
examples/tour/    a tested walk through every feature — .seed.al + src/main.al
```
