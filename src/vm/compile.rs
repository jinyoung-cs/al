//! The compiler — lower an `Expr` to a flat `Op` sequence. Sequencing becomes
//! push/pop; scopes become explicit open/close ops; control flow is elimination
//! (`.()` match dispatch), not jumps. Nested lambdas and the `rhs` of a `.` ride
//! inline as AST and compile lazily when reached at run time.

use std::rc::Rc;

use crate::front::ast::Expr;
use crate::runtime::eval::Value;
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
        Expr::Var(name) | Expr::Tag(name) => chunk.ops.push(Op::Load(name.clone())),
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
            let tags: Vec<String> = variants.iter().map(|variant| variant.tag.clone()).collect();
            chunk.ops.push(Op::Sum(tags));
        }
        Expr::Record(fields) => {
            // A type-record (all unlabeled `name: T` members) is an inert type-
            // value known at compile time — push it as a constant, don't evaluate
            // the members (their names are labels, not values). Mirrors the tree-
            // walker's `Expr::Record` shape-check so both backends agree. (D5.)
            let is_type_record = fields.iter().all(|field| {
                field.label.is_none()
                    && matches!(&field.value, Expr::Ascribe(inner, _) if matches!(inner.as_ref(), Expr::Var(_)))
            });
            if is_type_record {
                chunk
                    .ops
                    .push(Op::Push(Value::Type(Box::new(expr.clone()))));
            } else {
                let labels: Vec<Option<String>> = fields.iter().map(|f| f.label.clone()).collect();
                for field in fields {
                    compile(&field.value, chunk);
                }
                chunk.ops.push(Op::Record(labels));
            }
        }
        Expr::List(items) => {
            for item in items {
                compile(item, chunk);
            }
            chunk.ops.push(Op::List(items.len()));
        }
        Expr::Lambda(arm) => chunk.ops.push(Op::Closure(Rc::new(arm.clone()))),
        Expr::Apply(head, arg) => {
            // `recv.member(arg)` — module / record-projection-then-apply as one op.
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
        Expr::Bind(name, _, value) => {
            compile(value, chunk);
            chunk.ops.push(Op::Bind(name.clone()));
            chunk.ops.push(Op::Push(Value::Unit));
        }
        Expr::Block(stmts) => compile_block(stmts, chunk),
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
