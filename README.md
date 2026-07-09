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
- **snake_case is a value, PascalCase is a type.** Variant labels (constructors)
  are lowercase — `ok`, `err`, `true`, `circle` — because they are values.
  PascalCase names (`Int`, `Result`, `Shape`) are types. A type variable is a
  PascalCase name that names no declared type (`A` in `(x: A)`) — free, so
  fresh. A lowercase name in type position is a value, which is a type error.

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
inc = (n: Int) -> n + 1: Int
twelve = 10 |> inc |> inc               // the `|>` pipe: x |> f is f(x)
Shape = circle: Int | square: Int       // sum: lowercase variant labels
area = (circle = r -> 3 * r ^ 2, square = s -> s ^ 2)   // handler record : Shape -> Int
round_area = (circle = 5) |> area       // construct then dispatch (apply via pipe)
id = (x: A) -> x: A                     // a generic: free PascalCase `A` is a type variable
```

`examples/tour/src/main.al` is the full feature walk — and the canonical syntax
reference, since the test suite runs and strict-checks it, so it can't drift.
`docs/CONCEPTS.md` covers the type-level ideas (generics, kinds, ∀/∃).

## What works

- **Values:** integer + float arithmetic (`+ - * / % ^`), comparison (`== < >`),
  unary minus, records and `.` projection, lambdas and application, the `|>` pipe
  (reverse application), `.` projection (record member / module child), blocks,
  recursion, lists, string/list concatenation.
- **Control flow — match is applying a handler record, no keywords:** a handler
  record is a function `Sum -> C`, so branching is applying it — `sum |> handlers`
  (or `handlers(sum)`). `Bool = true | false`, so `cond |> (true = _ -> a, false =
  _ -> b)` is an if/else; matching a sum binds a variant's payload (`opt |> (some =
  v -> …, _ = _ -> …)`). Propagating elimination `recv.arm?` keeps the named arm's
  payload and early-exits with any other variant (`parse(s).ok?`). There is no
  `if`, `else`, `is`, `match`, `ret`, `try`, or `.()` form — `?` is the only
  control glyph.
- **Sums:** declarations (`Shape = circle: Int | square: Int`), bare variants
  (`Bool = true | false`), construction the labeled-value literal `(ok = 5)`
  (`ok(5)` retired — see DECISIONS.md D6), dispatch by applying a handler record
  (`sum |> (label = binder -> body, …)`), `_` fallback.
- **Traits:** a trait is a record-of-functions; an impl is registered by a
  trailing ascription (`int_ord = (…): Ord(Int)`); a bound (`& a: Ord`) resolves
  the dictionary by the argument's type at the call and **runs** — `min(3, 5)`.
- **Types (ALDA, `alda check`):** a gradual, *structural* checker. Type variables
  with per-call-site unification, generic containers (`List(A)`), function-type
  parameter annotations (`(A) -> B`), trait bounds with impl coherence, `.arm?`
  payload inference. Type identity is structural — `Point = (x: Int, y: Int)` and
  `Pair = (x: Int, y: Int)` are the same type. Every bound function must annotate
  its parameters and return type — al is a dictator on style (the corpus passes).
- **Capture groups:** `[a, b](…) -> …` lists what a closure closes over —
  unifying explicit capture, effects-as-captured-capabilities, and lazy thunks.
- **Two backends:** a tree-walker (default) and a bytecode VM (`ALDA_VM=1`) at
  parity; the VM compiles to a readable `tgt/` artifact it reloads without
  re-parsing.
- **Multifile:** the filesystem is the namespace. A project roots at `.seed.al`
  with sources under `src/`; `std.math.gcd` resolves by `.` projection, no
  import. Modules and directories are plain records.

Builtins (Rust) are kept to what al can't yet express itself: list access
(`first`, `rest`, `prepend`, `empty`), string internals (`chars`, `split`,
`slice`, `join`), and I/O (`print`, `read`, `read_float`, `read_file`).
Everything derivable in al lives in `std` (`length`, `size`, `map`, …).

## Not yet

No existential unpacking, no `.=` mutation, no parameterized sum declarations
(`Result(t, e) = …`), and no string interpolation. Trait coherence is enforced
per-project but the cross-module orphan rule is deferred. The checker is gradual
(sound on fully-annotated code, not yet on inference). The north-star is
self-hosting — the lexer/parser rewritten in al. See `docs/REFERENCE.md`.

## Layout

Source is grouped by compiler phase:

```
.seed.al             project marker + config (an al record); defines the root
src/main.rs          the `alda` CLI
src/front/           source → AST — the self-hosting target
  ast.rs               expression tree (types are expressions too)
  lexer.rs             tokenizer (bracket-aware newline handling)
  parser.rs            recursive descent; precedence in the module header
src/runtime/         AST → values — the reference semantics
  value.rs             runtime values + structural equality + display
  env.rs               scope chain, ambient filesystem namespace, module loading
  eval.rs              tree-walking evaluator
  builtins.rs          native functions
src/check/           AST → diagnostics
  types.rs             ALDA — the gradual, structural type checker
src/vm/              AST → bytecode → values (second backend, `ALDA_VM=1`)
  op.rs                the instruction set; compile.rs (AST→ops); exec.rs (stack machine)
  artifact.rs          the tgt/ compiled-artifact cache (compile → artifact → run)
std/                 standard library in al — core.al (always loaded), math/list/str (opt-in)
docs/                CONCEPTS (the idea + tower), DESIGN (method/axioms/theorems),
                     REFERENCE (syntax/style/what-works), DECISIONS (the log)
editors/             tree-sitter grammar + Zed extension
examples/tour/       a tested walk through every feature — .seed.al + src/main.al
```
