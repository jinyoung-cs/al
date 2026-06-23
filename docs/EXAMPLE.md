// ─── al: syntax reference ───────────────────────────────────────────
// snake_case = value, PascalCase = type. one algebra at both levels.

// value arithmetic
1 + 2 | 1 - 2 | 1 * 2 | 1 / 2 | 1 ^ 2

// type arithmetic — mirrors values by cardinality |·|
A | B       // sum       |A| + |B|
A , B       // product   |A| * |B|
A -> B      // function  |B| ^ |A|

// labeling: `label : Type = value`. `:` labels (type slot / record field),
// `=` binds a name in scope. record fields always use `:`, never `=`.
x: Int = 1          // full
y: Int              // type-only
z = 1               // value-only, inferred

// () groups (precedence only). {} is an expression block.
area = r: Int -> { sq = r * r; sq * 3 }

// ─── products are SETS OF TYPES ─────────────────────────────────────
// unordered, duplicate-free. a label is a TYPE OP minting a fresh type,
// so it both distinguishes members and bans repeats — for free.
Pair  = Int, String         // ok      | Int, String == String, Int
Point = x: Int, y: Int      // x: Int, y: Int are distinct branded members
// Int, Int                 // ERROR — duplicate member
// x: Int, x: Int           // ERROR — duplicate member

// brand is a one-way subtype: `x: Int` is-a Int; an Int is not an `x: Int`.

point: Point = x: 1, y: 2
pair:  Pair  = 1, "hi"
point.x                     // project by label
pair.String                 // project by type (unique member)

// Void = empty (|Void|=0), Unit = single (|Unit|=1). named, not 0/1.
// A | Void ~= A    A , Unit ~= A

// ─── functions, generics, constructors: all just `->` ───────────────
// a type param is an ordinary arg of kind Type. what it RETURNS differs:
Id  = a: Type -> a -> a         // returns a value  => generic (∀)
Map = k: Type, v: Type -> Type  // returns a type   => type constructor
Map(String, Int)                // : Type, concrete
Map(String)                     // : Type -> Type, partial

// ─── elimination = the exponent laws ────────────────────────────────
// call a function | project a product | match a sum.
// match is NOT a keyword: (A|B)->C  ==  (A->C, B->C) — a product of handlers.
Shape  = Circle | Square
Circle = Float                  // branded scalar — read bare as its number
Square = Float
area = r: Circle -> 3 * r^2, s: Square -> s^2     // : Shape -> Float
my_shape.area                                      // eliminate by calling
my_shape.(r: Circle -> 3*r^2, s: Square -> s^2)    // or inline

// ─── existential: a product with a hidden type member ───────────────
Widget = exists a, (self: a, render: a -> Pixels)
ui: List(Widget) = [button, slider, label]         // heterogeneous, type hidden
