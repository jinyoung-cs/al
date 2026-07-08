//! A bytecode virtual machine for al — a second backend behind the same `Value`
//! and `Env` as the tree-walker (`eval.rs`), which stays the reference semantics.
//!
//! An expression compiles to a flat `Op` chunk (`compile`) and runs on an
//! operand stack (`exec`), so evaluation is a dispatch loop rather than
//! per-AST-node Rust recursion. Branches are real jumps; sequencing is push/pop.
//! Rust recursion happens only at a call (`exec`'s `vm_apply`, depth-guarded),
//! which is also where an early-exit (`Flow::Propagate`) becomes the call's
//! result.
//!
//! Locals stay *named* in the `Env` scope chain (not stack slots), so closures,
//! capture groups, mutual recursion, and module resolution reuse the
//! tree-walker's machinery verbatim — the VM owns control flow and the operand
//! stack, not the name-resolution model.
//!
//! Layout: `op` is the instruction set (shared vocabulary), `compile` lowers an
//! `Expr` to ops, `exec` runs them. This module is the public entry.

pub mod artifact;
mod compile;
mod exec;
mod op;

use crate::front::ast::Expr;
use crate::runtime::eval::Env;
use crate::runtime::eval::Flow;
use crate::runtime::eval::Value;

/// Lex, parse, and run source on the VM, returning the value and resulting scope
/// (so the REPL can thread bindings) — the VM analogue of `eval::eval_source`.
pub fn run_source(src: &str, env: &Env) -> anyhow::Result<(Value, Env)> {
    let stmts = crate::front::parser::parse(crate::front::lexer::lex(src)?)?;
    run_program(&stmts, env)
}

/// Compile + run a whole program (a statement sequence) on the VM, threading the
/// scope like `eval_program` so bindings persist for the REPL.
pub fn run_program(stmts: &[Expr], env: &Env) -> anyhow::Result<(Value, Env)> {
    let mut current = env.clone();
    let mut last = Value::Unit;
    for stmt in stmts {
        match stmt {
            Expr::Bind(name, _, value_expr) => {
                if current.has_local(name) {
                    current = current.child();
                }
                match run_expr(value_expr, &current)? {
                    Flow::Value(value) => {
                        // A top-level impl registers its dictionary, as in the
                        // tree-walker, so bounded calls resolve it.
                        crate::runtime::eval::register_impl(value_expr, &value, &current);
                        current.set(name.clone(), value);
                    }
                    Flow::Propagate(value) => return Ok((value, current)),
                }
                last = Value::Unit;
            }
            other => match run_expr(other, &current)? {
                Flow::Value(value) => last = value,
                Flow::Propagate(value) => return Ok((value, current)),
            },
        }
    }
    Ok((last, current))
}

/// Compile a single expression to a chunk and execute it. The call boundary in
/// `exec` recurses back here to run function bodies, so a recursive al call
/// compiles its body afresh each invocation (an in-memory chunk cache is the
/// natural future optimization).
fn run_expr(expr: &Expr, env: &Env) -> anyhow::Result<Flow> {
    let mut chunk = op::Chunk::default();
    compile::compile(expr, &mut chunk);
    exec::exec(&chunk.ops, env)
}
