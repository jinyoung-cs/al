//! Tree-walking evaluator. Lexical scope via a chained environment.

use std::collections::HashMap;
use std::rc::Rc;

use anyhow::Context as _;

use crate::ast::Arm;
use crate::ast::BinOp;
use crate::ast::Expr;

#[derive(Clone, Debug)]
pub enum Value {
    Int(i64),
    Str(String),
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
    Closure(Rc<Vec<Arm>>, Env),
    /// A builtin function implemented in Rust.
    Native(&'static str, NativeFn),
    Unit,
}

/// A native builtin: unary, taking one (possibly product) argument.
pub type NativeFn = fn(Value) -> anyhow::Result<Value>;

#[derive(Clone, Debug)]
pub struct Env {
    scope: Rc<Scope>,
    ctx: Rc<Ctx>,
    /// Directory imports resolve against — the importing file's parent.
    base: Rc<std::path::PathBuf>,
}

/// Shared across an interpreter run: the root scope (imported modules evaluate
/// as its children, so they see builtins + prelude) and the module cache.
#[derive(Debug)]
struct Ctx {
    root: Rc<Scope>,
    modules: std::cell::RefCell<HashMap<std::path::PathBuf, Value>>,
}

#[derive(Debug, Default)]
struct Scope {
    vars: std::cell::RefCell<HashMap<String, Value>>,
    parent: Option<Rc<Scope>>,
}

impl Default for Env {
    fn default() -> Env {
        let scope = Rc::new(Scope::default());
        let ctx = Rc::new(Ctx {
            root: Rc::clone(&scope),
            modules: std::cell::RefCell::new(HashMap::new()),
        });
        Env { scope, ctx, base: Rc::new(std::path::PathBuf::from(".")) }
    }
}

impl Env {
    fn child(&self) -> Env {
        Env {
            scope: Rc::new(Scope { vars: Default::default(), parent: Some(Rc::clone(&self.scope)) }),
            ctx: Rc::clone(&self.ctx),
            base: Rc::clone(&self.base),
        }
    }

    /// A fresh scope parented at the root (not the current scope), with its own
    /// import base — the evaluation environment for an imported module.
    fn module_env(&self, base: std::path::PathBuf) -> Env {
        Env {
            scope: Rc::new(Scope { vars: Default::default(), parent: Some(Rc::clone(&self.ctx.root)) }),
            ctx: Rc::clone(&self.ctx),
            base: Rc::new(base),
        }
    }

    /// Set the directory that this env's relative imports resolve against.
    pub fn with_base(mut self, base: std::path::PathBuf) -> Env {
        self.base = Rc::new(base);
        self
    }

    pub fn set(&self, name: String, value: Value) {
        self.scope.vars.borrow_mut().insert(name, value);
    }

