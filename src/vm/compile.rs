//! The compiler — lower an `Expr` to a flat `Op` sequence. Control flow becomes
//! real jumps; sequencing becomes push/pop; scopes become explicit open/close
//! ops. Nested lambdas and the `rhs` of a `.` ride inline as AST and compile
//! lazily when reached at run time.

use std::rc::Rc;

use crate::ast::Expr;
use crate::ast::Param;
use crate::eval::Value;
use crate::vm::op::Chunk;
use crate::vm::op::Op;

pub(super) fn compile(expr: &Expr, chunk: &mut Chunk) {
    match expr {
        Expr::Ascribe(value, _) => compile(value, chunk),
        // A constrained function: compile the inner closure, then wrap it with
        // its bounds so a call can thread the trait dictionaries.
        Expr::Bound(value, bounds) => {
            compile(value, chunk);
            chunk.ops.push(Op::Bound(bounds.clone()));
        }
        Expr::Unit => chunk.ops.push(Op::Push(Value::Unit)),
        Expr::Int(n) => chunk.ops.push(Op::Push(Value::Int(*n))),
        Expr::Float(n) => chunk.ops.push(Op::Push(Value::Float(*n))),
        Expr::Str(s) => chunk.ops.push(Op::Push(Value::Str(s.clone()))),
        Expr::Var(name) => chunk.ops.push(Op::LoadVar(name.clone())),
        Expr::Tag(name) => chunk.ops.push(Op::LoadTag(name.clone())),
        Expr::Neg(inner) => {
            compile(inner, chunk);
            chunk.ops.push(Op::Neg);
        }
        Expr::Bin(op, lhs, rhs) => {
            compile(lhs, chunk);
            compile(rhs, chunk);
            chunk.ops.push(Op::Bin(*op));
        }
        Expr::Sum(variants) => {
            // A sum former is a static set of tags; the tail is registered at run
            // time (it depends on the runtime tail-tag set), so emit a Sum op.
            let tags: Vec<String> = variants
                .iter()
                .filter_map(|v| match v {
                    Expr::Tag(name) => Some(name.clone()),
                    _ => None,
                })
                .collect();
            chunk.ops.push(Op::Sum(tags));
        }
        Expr::Record(fields) => {
            let labels: Vec<Option<String>> = fields.iter().map(|f| f.label.clone()).collect();
            for field in fields {
                compile(&field.value, chunk);
            }
            chunk.ops.push(Op::Record(labels));
        }
        Expr::List(items) => {
            for item in items {
                compile(item, chunk);
            }
            chunk.ops.push(Op::List(items.len()));
        }
        Expr::Lambda(arms) => chunk.ops.push(Op::Closure(Rc::new(arms.clone()))),
        Expr::Apply(head, arg) => {
            // `recv.member(arg)` — UFCS / module / record dispatch as one op.
            if let Expr::Dot(recv, func) = head.as_ref()
                && let Expr::Var(name) | Expr::Tag(name) = func.as_ref()
            {
                compile(recv, chunk);
                compile(arg, chunk);
                chunk.ops.push(Op::DotCall(name.clone()));
                return;
            }
            compile(head, chunk);
            compile(arg, chunk);
            chunk.ops.push(Op::Call);
        }
        Expr::Dot(recv, rhs) => {
            compile(recv, chunk);
            chunk.ops.push(Op::Dot(rhs.clone()));
        }
        Expr::Try(inner) => {
            compile(inner, chunk);
            chunk.ops.push(Op::Try);
        }
        Expr::Ret(value) => {
            compile(value, chunk);
            chunk.ops.push(Op::Ret);
        }
        Expr::If {
            cond,
            pattern,
            then,
            els,
        } => compile_if(cond, pattern.as_deref(), then, els.as_deref(), chunk),
        Expr::Bind(name, _, value) => {
            compile(value, chunk);
            chunk.ops.push(Op::Bind(name.clone()));
            chunk.ops.push(Op::Push(Value::Unit));
        }
        Expr::Block(stmts) => compile_block(stmts, chunk),
    }
}

/// `if cond [is Pat] { then } else { els }`, compiled to jumps. A fresh child
/// scope wraps the branch so an `is`-pattern's payload binding can't leak; the
/// scope is closed after the `then` branch (taken) or at the else (not taken).
/// The bool form is the same shape minus the `IsPattern` op.
fn compile_if(
    cond: &Expr,
    pattern: Option<&Param>,
    then: &Expr,
    els: Option<&Expr>,
    chunk: &mut Chunk,
) {
    compile(cond, chunk);
    chunk.ops.push(Op::PushChild);
    if let Some(param) = pattern {
        // Match the scrutinee, binding its payload into the fresh scope, and
        // replace it on the stack with the Bool test result.
        chunk.ops.push(Op::IsPattern(Box::new(param.clone())));
    }
    chunk.ops.push(Op::JumpIfFalse(0));
    let test = chunk.ops.len() - 1;
    compile(then, chunk);
    chunk.ops.push(Op::PopScope);
    chunk.ops.push(Op::Jump(0));
    let end_jump = chunk.ops.len() - 1;
    let else_start = chunk.ops.len();
    chunk.ops.push(Op::PopScope); // not taken: close the branch scope
    compile_else(els, chunk);
    let end = chunk.ops.len();
    patch(chunk, test, else_start);
    patch(chunk, end_jump, end);
}

fn compile_else(els: Option<&Expr>, chunk: &mut Chunk) {
    match els {
        Some(branch) => {
            chunk.ops.push(Op::PushChild);
            compile(branch, chunk);
            chunk.ops.push(Op::PopScope);
        }
        None => chunk.ops.push(Op::Push(Value::Unit)),
    }
}

/// A `{ … }` block: statements separated by `Pop`, last is the value, bindings
/// scoped. Mirrors `eval_program`'s frame-per-rebind discipline.
fn compile_block(stmts: &[Expr], chunk: &mut Chunk) {
    // A block opens exactly one child scope and closes it — so it always
    // balances regardless of how many rebinds occur inside. A rebinding `Bind`
    // forks that one scope *in place* (ForkScope) rather than stacking a new
    // entry, matching `eval_program`'s capture-by-value frame discipline.
    chunk.ops.push(Op::PushChild);
    if stmts.is_empty() {
        chunk.ops.push(Op::Push(Value::Unit));
        chunk.ops.push(Op::PopScope);
        return;
    }
    let last = stmts.len() - 1;
    for (idx, stmt) in stmts.iter().enumerate() {
        match stmt {
            Expr::Bind(name, _, value) => {
                chunk.ops.push(Op::ForkScope(name.clone()));
                compile(value, chunk);
                chunk.ops.push(Op::Bind(name.clone()));
                if idx == last {
                    chunk.ops.push(Op::Push(Value::Unit));
                }
            }
            other => {
                compile(other, chunk);
                if idx != last {
                    chunk.ops.push(Op::Pop);
                }
            }
        }
    }
    chunk.ops.push(Op::PopScope);
}

/// Back-patch a forward jump's target once its destination is known.
fn patch(chunk: &mut Chunk, at: usize, target: usize) {
    match &mut chunk.ops[at] {
        Op::JumpIfFalse(slot) | Op::Jump(slot) => *slot = target,
        _ => unreachable!("patch target is not a jump"),
    }
}
