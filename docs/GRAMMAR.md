# al 2.0 — grammar

The formal surface for the ground-up rebuild. W3C-style EBNF (`::=` defines, `|`
alternation, `A*` zero-or-more, `A+` one-or-more, `A?` optional, `( )` grouping,
`"..."` a literal token). W3C — not ISO — because al's own syntax uses `,` `|` `=`
as terminals, which ISO EBNF reserves as metasymbols.

The grammar describes *shape*. Rules it cannot express (casing law, unique labels,
no-rebinding, unordered members, structural identity) are **semantic**, listed in
§5. Genuinely-undecided points are **holes** (§6) — encoded as the author's current
leaning where one exists, flagged so the rebuild fills them deliberately, not by
accident. See OPEN.md for the open forks, DECISIONS.md for what's settled.

---

## 1. The idea in one breath

One atom — the labeled type `l: T` (label optional). Two combiners — `,` product,
`|` sum. One construction — a member `label = value`. A scope, a file, the project
are all *products*; `=` labels a member; `.` projects; `|>` applies; match is
applying a handler record; `.arm?` propagates; types are values. `alda` evaluates
an expression against the project-product.

---

## 2. Lexical

```
int         ::= digit+
float       ::= digit+ "." digit+                  (* digit-dot-digit; else "." is projection *)
str         ::= '"' (char-except-quote | escape)* '"'
escape      ::= "\" ("n" | "t" | "r" | "\" | '"' | "0")

value-name  ::= (lower | "_") (alnum | "_")*        (* snake_case: values, labels, ctors *)
type-name   ::= upper (alnum | "_")*                (* PascalCase: types, type variables *)

comment     ::= "//" (char-except-newline)*         (* to end of line *)
```

Whitespace (space, tab, newline) is **insignificant** — members are separated by
`,`, never by newline (D14 leaning: explicit `,`, no implicit line-break). Comments
are whitespace.

Keywords: **none** in the value/type calculus (the algebra is symbolic).
Software-engineering keywords (`pub`, `prv`, `async`, …) are reserved but out of
scope for this grammar pass.

---

## 3. Precedence ladder (loosest → tightest)

Everything below `member` is the `expr` ladder; each row binds tighter than the one
above. Associativity noted where it matters.

```
  member         label "=" expr                     (member: attach a labeled value)
  ─────────────  ──────────────────────────────────────────────────────────────────
  lambda         params "->" body                   right  (body extends maximally right)
  ascribe        expr ":" type                       left   ("has type")
  bound          expr "&" constraint                 left   (refinement / trait bound)
  pipe           expr "|>" expr                       left   (reverse application)
  sum            expr "|" expr                         —     (sum former)
  product        expr "," expr                         —     (product former)
  compare        == < >                               left
  add-sub        + -                                  left
  mul-div        * / %                                left
  pow            ^                                    right
  unary          - x                                  prefix
  postfix        f x  ·  f(x)  ·  x.field  ·  x.arm?  ·  x@Type   left
  atom           literal, name, ( ), { }, [ ]
```

Note `sum` looser than `product`: `a | b, c` parses `a | (b, c)`. And `,` at the
outermost level of a scope/file *is* the member separator — a product and a member
list are the same construct (D15).

---

## 4. Productions

### Top level — everything is a product

```
program        ::= product-body                       (* a file IS a product (D15) *)
product-body   ::= (member ("," member)* ","?)?        (* trailing comma allowed *)
member         ::= (label "=")? expr                   (* labeled, or a bare value member *)
label          ::= value-name
```

A file, a `{ }` scope, and a `( )` product all share `product-body`. `=` labels a
member; an unlabeled member is a bare value. (Multiple *unlabeled* members in one
product is illegal — §6 H-a.)

### Expressions (the ladder)

