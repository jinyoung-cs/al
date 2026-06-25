# al syntax reference

A dense, current tour of the surface syntax. `snake_case` is a value,
`PascalCase` is a type — one algebra spans both levels. Snippets are accepted by
the current toolchain; trait bounds (`& a: Ord`) type-check today but rely on a
dictionary the runtime can't yet thread implicitly (see `docs/FEATURES.md`), so
a bounded call like `min(3, 5)` passes `alda check` but does not yet run.

## Values and types by cardinality

```
1 + 2   1 - 2   1 * 2   1 / 2   1 ^ 2       // value arithmetic
A | B       // sum       |A| + |B|
A , B       // product   |A| * |B|
A -> B      // function  |B| ^ |A|
```

## The one law: `:` has-type, `=` has-value

```
x = 5                 // a binding: name = value
x = 5: Int            // pin the type — ascription trails the value
nope: Int = 5         // legal but discouraged (the type belongs on the value)
```

`=` fills a value, `:` ascribes a type — in bindings, fields, parameters, and
trailing scalar positions alike. They never overlap.

## Records — fields use `=`, record *types* use `:`

```
point = (x = 3, y = 4)            // a record value
point = (x = 3: Int, y = 4: Int)  // fields with inline types
point.x                           // project by label
pair = (10, 20)                   // positional product
pair.1                            // project by index → 20

Point = (x: Int, y: Int)          // a record TYPE — `:` fields, no values
```

Field labels are lowercase; a PascalCase name in field position is a type, not
a label (that is how `(x: Int)` reads as a type, not a malformed value).

## Blocks and grouping

```
area = (r: Int) -> { sq = r * r; sq * 3 }: Int   // { } is a statement block
grouped = (1 + 2) * 3                            // ( ) is precedence only
```

## Functions, generics, bounds

```
add = (a: Int, b: Int) -> a + b: Int     // params annotated, body ascribed
id  = (x: a) -> x: a                      // lowercase `a` = a fresh type variable
                                          // resolved per call site: id(5): Int

// same type vs different: reuse the variable name, or don't
same = (x: a, y: a) -> x: a               // both args share one type
diff = (x: a, y: b) -> x: a               // independent

// a trait bound rides on `&` (no `where`). `Ord` is a record TYPE — a
// dictionary shape; the bound desugars to an implicit dictionary parameter.
min = (x: a, y: a) -> x.lt(y).(True -> x, False -> y): a & a: Ord
```

Anonymous lambdas annotate nothing — `xs.map((x) -> x * 2)`.

## Type functions and containers

A type parameter is an ordinary parameter of kind `Type`; what a function
*returns* tells you which kind of thing it is.

```
Ord     = (a: Type) -> (lt: (a, a) -> Bool, eq: (a, a) -> Bool)   // a dictionary shape
HashMap = (k: Type, v: Type) -> (buckets: List(List((k, v))), size: Int)
List(Int)   HashMap(Str, Int)   Ord(Int)                          // applied → a type
```

`Ord` and `HashMap` are siblings — both type functions; the only difference is
that an `Ord(Int)` value is a dictionary you dispatch through, a `HashMap`
value is data.

## Traits = record dictionaries, impls register by ascription

```
int_ord = (                          // an impl: a value of type Ord(Int)
  lt = (x: Int, y: Int) -> x < y: Bool,
  eq = (x: Int, y: Int) -> x == y: Bool
): Ord(Int)                          // trailing ascription registers THE Ord(Int)
```

Impls are top-level only, so the impl set is statically knowable; a second
`Ord(Int)` anywhere is a coherence error.

## Sums and elimination — match is a product of handlers

```
Shape  = Circle | Square
area = (r: Circle -> 3 * r ^ 2, s: Square -> s ^ 2)   // a product of handler arms
Circle(5).area                                         // eliminate by calling
Circle(5).(r: Circle -> 3 * r ^ 2, s: Square -> s ^ 2) // or inline

result.(Ok -> 1, Err -> 0)        // bare nullary tags omit a binder
n.(0 -> "zero", _ -> "many")      // literal patterns + wildcard
```

## Capture groups — explicit closure environment

`[a, b]` before a lambda's params lists exactly what it closes over (plus the
root scope: builtins, prelude). One construct covers three uses:

```
adder  = (base: Int) -> [base](n: Int) -> base + n: Int: (Int) -> Int  // explicit capture
logger = [io](n: Int) -> { io.print(n) }: Unit                          // effect = captured capability
thunk  = [seed]() -> seed * 2: Int                                       // lazy: forced when called
```

Omit a needed local from the group and it is unbound — completeness is
self-enforcing.

## Propagation

```
x = parse(s)?            // unwrap, or early-exit on the tail variant (Err/None/False)
divisible(n, 3) ? "Fizz" // value-carrying guard: early-exit with the value if True
```
