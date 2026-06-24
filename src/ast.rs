//! al expression tree. Untyped value fragment only.

#[derive(Clone, Debug)]
pub enum Expr {
    Int(i64),
    Str(String),
    Var(String),
    /// PascalCase tag in head position — a sum constructor, e.g. `Circle`.
    Tag(String),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    /// `a , b , ...` — a record. Members carry an optional label.
    Record(Vec<Field>),
    /// `A | B | ...` — a sum type former. Variants are types/constructors.
    Sum(Vec<Expr>),
    /// `[a, b, c]` — an ordered list literal.
    List(Vec<Expr>),
    /// `-x` — arithmetic negation.
    Neg(Box<Expr>),
    /// `()` — the unit value.
    Unit,
    /// `param -> body`. Param pattern is the lhs; multiple arms => match.
    Lambda(Vec<Arm>),
    /// `f x` — application. Receiver then argument.
    Apply(Box<Expr>, Box<Expr>),
    /// `recv . field-or-fn` — project if member exists, else reverse-apply.
    Dot(Box<Expr>, Box<Expr>),
    /// `expr?` — unwrap a sum's head, or early-exit the enclosing function with
    /// the tail variant.
    Try(Box<Expr>),
    /// `cond ? value` — a value-carrying guard: if `cond` is True, early-exit
    /// the enclosing function with `value`; otherwise continue (yields Unit).
    Guard(Box<Expr>, Box<Expr>),
    /// `label = value` or `label: Type = value`. The optional annotation is a
    /// type expression (types are expressions in al); the runtime ignores it,
    /// the checker uses it.
    Bind(String, Option<Box<Expr>>, Box<Expr>),
    /// `{ e1; e2; ... }` — last expression is the value.
    Block(Vec<Expr>),
}

#[derive(Clone, Copy, Debug)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Eq,
    Lt,
    Gt,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub label: Option<String>,
    pub value: Expr,
}

/// One parameter of a lambda arm. `tag` matches a sum constructor
/// (`r: Circle`); `bind` is the bound name.
#[derive(Clone, Debug)]
pub struct Param {
    pub bind: Option<String>,
    pub tag: Option<String>,
}

/// One lambda case: `params -> body`. One param is a simple/match arm; several
/// params (`(a, b) -> ...`) destructure a product argument positionally.
#[derive(Clone, Debug)]
pub struct Arm {
    pub params: Vec<Param>,
    pub body: Box<Expr>,
}