    fn get(&self, name: &str) -> Option<Value> {
        let mut scope = Some(Rc::clone(&self.scope));
        while let Some(current) = scope {
            if let Some(value) = current.vars.borrow().get(name) {
                return Some(value.clone());
            }
            scope = current.parent.clone();
        }
        None
    }
}

pub fn eval_program(stmts: &[Expr], env: &Env) -> anyhow::Result<Value> {
    let mut last = Value::Unit;
    for stmt in stmts {
        last = eval(stmt, env)?;
    }
    Ok(last)
}

/// Lex, parse, and evaluate source in `env`. The entry point for running a
/// program and the mechanism behind `import`.
pub fn eval_source(src: &str, env: &Env) -> anyhow::Result<Value> {
    let toks = crate::lexer::lex(src)?;
    let stmts = crate::parser::parse(toks)?;
    eval_program(&stmts, env)
}

/// Resolve `import "path"`: read the file relative to the importer's directory,
/// evaluate it as a module (cached), and return its exported value.
fn eval_import(path: &str, env: &Env) -> anyhow::Result<Value> {
    let resolved = env.base.join(path);
    let key = std::fs::canonicalize(&resolved).unwrap_or_else(|_| resolved.clone());
    if let Some(cached) = env.ctx.modules.borrow().get(&key) {
        return Ok(cached.clone());
    }
    let src = std::fs::read_to_string(&resolved)
        .with_context(|| format!("import {}", resolved.display()))?;
    let base = key.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let module = eval_source(&src, &env.module_env(base))
        .with_context(|| format!("evaluating module {}", resolved.display()))?;
    env.ctx.modules.borrow_mut().insert(key, module.clone());
    Ok(module)
}

fn eval(expr: &Expr, env: &Env) -> anyhow::Result<Value> {
    match expr {
        Expr::Unit => Ok(Value::Unit),
        Expr::Import(path) => eval_import(path, env),
        Expr::Int(value) => Ok(Value::Int(*value)),
        Expr::Str(value) => Ok(Value::Str(value.clone())),
        Expr::Var(name) => env
            .get(name)
            .ok_or_else(|| anyhow::anyhow!("unbound variable {name}")),
        // A PascalCase name resolves to its binding (a declared type) if one
        // exists, else stands for its own bare constructor.
        Expr::Tag(name) => Ok(env.get(name).unwrap_or_else(|| Value::Ctor(name.clone()))),
        Expr::Bin(op, lhs, rhs) => eval_bin(*op, eval(lhs, env)?, eval(rhs, env)?),
        Expr::Record(fields) => {
            let members = fields
                .iter()
                .map(|field| Ok((field.label.clone(), eval(&field.value, env)?)))
                .collect::<anyhow::Result<_>>()?;
            Ok(Value::Record(members))
        }
        Expr::Sum(variants) => {
            let tags = variants
                .iter()
                .map(|variant| match variant {
                    Expr::Tag(name) => Ok(name.clone()),
                    other => anyhow::bail!("sum variant must be a constructor, found {other:?}"),
                })
                .collect::<anyhow::Result<_>>()?;
            Ok(Value::Sum(tags))
        }
        Expr::List(items) => {
            let values = items
                .iter()
                .map(|item| eval(item, env))
                .collect::<anyhow::Result<_>>()?;
            Ok(Value::List(Rc::new(values)))
        }
        Expr::Neg(inner) => match eval(inner, env)? {
            Value::Int(value) => Ok(Value::Int(-value)),
            other => anyhow::bail!("cannot negate {other:?}"),
        },
        Expr::Lambda(arms) => Ok(Value::Closure(Rc::new(arms.clone()), env.clone())),
        Expr::Apply(head, arg) => apply(eval(head, env)?, eval(arg, env)?),
        Expr::Dot(recv, rhs) => eval_dot(recv, rhs, env),
        Expr::Bind(name, value) => {
            let value = eval(value, env)?;
            env.set(name.clone(), value);
            Ok(Value::Unit)
        }
        Expr::Block(stmts) => eval_program(stmts, &env.child()),
    }
}

fn eval_bin(op: BinOp, lhs: Value, rhs: Value) -> anyhow::Result<Value> {
    // `==` is structural over every value kind.
    if matches!(op, BinOp::Eq) {
        return Ok(boolean(value_eq(&lhs, &rhs)));
    }
    // `+` concatenates strings and lists.
    if matches!(op, BinOp::Add) {
        match (&lhs, &rhs) {
            (Value::Str(left), Value::Str(right)) => return Ok(Value::Str(format!("{left}{right}"))),
            (Value::List(left), Value::List(right)) => {
                let mut joined = (**left).clone();
                joined.extend((**right).iter().cloned());
                return Ok(Value::List(Rc::new(joined)));
            }
            _ => {}
        }
    }

    let (Value::Int(left), Value::Int(right)) = (&lhs, &rhs) else {
        anyhow::bail!("arithmetic on non-integers: {lhs:?} {op:?} {rhs:?}");
    };
    let (left, right) = (*left, *right);
    Ok(match op {
        BinOp::Add => Value::Int(left + right),
        BinOp::Sub => Value::Int(left - right),
        BinOp::Mul => Value::Int(left * right),
        BinOp::Div => {
            anyhow::ensure!(right != 0, "division by zero");
            Value::Int(left / right)
        }
        BinOp::Mod => {
            anyhow::ensure!(right != 0, "modulo by zero");
            Value::Int(left.rem_euclid(right))
        }
        BinOp::Pow => {
            anyhow::ensure!(right >= 0, "negative exponent {right}");
            Value::Int(left.pow(right as u32))
        }
        BinOp::Lt => boolean(left < right),
        BinOp::Gt => boolean(left > right),
        BinOp::Eq => unreachable!("handled above"),
    })
}

/// Structural equality across value kinds; differing kinds compare unequal.
fn value_eq(lhs: &Value, rhs: &Value) -> bool {
    match (lhs, rhs) {
        (Value::Int(left), Value::Int(right)) => left == right,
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
            left.len() == right.len()
                && left.iter().zip(right.iter()).all(|(a, b)| value_eq(a, b))
        }
        (Value::Record(left), Value::Record(right)) => {
            left.len() == right.len()
                && left.iter().zip(right.iter()).all(|((ln, lv), (rn, rv))| {
                    ln == rn && value_eq(lv, rv)
                })
        }
        _ => false,
    }
}

