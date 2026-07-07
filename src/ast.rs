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
    /// `ok: t | err: e` — a sum former: labeled variants, each with an optional
    /// payload type (a bare `true` variant has `None`, i.e. a Unit payload).
    /// Declaring it binds each variant name as a constructor in scope.
    Sum(Vec<Variant>),
    /// `[a, b, c]` — an ordered list literal.
    List(Vec<Expr>),
    /// `-x` — arithmetic negation.
    Neg(Box<Expr>),
    /// `()` — the unit value.
    Unit,
    /// `params -> body` — a single lambda. A match is not a lambda; it is a
    /// `Record` of handler lambdas, dispatched by applying it to a sum value
    /// (see `docs/SUMS.md`).
    Lambda(Arm),
    /// `f x` — application. Receiver then argument.
    Apply(Box<Expr>, Box<Expr>),
    /// `recv . field-or-fn` — project if member exists, else reverse-apply.
    Dot(Box<Expr>, Box<Expr>),
    /// `try expr` — unwrap a sum's head, or early-exit the enclosing function
    /// with the tail variant (the Result/Option propagation form).
    Try(Box<Expr>),
    /// `ret expr` — early-return: exit the enclosing function with `expr`.
    Ret(Box<Expr>),
    /// `if cond { then } else { els }`, or `if scrut is variant(binder) { … }`.
    /// `pattern` is `Some` for the `is`-form — the scrutinee `cond` is matched
    /// against a variant, binding its payload; `None` for a plain Bool condition.
    /// `els` is the optional else branch — another `If` for `else if`, or a block.
    If {
        cond: Box<Expr>,
        pattern: Option<Pattern>,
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

/// One variant of a sum declaration: `tag` and its optional payload type
/// (`ok: t` is `tag = "ok"`, payload `Some(t)`; bare `true` is payload `None`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Variant {
    pub tag: String,
    pub payload: Option<Box<Expr>>,
}

/// An `is`-pattern: match a sum value against `tag`, binding its payload to
/// `bind` (`if opt is some(v)` is `tag = "some"`, `bind = Some("v")`; a nullary
/// `is none` leaves `bind` None).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pattern {
    pub tag: String,
    pub bind: Option<String>,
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
