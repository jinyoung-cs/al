//! A bytecode virtual machine for al — a second backend behind the same `Value`
//! and `Env` as the tree-walker (`eval.rs`), which stays the reference semantics.
//!
//! Each function body (and the top-level program) compiles once to a flat `Op`
//! chunk and executes on an operand stack, so evaluation is a dispatch loop
//! rather than per-AST-node Rust recursion. Branches are real jumps; sequencing
//! is push/pop. Rust recursion happens only at a `Call` (depth-guarded, exactly
//! as `apply` does), which is also where an early-exit (`Flow::Propagate`) is
//! absorbed into the call's result.
//!
//! Locals stay *named* in the `Env` scope chain (not stack slots), so closures,
//! capture groups, mutual recursion, and module resolution reuse the
//! tree-walker's machinery verbatim — the VM owns control flow and the operand
//! stack, not the name-resolution model. Compiled chunks are cached per AST body
//! by pointer identity, so a recursive function compiles once.

use std::rc::Rc;

use crate::ast::Arm;
use crate::ast::BinOp;
use crate::ast::Expr;
use crate::ast::Param;
use crate::eval;
use crate::eval::Env;
use crate::eval::Flow;
use crate::eval::Value;

/// One bytecode instruction. Operands that need rich data (literals, names,
/// nested lambdas, sub-chunks) carry it inline rather than via a constant pool —
/// chunks are produced once per body and cached, so the simplicity wins.
enum Op {
    /// Push a constant value.
    Push(Value),
    /// Build a `Value::Sum` from the given variant tags, registering the tail.
    Sum(Vec<String>),
    /// Resolve a lowercase name (scope chain, then ambient) and push it.
    LoadVar(String),
    /// Resolve a PascalCase name (binding, ambient, else bare constructor).
    LoadTag(String),
    /// Make a closure value from these arms, capturing the current env.
    Closure(Rc<Vec<Arm>>),
    /// Negate the top of stack (Int).
    Neg,
    /// Apply a binary operator to the top two values (`lhs op rhs`).
    Bin(BinOp),
    /// Pop `n` values into a record with the given labels (bottom-to-top order).
    Record(Vec<Option<String>>),
    /// Pop `n` values into a list (bottom-to-top order).
    List(usize),
    /// Pop callee then argument (argument on top) and apply.
    Call,
    /// `recv.rhs` — delegate to the tree-walker's dot logic for the receiver on
    /// top of stack. The rhs AST rides inline (it may be a projection or a pipe).
    Dot(Box<Expr>),
    /// UFCS / module / record dispatch for `recv.member(arg)`. `recv` then `arg`
    /// are on the stack (arg on top); `member` is the name.
    DotCall(String),
    /// Bind the top of stack to `name` in the current scope.
    Bind(String),
    /// Open a fresh child scope (a block, or an `is`-pattern branch whose payload
    /// binding must not leak). Balanced by exactly one `PopScope`.
    PushChild,
    /// Before rebinding an already-bound local, fork the *current* scope in place
    /// (replace the top of the scope stack with a child) so earlier closures keep
    /// the old value — capture-by-value — without adding a scope-stack entry the
    /// block would have to balance. A no-op when the name isn't a local yet.
    ForkScope(String),
    /// Close the innermost scope opened by `PushChild`.
    PopScope,
    /// `try` the top of stack: unwrap a sum head, or early-exit on its tail.
    Try,
    /// Early-return with the top of stack (`ret`).
    Ret,
    /// Match the top of stack against a constructor pattern, binding its payload
    /// in the current scope. Pushes a Bool tag (matched / not).
    IsPattern(Box<Param>),
    /// Pop a Bool; jump to the target if it is `False`.
    JumpIfFalse(usize),
    /// Unconditional jump.
    Jump(usize),
    /// Discard the top of stack (statement separator).
    Pop,
}

/// A compiled body: a flat instruction sequence. The result is whatever remains
/// on the operand stack when the chunk ends.
struct Chunk {
    ops: Vec<Op>,
}