```
expr           ::= lambda

lambda         ::= params "->" expr                    (* value lambda; body is any expr *)
                 | ascribe
params         ::= value-name                          (* single bare param *)
                 | capture? "(" param-list ")"
capture        ::= "[" (value-name ("," value-name)*)? "]"   (* explicit capture group *)
param-list     ::= (param ("," param)*)?
param          ::= value-name (":" type)?              (* label optional-typed *)

ascribe        ::= bound (":" type)?                   (* value : Type — "has type" *)

bound          ::= pipe ("&" constraint)*              (* & — refinement or trait bound *)
constraint     ::= predicate                           (* a value-world Bool expr (refinement) *)
                 | type-name ":" type-name             (* a trait bound  A: Ord *)
predicate      ::= expr                                (* reuses value grammar; must be Bool *)

pipe           ::= sum ("|>" sum)*                     (* x |> f — reverse application *)

sum            ::= product ("|" product)*              (* a | b — sum former (≥1 "|" makes a sum) *)

product        ::= compare ("," compare)*              (* a , b — product former (in an expr) *)

compare        ::= add-sub (("==" | "<" | ">") add-sub)*
add-sub        ::= mul-div (("+" | "-") mul-div)*
mul-div        ::= pow (("*" | "/" | "%") pow)*
pow            ::= unary ("^" pow)?                    (* right-associative *)
unary          ::= "-" unary | postfix

postfix        ::= atom postfix-op*
postfix-op     ::= arg                                 (* application: f x, f(x) *)
                 | "." selector                        (* projection *)
                 | "." arm "?"                         (* .arm? propagation *)
                 | "@" type                            (* explicit specialization: id(5)@Int — §6 H-c *)
arg            ::= atom                                (* one argument (a product for many) *)
selector       ::= value-name                          (* .label — by label *)
                 | type-name (".") int?                (* .Type / .Type.n — by type (§6 H-b) *)
                 | int                                 (* .0 positional — §6 H-a (may be removed) *)
arm            ::= value-name | type-name              (* the kept variant in .arm? *)
```

### Atoms

```
atom           ::= int | float | str | unit
                 | value-name                          (* a value, or a bare variant tag *)
                 | type-name                           (* a type-value, or a type variable (§6 H-c) *)
                 | "(" product-body ")"                 (* a product value (or grouping if one bare member) *)
                 | "{" product-body "}"                 (* a scope: members mutually visible (D14) *)
                 | list
unit           ::= "(" ")"
list           ::= "[" (expr ("," expr)*)? "]"
```

### Types (type position — after `:`, in a param annotation, in a sum variant)

Types reuse the *same* grammar as values (full-B: a type is a value). A type
expression is just an `expr` evaluated in type position. The productions below name
the shapes that appear there for clarity, but they are not a separate grammar:

```
type           ::= type-name                            (* Int, Result, or a type variable *)
                 | type-name "(" type ("," type)* ")"    (* applied: List(A), Map(K, V) *)
                 | type "->" type                        (* function type, right-assoc *)
                 | "(" type-member ("," type-member)* ")" (* product type / record type *)
                 | type ("|" type)+                       (* sum type *)
                 | "@" type-name                          (* a bound type variable — §6 H-c *)
type-member    ::= value-name ":" type                   (* labeled: x: Int *)
                 | type                                   (* unlabeled: Int (selected by type) *)
```

Note: a sum variant is a `type-member` — labeled (`ok: Int`, `true`) or unlabeled
(`Int`, selected by type). Product members and sum variants are the *same atom*,
under `,` vs `|` (this is why unlabeled variants must parse — shipped `ba0e4b4`).

---

## 5. Semantic rules (not expressible in the grammar)

The parser accepts these shapes; the checker/elaborator enforces the laws:

- **Casing law (A3, absolute).** `value-name` (snake_case) is a value; `type-name`
  (PascalCase) is a type. A lowercase name in type position is an error; an
  undeclared PascalCase name in value position is an error (D8). Two tiers, no
  third — `Type : Type`, kinds are symbols if ever (D11).
- **Structural identity (A5).** A type's identity is its atoms under its combiner,
  never its binding name. `Point ≡ Pair` if same shape. A member label *is*
  structure (`x: Int ≠ y: Int`); a type-binding name is a transparent alias.
- **Unique labels / no rebinding (D14).** A product cannot hold two members with
  the same label. `x = 1, x = 2` is illegal (not a shadow — a duplicate). No
  rebinding.
- **Unordered members (D14).** Members are a set: order is not observable;
  forward-reference and mutual recursion resolve by dependency. A value-cycle
  (`x = y, y = x`) is a static error; a function-cycle (recursion) is fine.
