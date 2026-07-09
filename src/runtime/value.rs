//! Runtime values — the data the evaluator produces, plus structural
//! equality and display. No evaluation logic lives here; a `Value` is inert
//! data (a `Closure` carries its captured `Env`, but does not run it).

use std::rc::Rc;

use crate::front::ast::Arm;
use crate::front::ast::Expr;
use crate::runtime::eval::Env;

#[derive(Clone, Debug)]
pub enum Value {
    Int(i64),
    Float(f64),
    Str(String),
    /// A type as a first-class value (full-B): a product/labeled type expression
    /// evaluates to this, carrying the raw annotation AST. Inert for now — the
    /// resolved structure is the checker's job; a later stage projects (`.Type`)
    /// and erases it. `Point = (x: Int, y: Int)` binds `Point` to `Type(...)`.
    Type(Box<Expr>),
    /// Labeled members (`x = 1`) and positional members keyed by index.
    Record(Vec<(Option<String>, Value)>),
    /// A sum value: constructor tag + payload.
    Tagged(String, Box<Value>),
    /// A bare constructor awaiting its payload, e.g. `Circle`.
    Ctor(String),
    /// A sum type: the set of variant tags it admits, e.g. `True | False`.
    Sum(Vec<String>),
    /// `[a, b, c]` — an ordered, homogeneous-by-convention list.
    List(Rc<Vec<Value>>),
    /// A keyed collection — insertion-ordered `(key, value)` pairs, keys
    /// compared structurally (`value_eq`). Keys are arbitrary values, so no
    /// `Hash` is required; lookup is linear, which is fine for the symbol-table
    /// scale this serves. Built/queried via the `Map`/`get`/`set`/`has`/`keys`
    /// builtins.
    Map(Rc<Vec<(Value, Value)>>),
    Closure(Rc<Arm>, Env),
    /// A bounded function (`min = … & a: Ord`): a closure plus the constraints
    /// `(var, trait)`. On a call, each bound var is resolved to a concrete type
    /// by the runtime kind of the argument bound to it, the matching dictionary
    /// is looked up, and its methods are threaded into the call scope — so a
    /// method call in the body (`x.lt(y)` → `lt(x, y)`) resolves through the
    /// dictionary. The Wadler-Blott implicit-dictionary desugaring, done at the
    /// call boundary rather than by rewriting the body.
    Bounded(Rc<Arm>, Env, Rc<Vec<(String, String)>>),
    /// A builtin function implemented in Rust.
    Native(&'static str, NativeFn),
    /// A lazy namespace backed by a directory — `.`-projection resolves a child
    /// `.al` file (a module) or subdirectory (another `Dir`).
    Dir(Rc<std::path::PathBuf>),
    Unit,
}

/// A native builtin: unary, taking one (possibly product) argument.
pub type NativeFn = fn(Value) -> anyhow::Result<Value>;

/// A value with no observable structure — a function or a directory handle.
/// Such values are not comparable (`==` on them is an error, not `false`).
pub(crate) fn is_opaque(value: &Value) -> bool {
    matches!(
        value,
        Value::Closure(..) | Value::Bounded(..) | Value::Native(..) | Value::Dir(_)
    )
}

pub(crate) fn value_eq(lhs: &Value, rhs: &Value) -> bool {
    match (lhs, rhs) {
        (Value::Int(left), Value::Int(right)) => left == right,
        (Value::Float(left), Value::Float(right)) => left == right,
        (Value::Str(left), Value::Str(right)) => left == right,
        (Value::Unit, Value::Unit) => true,
        (Value::Ctor(left), Value::Ctor(right)) => left == right,
        (Value::Tagged(left, lp), Value::Tagged(right, rp)) => left == right && value_eq(lp, rp),
        // A nullary tag and its applied-Unit form are the same value.
        (Value::Ctor(tag), Value::Tagged(other, payload))
        | (Value::Tagged(other, payload), Value::Ctor(tag)) => {
            tag == other && matches!(**payload, Value::Unit)
        }
        (Value::List(left), Value::List(right)) => {
            left.len() == right.len() && left.iter().zip(right.iter()).all(|(a, b)| value_eq(a, b))
        }
        (Value::Record(left), Value::Record(right)) => record_eq(left, right),
        // Maps are equal as key→value sets: same size and every entry matches by
        // structural key + value, order-independent.
        (Value::Map(left), Value::Map(right)) => {
            left.len() == right.len()
                && left.iter().all(|(lk, lv)| {
                    right
                        .iter()
                        .find(|(rk, _)| value_eq(lk, rk))
                        .is_some_and(|(_, rv)| value_eq(lv, rv))
                })
        }
        // Sum types are equal when they admit the same multiset of variant
        // tags, regardless of order.
        (Value::Sum(left), Value::Sum(right)) => bijection(left, right, |a, b| a == b),
        // Type-values compare by their rendered type syntax — a stage-1 stand-in
        // for structural type equality (the checker already compares structurally;
        // this keeps the runtime consistent until type-values carry resolved
        // structure). `(x: Int, y: Int) == (x: Int, y: Int)`.
        (Value::Type(left), Value::Type(right)) => render_type(left) == render_type(right),
        _ => false,
    }
}

/// True when `left` and `right` have a one-to-one matching under `eq` — a true
/// bijection, so duplicates can't share a partner. O(n²), fine for small n.
fn bijection<T>(left: &[T], right: &[T], eq: impl Fn(&T, &T) -> bool) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut used = vec![false; right.len()];
    for item in left {
        let Some(idx) = right
            .iter()
            .enumerate()
            .position(|(idx, candidate)| !used[idx] && eq(item, candidate))
        else {
            return false;
        };
        used[idx] = true;
    }
    true
}