/// Comparisons yield the nullary sum constructors `True` / `False`, so they
/// compose with match like any other tag.
fn boolean(cond: bool) -> Value {
    Value::Tagged(if cond { "True" } else { "False" }.into(), Box::new(Value::Unit))
}

/// `recv . rhs` — project if `rhs` names a member of a record; otherwise
/// reverse-apply (`recv` becomes the argument to `rhs`).
fn eval_dot(recv: &Expr, rhs: &Expr, env: &Env) -> anyhow::Result<Value> {
    let receiver = eval(recv, env)?;
    if let (Value::Record(members), Expr::Var(label) | Expr::Tag(label)) = (&receiver, rhs)
        && let Some((_, value)) = members.iter().find(|(name, _)| name.as_deref() == Some(label))
    {
        return Ok(value.clone());
    }
    apply(eval(rhs, env)?, receiver)
}

fn apply(head: Value, arg: Value) -> anyhow::Result<Value> {
    match head {
        Value::Native(_, func) => func(arg),
        Value::Ctor(tag) => Ok(Value::Tagged(tag, Box::new(arg))),
        Value::Closure(arms, captured) => {
            for arm in arms.iter() {
                let Some(scope) = bind_arm(arm, &arg, &captured) else {
                    continue;
                };
                return eval(&arm.body, &scope);
            }
            anyhow::bail!("no match arm for {arg:?}")
        }
        other => anyhow::bail!("cannot apply non-function {other:?}"),
    }
}

/// Binds an arm's pattern against `arg`, returning the call scope on a match.
///
/// An annotation (`tag`) is type-dispatch: against a tagged value it checks the
/// constructor and binds the payload; against a primitive it is a (currently
/// ignored) type annotation that always matches and binds the whole value. A
/// bare binder is a catch-all; a tag-only arm matches a nullary constructor.
fn bind_arm(arm: &Arm, arg: &Value, captured: &Env) -> Option<Env> {
    let scope = captured.child();
    let bound = match (&arm.tag, &arm.bind, arg) {
        // `n: Circle -> ...` — match the constructor, bind its payload.
        (Some(tag), Some(_), Value::Tagged(actual, payload)) if tag == actual => {
            (**payload).clone()
        }
        (Some(tag), Some(_), Value::Ctor(actual)) if tag == actual => Value::Unit,
        // `n: Int -> ...` against a primitive — annotation ignored (dynamic).
        (Some(_), Some(_), value) if !is_tagged(value) => value.clone(),
        // tag mismatch on a tagged value.
        (Some(_), Some(_), _) => return None,
        // `True -> ...` — nullary tag pattern, no binder.
        (Some(tag), None, Value::Ctor(actual)) if tag == actual => Value::Unit,
        (Some(tag), None, Value::Tagged(actual, _)) if tag == actual => Value::Unit,
        (Some(_), None, _) => return None,
        // `n -> ...` — catch-all.
        (None, _, value) => value.clone(),
    };
    if let Some(name) = &arm.bind {
        scope.set(name.clone(), bound);
    }
    Some(scope)
}

/// Whether a value carries a constructor tag (so an arm annotation dispatches
/// on it rather than being an ignored type hint).
fn is_tagged(value: &Value) -> bool {
    matches!(value, Value::Tagged(..) | Value::Ctor(_))
}

impl std::fmt::Display for Value {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Int(value) => write!(formatter, "{value}"),
            Value::Str(value) => write!(formatter, "{value:?}"),
            Value::Unit => write!(formatter, "()"),
            Value::Ctor(tag) => write!(formatter, "{tag}"),
            Value::Sum(tags) => write!(formatter, "{}", tags.join(" | ")),
            Value::Tagged(tag, payload) => match **payload {
                Value::Unit => write!(formatter, "{tag}"),
                _ => write!(formatter, "{tag} {payload}"),
            },
            Value::Closure(..) => write!(formatter, "<fn>"),
            Value::Native(name, _) => write!(formatter, "<native {name}>"),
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
            Value::Record(members) => {
                write!(formatter, "(")?;
                for (idx, (label, value)) in members.iter().enumerate() {
                    if idx > 0 {
                        write!(formatter, ", ")?;
                    }
                    match label {
                        Some(name) => write!(formatter, "{name}: {value}")?,
                        None => write!(formatter, "{value}")?,
                    }
                }
                write!(formatter, ")")
            }
        }
    }
}