- **Scope vs data product (D14).** In a `{ }` scope, members see each other by
  label; in a `( )` data product they are independent. Same grammar, different
  visibility.
- **Construction is structural only (D10).** A value is a literal `(label = value)`
  / `[ ]` / scalar, optionally ascribed. `ok(5)`-style callable construction is not
  a language feature — it's a function you write.
- **`.` projects, `|>` applies, match is application.** `.` never reverse-applies
  or matches (D9). A handler record applied to a sum (`sum |> handlers`) is a match.
- **Entry (D13).** `alda` evaluates the expression `.seed.al` names; no `main`.

---

## 6. Holes & encoded leanings (fill deliberately)

Marked in the grammar above. Each is the author's current lean, **not** final — the
rebuild must confront each, ideally with a refutation pass (see OPEN.md).

- **H-a — unlabeled multi-member products (OPEN #1).** *Leaning: illegal.* A product
  with ≥2 members must label them; a bare `(1, 2)` is an error (an ordered pair
  would be a future `tuple`, which does not exist). At most one *unlabeled* member
  per product (it's the product's value — e.g. a block's result). The `int`
  `selector` (`.0`) is provisional and likely **removed** with this lean; kept in
  the grammar only until the fork closes.
- **H-b — `.Type` / `.Type.n` selection (OPEN #8).** *Leaning: present.* An unlabeled
  member/variant is selected by its type (`foo.Int`); when several share a type,
  disambiguated per-type (`foo.Int.0`, `foo.Int.1`) — "unordered until a type
  collides, then ordered only within that type." Not built; the exact ordinal
  semantics (implicit vs explicit) is unresolved.
- **H-c — generics `@` (OPEN #3).** *Leaning: `@A` introduces a type variable; a bare
  `type-name` must refer to a declared type (else error).* Postfix `x@Type`
  specializes; a `@`-prefixed `type-name` in type position is a fresh variable. The
  exact placement (introduce-at-first-use vs a declaration clause) and the `&`
  constraint interaction are unresolved — author paused on TAPL. The grammar
  reserves `@` but the rule is provisional.
- **H-d — the pipe's argument fill (OPEN #2).** The grammar shows `x |> f` and
  `x |> f(args)`; the *semantics* (fill the one remaining slot by type;
  same-typed collision demands a label) is a checker rule, not grammar. Recorded so
  the parser leaves `|>` a plain reverse-apply and the resolver does the filling.
- **H-e — refinement predicate placement (OPEN #9).** `bound` allows `& predicate`
  (a value-world Bool) as well as `& A: Ord` (a trait bound). Tier A (gradual check
  at the seam) is intended; the two `&` uses (refinement vs trait bound) may want
  disambiguation. Provisional.
- **H-f — laziness (OPEN #6).** No deferral primitive is in the grammar. Today's
  three implicit spellings (`_ -> body`, `[caps]() -> body`, auto-thunked `{ }` arg)
  are unresolved; the rebuild picks one. A `{ }` in argument position is **not**
  auto-thunked in this grammar (the implicit rule is dropped pending the decision).
- **H-g — block/scope value (OPEN #5).** What a `{ }` scope evaluates to under
  unordered members is unsettled. *Leaning:* its single unlabeled member is its
  value (labeled members are locals); zero unlabeled members → the product itself or
  Unit. Not final.
```
```

---

## 7. Worked examples (what the grammar admits)

```
add    = (a: Int, b: Int) -> a + b : Int              , // a member: labeled fn value
point  = (x = 1, y = 2)                               , // a data product
Result = ok: Int | err: Str                           , // a sum type (labeled variants)
N      = Int | Str                                    , // a sum type (unlabeled variants)
r      = (ok = 5)                                      , // sum construction = a labeled value
half   = (n: Int) -> (n % 2 == 0)
           |> (true = _ -> (ok = n / 2),
               false = _ -> (err = "odd")) : Result   , // match = apply a handler record
first_ok = parse(s).ok? + 1                            , // .arm? propagation
area   = shape |> (circle = r -> 3 * r ^ 2,
                   square = s -> s ^ 2)                , // reusable handler record, piped
Odd    = (Int & n % 2 == 1)                            , // refinement (H-e)
id     = (x: @A) -> x : @A                               // generic (H-c, provisional)
```
