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
    /// `ok: T | err: E` — a sum former: labeled variants, each with an optional
    /// payload type (a bare `true` variant has `None`, i.e. a Unit payload).
    /// Evaluates to a type-value and binds nothing — a variant value is the
    /// labeled-value literal `(ok = 5)`, constructed directly (D6/D7).
    Sum(Vec<Variant>),
    /// `[a, b, c]` — an ordered list literal.
    List(Vec<Expr>),
    /// `-x` — arithmetic negation.
    Neg(Box<Expr>),
    /// `()` — the unit value.
    Unit,
    /// `params -> body` — a single lambda. A match is not a lambda; it is a
    /// `Record` of handler lambdas, dispatched by applying it to a sum value.
    Lambda(Arm),
    /// `f x` — application. Receiver then argument.
    Apply(Box<Expr>, Box<Expr>),
    /// `recv . rhs` — projection: a product member (by label or index) or a
    /// module child. Not match (a handler record is a function `Sum -> C`, applied
    /// with `|>`) and not reverse-apply (that is `|>`). A miss is an error.
    Dot(Box<Expr>, Box<Expr>),
    /// `recv.arm?` — propagating elimination. If `recv` is a one-field record
    /// labeled `arm`, yields its payload; any other single-variant value early-
    /// exits the enclosing function with the whole value. Reads the value's own
    /// label — no sibling knowledge, no positional tail. Replaces `try`.
    ArmProp(Box<Expr>, String),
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

/// One variant of a sum. Symmetric with a product member (both are the labeled
/// atom `l: T`, label optional): a *labeled* variant `ok: t` is `tag = Some("ok")`,
/// payload `Some(t)`; a bare `true` is `tag = Some("true")`, payload `None`; an
/// *unlabeled* variant `Int` (a bare type in variant position) is `tag = None`,
/// payload `Some(Int)` — selected by its type, not a label.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Variant {
    pub tag: Option<String>,
    pub payload: Option<Box<Expr>>,
}

/// One lambda parameter: a bound name with an optional type annotation.
/// - `bind` is the bound name; `_` is the wildcard (still bound, but conventionally
///   unused — ignores its argument).
/// - `ann` is the parameter's type as a type expression (`Int`, `List(a)`,
///   `(a) -> b`), present when the parameter is annotated. The checker reads it;
///   the runtime ignores it (al is dynamically typed at run time).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Param {
    pub bind: String,
    pub ann: Option<Box<Expr>>,
}

/// A lambda: `params -> body`. One param binds the whole argument; several
/// (`(a, b) -> …`) destructure a product positionally. There is no multi-arm
/// form — branching is a record of these (a match), eliminated by application.
///
/// `captures` is an optional explicit capture group `[a, b]` before the params.
/// `None` keeps implicit capture-by-value of the whole enclosing environment;
/// `Some(names)` restricts the closure to those names plus the root scope, so a
/// reference to any other local is unbound — the group's completeness is
/// self-enforcing. An empty group `[]` captures nothing beyond the root.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Arm {
    pub captures: Option<Vec<String>>,
    pub params: Vec<Param>,
    pub body: Box<Expr>,
}