type Member = (Option<String>, Value);

/// Record equality respecting the "product is a set" model: labeled members
/// match by label regardless of order; unlabeled members match positionally
/// (an unlabeled product is an ordered tuple).
fn record_eq(left: &[Member], right: &[Member]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let unlabeled = |members: &[Member]| -> Vec<Value> {
        members
            .iter()
            .filter(|(label, _)| label.is_none())
            .map(|(_, v)| v.clone())
            .collect()
    };
    let left_pos = unlabeled(left);
    let right_pos = unlabeled(right);
    if left_pos.len() != right_pos.len()
        || !left_pos
            .iter()
            .zip(right_pos.iter())
            .all(|(a, b)| value_eq(a, b))
    {
        return false;
    }
    // Labeled members match by (label, value) under a true bijection, so
    // duplicate labels can't share a partner.
    let left_lab = labeled_members(left);
    let right_lab = labeled_members(right);
    bijection(&left_lab, &right_lab, |(ln, lv), (rn, rv)| {
        ln == rn && value_eq(lv, rv)
    })
}

fn labeled_members(members: &[Member]) -> Vec<(&str, &Value)> {
    members
        .iter()
        .filter_map(|(label, value)| label.as_deref().map(|name| (name, value)))
        .collect()
}

/// The Bool value for a condition — the nullary sum variant `true` / `false`,
/// under the dissolved construction (D7) a one-field Unit record `(true = ())` /
/// `(false = ())`. Displays as the bare label; matched by label via `|> handlers`.
pub(crate) fn boolean(cond: bool) -> Value {
    Value::Record(vec![(
        Some(if cond { "true" } else { "false" }.into()),
        Value::Unit,
    )])
}

impl std::fmt::Display for Value {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Int(value) => write!(formatter, "{value}"),
            // `{value:?}` keeps a trailing `.0` (`2.0`, not `2`) so a float reads
            // distinctly from an Int.
            Value::Float(value) => write!(formatter, "{value:?}"),
            Value::Str(value) => write!(formatter, "{value:?}"),
            Value::Unit => write!(formatter, "()"),
            Value::Ctor(tag) => write!(formatter, "{tag}"),
            Value::Sum(tags) => write!(formatter, "{}", tags.join(" | ")),
            Value::Tagged(tag, payload) => match **payload {
                Value::Unit => write!(formatter, "{tag}"),
                _ => write!(formatter, "{tag} {payload}"),
            },
            Value::Closure(..) | Value::Bounded(..) => write!(formatter, "<fn>"),
            Value::Native(name, _) => write!(formatter, "<native {name}>"),
            Value::Dir(path) => write!(formatter, "<dir {}>", path.display()),
            // A type-value renders as its type syntax (`(x: Int, y: Int)`).
            Value::Type(annotation) => write!(formatter, "{}", render_type(annotation)),
            Value::List(items) => {
                write!(formatter, "[")?;
                for (idx, value) in items.iter().enumerate() {
                    if idx > 0 {
                        write!(formatter, ", ")?;
                    }
                    write!(formatter, "{value}")?;
                }
                write!(formatter, "]")
            }
            // A one-field labeled record whose payload is Unit is a nullary sum
            // variant (`(none = ())`, `(true = ())`) — show just the label, so a
            // Bool/`none` reads as `true`/`none`, not `(true = ())`. (D7.)
            Value::Record(members) => match members.as_slice() {
                [(Some(label), Value::Unit)] => write!(formatter, "{label}"),
                _ => {
                    write!(formatter, "(")?;
                    for (idx, (label, value)) in members.iter().enumerate() {
                        if idx > 0 {
                            write!(formatter, ", ")?;
                        }
                        match label {
                            Some(name) => write!(formatter, "{name} = {value}")?,
                            None => write!(formatter, "{value}")?,
                        }
                    }
                    write!(formatter, ")")
                }
            },
            // `Map{k = v, …}` — distinct from a record's `(…)`.
            Value::Map(entries) => {
                write!(formatter, "Map{{")?;
                for (idx, (key, value)) in entries.iter().enumerate() {
                    if idx > 0 {
                        write!(formatter, ", ")?;
                    }
                    write!(formatter, "{key} = {value}")?;
                }
                write!(formatter, "}}")
            }
        }
    }
}

/// Render a type-annotation `Expr` as al type syntax, for displaying a
/// `Value::Type`. Covers the shapes a type-value carries — a product of labeled
/// members `(x: Int, y: Int)`, a bare type name, a nested product; anything else
/// falls back to a terse debug form (unreachable for well-formed type-values).
fn render_type(expr: &Expr) -> String {
    match expr {
        Expr::Var(name) | Expr::Tag(name) => name.clone(),
        Expr::Ascribe(inner, ty) => match inner.as_ref() {
            Expr::Var(label) => format!("{label}: {}", render_type(ty)),
            _ => render_type(ty),
        },
        Expr::Record(fields) => {
            let members: Vec<String> = fields.iter().map(|f| render_type(&f.value)).collect();
            format!("({})", members.join(", "))
        }
        other => format!("{other:?}"),
    }
}
