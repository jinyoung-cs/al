//! The al expression tree. Types are expressions too — an annotation is just
//! an `Expr` in type position — so one tree spans values and types.
//!
//! The tree derives `serde` (de)serialization: it is plain data, so a parsed
//! program can be persisted as a compiled artifact (see `vm`/`tgt`) and reloaded
//! without re-lexing and re-parsing.

use serde::Deserialize;
use serde::Serialize;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Expr {
    Int(i64),
    Float(f64),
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
    /// `try expr` — unwrap a sum's head, or early-exit the enclosing function
    /// with the tail variant (the Result/Option propagation form).
    Try(Box<Expr>),
    /// `ret expr` — early-return: exit the enclosing function with `expr`.
    Ret(Box<Expr>),
    /// `if cond { then } else { els }`, or `if scrut is Pat { then } else { els }`.
    /// `pattern` is `Some` for the `is`-form (matched against `cond`, binding its
    /// payload); `None` for a plain Bool condition. `els` is the optional else
    /// branch — another `If` for `else if`, or a block.
    If {
        cond: Box<Expr>,
        pattern: Option<Box<Param>>,
        then: Box<Expr>,
        els: Option<Box<Expr>>,
    },
    /// `label = value` or `label: Type = value`. The optional annotation is a
    /// type expression (types are expressions in al); the runtime ignores it,
    /// the checker uses it.
    Bind(String, Option<Box<Expr>>, Box<Expr>),
    /// `{ e1; e2; ... }` — last expression is the value.
    Block(Vec<Expr>),
    /// `value : Type` — type ascription. Asserts the value has the given type;
    /// the runtime ignores it, the checker verifies it. `:` means "has type"
    /// uniformly (binding, field, scalar, param), `=` means "binds/has value".
    Ascribe(Box<Expr>, Box<Expr>),
    /// `fn & a: Ord, b: Show` — a constrained function. Each `(var, trait)` bounds
    /// a type variable by a trait (dictionary) it must satisfy. The runtime
    /// ignores the bounds and evaluates the inner function; the checker enforces
    /// that a matching impl is resolvable at each call.
    Bound(Box<Expr>, Vec<(String, String)>),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Field {
    pub label: Option<String>,
    pub value: Expr,
}

/// One parameter / match pattern of a lambda arm.
/// - `bind` is the bound name (`_` is the wildcard: no bind, matches anything).
/// - `tag` matches a sum constructor (`r: Circle`), or names a type (`n: Int`).
/// - `lit` matches a literal value by equality (`"+" -> ...`, `0 -> ...`) — a
///   singleton member, like a nullary constructor.
/// - `type_hint` is true when the annotation comes from a parenthesized
///   function-parameter list (`(n: Int) ->`), where it is a type hint for the
///   checker rather than a runtime dispatch guard. A bare arm `n: Circle ->`
///   still dispatches at runtime and leaves this false.
/// - `ann` is the full annotation as a type expression (`List(a)`, `(a) -> b`),
///   set whenever an annotation is present. The checker reads it; `tag` carries
///   the simple-ident case for runtime dispatch. At most one of `tag`/`lit` is set.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Param {
    pub bind: Option<String>,
    pub tag: Option<String>,
    pub lit: Option<Expr>,
    pub type_hint: bool,
    pub ann: Option<Box<Expr>>,
}

/// One lambda case: `params -> body`. One param is a simple/match arm; several
/// params (`(a, b) -> ...`) destructure a product argument positionally.
///
/// `captures` is an optional explicit capture group `[a, b]` written before the
/// params. `None` keeps the default implicit capture-by-value of the whole
/// enclosing environment; `Some(names)` restricts the closure to *only* those
/// names plus the root scope (builtins, prelude, ambient modules) — so a
/// reference to any other local is unbound, which makes the group's completeness
/// self-enforcing. An empty group `[]` captures nothing beyond the root.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Arm {
    pub captures: Option<Vec<String>>,
    pub params: Vec<Param>,
    pub body: Box<Expr>,
}