/// Lex, parse, and run source on the VM, returning the value and resulting scope
/// (so the REPL can thread bindings) — the VM analogue of `eval::eval_source`.
pub fn run_source(src: &str, env: &Env) -> anyhow::Result<(Value, Env)> {
    let stmts = crate::parser::parse(crate::lexer::lex(src)?)?;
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
                    Flow::Value(value) => current.set(name.clone(), value),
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

/// Compile a single expression to a chunk and execute it.
fn run_expr(expr: &Expr, env: &Env) -> anyhow::Result<Flow> {
    let mut chunk = Chunk { ops: Vec::new() };
    compile(expr, &mut chunk);
    exec(&chunk.ops, env)
}

// ──────────────────────────────────────────────────────────────────────
// Compiler — Expr → Op sequence
// ──────────────────────────────────────────────────────────────────────

fn compile(expr: &Expr, chunk: &mut Chunk) {
    match expr {
        Expr::Ascribe(value, _) | Expr::Bound(value, _) => compile(value, chunk),
        Expr::Unit => chunk.ops.push(Op::Push(Value::Unit)),
        Expr::Int(n) => chunk.ops.push(Op::Push(Value::Int(*n))),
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

fn patch(chunk: &mut Chunk, at: usize, target: usize) {
    match &mut chunk.ops[at] {
        Op::JumpIfFalse(slot) | Op::Jump(slot) => *slot = target,
        _ => unreachable!("patch target is not a jump"),
    }
}

// ──────────────────────────────────────────────────────────────────────
// Executor — run an Op sequence on an operand stack
// ──────────────────────────────────────────────────────────────────────

/// Run a chunk's ops against `env`. Returns the single remaining stack value, or
/// a `Propagate` if an early-exit unwound out of the chunk. The scope chain is a
/// stack of `Env`s; `base` is the chunk's entry scope.
fn exec(ops: &[Op], base: &Env) -> anyhow::Result<Flow> {
    // Push a `Flow`'s value onto the given stack, or unwind the whole chunk on
    // an early-exit. (`stack` is threaded in for macro hygiene.)
    macro_rules! push_flow {
        ($stack:ident, $flow:expr) => {
            match $flow? {
                Flow::Value(value) => $stack.push(value),
                propagate @ Flow::Propagate(_) => return Ok(propagate),
            }
        };
    }
    let mut stack: Vec<Value> = Vec::new();
    // Scope stack: index 0 is the entry scope; PushScope/PopScope add and remove.
    let mut scopes: Vec<Env> = vec![base.clone()];
    let mut ip = 0;
    while ip < ops.len() {
        let env = scopes.last().expect("scope underflow");
        match &ops[ip] {
            Op::Push(value) => stack.push(value.clone()),
            Op::Sum(tags) => stack.push(make_sum(tags, env)),
            Op::LoadVar(name) => stack.push(load_var(name, env)?),
            Op::LoadTag(name) => stack.push(load_tag(name, env)?),
            Op::Closure(arms) => stack.push(make_closure(arms, env)?),
            Op::Neg => {
                let value = stack.pop().expect("neg underflow");
                stack.push(neg(value)?);
            }
            Op::Bin(op) => {
                let rhs = stack.pop().expect("bin rhs underflow");
                let lhs = stack.pop().expect("bin lhs underflow");
                stack.push(eval::eval_bin(*op, lhs, rhs)?);
            }
            Op::Record(labels) => {
                let mut members = Vec::with_capacity(labels.len());
                for label in labels.iter().rev() {
                    members.push((label.clone(), stack.pop().expect("record underflow")));
                }
                members.reverse();
                stack.push(Value::Record(members));
            }
            Op::List(n) => {
                let mut items = Vec::with_capacity(*n);
                for _ in 0..*n {
                    items.push(stack.pop().expect("list underflow"));
                }
                items.reverse();
                stack.push(Value::List(Rc::new(items)));
            }
            Op::Call => {
                let arg = stack.pop().expect("call arg underflow");
                let callee = stack.pop().expect("call callee underflow");
                push_flow!(stack, vm_apply(callee, arg));
            }
            Op::Dot(rhs) => {
                let receiver = stack.pop().expect("dot underflow");
                push_flow!(stack, vm_dot(receiver, rhs, env));
            }
            Op::DotCall(name) => {
                let arg = stack.pop().expect("dotcall arg underflow");
                let receiver = stack.pop().expect("dotcall recv underflow");
                push_flow!(stack, vm_dot_call(receiver, name, arg, env));
            }
            Op::Bind(name) => {
                let value = stack.pop().expect("bind underflow");
                env.set(name.clone(), value);
            }
            Op::PushChild => scopes.push(env.child()),
            Op::ForkScope(name) => {
                // Fork in place: replace the current scope with a child so a
                // rebind shadows for later statements while earlier closures
                // keep the old value. No-op until the name is actually a local.
                if env.has_local(name) {
                    let forked = env.child();
                    *scopes.last_mut().expect("scope underflow") = forked;
                }
            }
            Op::PopScope => {
                scopes.pop();
            }
            Op::Try => {
                let value = stack.pop().expect("try underflow");
                push_flow!(stack, eval::eval_try(value, env));
            }
            Op::Ret => {
                let value = stack.pop().expect("ret underflow");
                return Ok(Flow::Propagate(value));
            }
            Op::IsPattern(param) => {
                let scrutinee = stack.pop().expect("is underflow");
                let matched = eval::bind_param_public(param, &scrutinee, env);
                stack.push(eval::boolean(matched));
            }
            Op::JumpIfFalse(target) => {
                let cond = stack.pop().expect("jump cond underflow");
                if !is_true(&cond)? {
                    ip = *target;
                    continue;
                }
            }
            Op::Jump(target) => {
                ip = *target;
                continue;
            }
            Op::Pop => {
                stack.pop();
            }
        }
        ip += 1;
    }
    Ok(Flow::Value(stack.pop().unwrap_or(Value::Unit)))
}

// ── op helpers (reuse eval.rs semantics where env-coupled) ────────────

fn load_var(name: &str, env: &Env) -> anyhow::Result<Value> {
    eval::resolve_name(name, env)
}

fn load_tag(name: &str, env: &Env) -> anyhow::Result<Value> {
    eval::resolve_name(name, env)
}

fn make_sum(tags: &[String], env: &Env) -> Value {
    if let Some(tail) = tags.last() {
        env.register_tail(tail);
    }
    Value::Sum(tags.to_vec())
}

fn make_closure(arms: &Rc<Vec<Arm>>, env: &Env) -> anyhow::Result<Value> {
    let closure_env = if arms.iter().any(|arm| arm.captures.is_some()) {
        let names: Vec<String> = arms
            .iter()
            .filter_map(|arm| arm.captures.as_ref())
            .flatten()
            .cloned()
            .collect();
        env.restricted(&names)?
    } else {
        env.clone()
    };
    Ok(Value::Closure(Rc::clone(arms), closure_env))
}

/// The VM's function-call boundary. A closure runs its matched arm's body *on
/// the VM* (compile + `exec`), so recursion and nested calls stay in bytecode
/// rather than dropping back to the tree-walker. Natives and constructors are
/// applied directly. An early-exit from the body becomes this call's value.
fn vm_apply(head: Value, arg: Value) -> anyhow::Result<Flow> {
    match head {
        Value::Native(_, func) => Ok(Flow::Value(func(arg)?)),
        Value::Ctor(tag) => Ok(Flow::Value(Value::Tagged(tag, Box::new(arg)))),
        Value::Closure(arms, captured) => {
            for arm in arms.iter() {
                let Some(scope) = eval::bind_arm(arm, &arg, &captured) else {
                    continue;
                };
                let _frame = scope.enter_call()?;
                return Ok(Flow::Value(match run_expr(&arm.body, &scope)? {
                    Flow::Value(value) | Flow::Propagate(value) => value,
                }));
            }
            anyhow::bail!("no matching case for argument {arg}")
        }
        other => anyhow::bail!("cannot call {other} — not a function"),
    }
}

/// `recv . rhs` on the VM: positional/labeled projection and module-child
/// resolution as in the tree-walker, but reverse-apply (`rhs(recv)`) routes
/// through `vm_apply` so the applied function's body also runs on the VM.
fn vm_dot(receiver: Value, rhs: &Expr, env: &Env) -> anyhow::Result<Flow> {
    if let Expr::Int(index) = rhs
        && let Value::Record(members) = &receiver
    {
        let value = usize::try_from(*index)
            .ok()
            .and_then(|idx| members.get(idx))
            .map(|(_, value)| value.clone())
            .ok_or_else(|| anyhow::anyhow!("record has no member at index {index}"))?;
        return Ok(Flow::Value(value));
    }
    if let Expr::Var(label) | Expr::Tag(label) = rhs {
        match &receiver {
            Value::Record(members) => {
                let value = members
                    .iter()
                    .find(|(name, _)| name.as_deref() == Some(label))
                    .map(|(_, value)| value.clone())
                    .ok_or_else(|| anyhow::anyhow!("record has no field {label}"))?;
                return Ok(Flow::Value(value));
            }
            Value::Dir(path) => {
                let value = eval::resolve_child(path, label, env, true)?
                    .ok_or_else(|| anyhow::anyhow!("no module {label} in {}", path.display()))?;
                return Ok(Flow::Value(value));
            }
            Value::Unit => anyhow::bail!(
                "cannot read field {label} of () — a module with no trailing expression is Unit; add an export line"
            ),
            _ => {}
        }
    }
    let callee = match run_expr(rhs, env)? {
        Flow::Value(value) => value,
        propagate @ Flow::Propagate(_) => return Ok(propagate),
    };
    vm_apply(callee, receiver)
}

/// `recv.member(arg)` on the VM: module member / record field / UFCS dispatch,
/// applying via `vm_apply`.
fn vm_dot_call(receiver: Value, member: &str, arg: Value, env: &Env) -> anyhow::Result<Flow> {
    match &receiver {
        Value::Dir(path) => {
            let callee = eval::resolve_child(path, member, env, true)?
                .ok_or_else(|| anyhow::anyhow!("no module {member} in {}", path.display()))?;
            vm_apply(callee, arg)
        }
        Value::Record(_) => {
            let projected = eval::project_member(&receiver, member)
                .ok_or_else(|| anyhow::anyhow!("record has no field {member}"))?;
            vm_apply(projected, arg)
        }
        _ => {
            let callee = eval::resolve_name(member, env)?;
            vm_apply(callee, eval::prepend_arg(receiver, arg))
        }
    }
}

fn neg(value: Value) -> anyhow::Result<Value> {
    match value {
        Value::Int(n) => {
            Ok(Value::Int(n.checked_neg().ok_or_else(|| {
                anyhow::anyhow!("integer overflow in negation")
            })?))
        }
        other => anyhow::bail!("cannot negate {other} — not an Int"),
    }
}

fn is_true(value: &Value) -> anyhow::Result<bool> {
    match value {
        Value::Tagged(tag, _) | Value::Ctor(tag) if tag == "True" => Ok(true),
        Value::Tagged(tag, _) | Value::Ctor(tag) if tag == "False" => Ok(false),
        other => anyhow::bail!("`if` condition must be a Bool, found {other}"),
    }
}
