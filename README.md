# al

A small symbolic language where the same operators build values and types.
`al` (Korean 알, "seed") is the indivisible unit — the atom of a program.

This repo is a tree-walking interpreter for al's **untyped value fragment**:
the runtime semantics, with the type layer deferred. The grammar and the
core idea are validated against real programs before types go in.

## The idea

One algebra at two levels. The value operators `+ * ^` mirror the type
operators `| , ->`, lined up by *cardinality* — the number of values a type
admits:

| operator | values  | types   | cardinality   |
| -------- | ------- | ------- | ------------- |
| sum      | `1 + 2` | `A \| B` | `\|A\| + \|B\|` |
| product  | `3 * 4` | `A , B`  | `\|A\| * \|B\|` |
| function | `2 ^ 8` | `A -> B` | `\|B\| ^ \|A\|` |

`match` is not a keyword — by the exponent law `(A | B) -> C ≡ (A -> C),
(B -> C)`, a function from a sum *is* a product of one handler per case. See
`docs/CONCEPTS.md` for the full treatment (generics, kinds, ∀/∃).

## Run

```sh
cargo run -- examples/tour/main.al # run an example project
cargo run                          # REPL (multi-line aware)
cargo test                         # integration suite
```

## Language tour

```
// bindings: `label : Type = value`. `:` gives a type, `=` a value.
x = 1
add = a -> b -> a + b          // curried; every function is unary
sum = add 6 4

// records — a set of labeled members; fields use `:`, project by label
point = x: 3, y: 4
dist_sq = point.x ^ 2 + point.y ^ 2

// reverse-apply pipe: `data . fn`
inc = n -> n + 1
twelve = 10.inc.inc

// sums + match (a product of handler arms, eliminated by calling)
area = r: Circle -> 3 * r ^ 2, s: Square -> s ^ 2
seventy_five = (Circle 5).area

// comparison yields True/False tags — conditionals are just match
fact = n -> (n > 1).(
  True -> n * fact(n - 1),
  False -> 1)

// lists + a prelude written in al itself
evens = filter (x -> x % 2 == 0) (range 1 11)
```

## What works

Integer arithmetic (`+ - * / % ^`), comparison (`== < >`), unary minus,
records and projection, curried lambdas and application, reverse-apply pipe,
sum-type declarations (`A | B`), constructors with payloads, match (bare and
payload-binding arms), block scope, recursion, lists, string/list
concatenation, and a prelude (`map`/`filter`/`fold`/`range`/`Bool` ops)
written in al.

Builtins (in Rust): `len`, `head`, `tail`, `cons`, `empty`, `print`, `show`.

Multifile: the filesystem is the namespace. A project is rooted at `.seed.al`;
`std.math.gcd` resolves `std/` → `math.al` → `gcd` through `.` projection, no
import statement. Modules and directories are plain records.

## Not yet

No type checking (sum declarations are inert documentation at runtime), no
floats, no existential unpacking, no `.=` mutation. These are deferred until
the value fragment proves out.

## Layout

```
.seed.al          project marker + config (an al record); defines the root
src/lexer.rs     tokenizer (bracket-aware newline handling)
src/ast.rs       expression tree
src/parser.rs    recursive descent; precedence in the module header
src/eval.rs      tree-walking evaluator; ambient filesystem namespace
src/builtins.rs  native functions
src/prelude.al   prelude, in al (map/filter/fold/Bool ops)
std/             standard library (math.al, list.al), in al
docs/            CONCEPTS, EXAMPLE, FEATURES, STYLE, HIGHLIGHTING
editors/         tree-sitter grammar + Zed extension
examples/        one project per dir (tour, fizzbuzz, shapes, calc, …)
```
