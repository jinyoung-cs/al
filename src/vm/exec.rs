//! The executor — run a compiled `Op` sequence on an operand stack. The scope
//! chain is a stack of `Env`s; the only Rust recursion is at a call boundary
//! (`vm_apply`), which is depth-guarded and where an early-exit (`Flow::Propagate`)
//! is absorbed into the call's result. Env-coupled semantics (binary ops, name
//! resolution, `try`, pattern binding) reuse `eval.rs` so both backends agree.

use std::rc::Rc;

use crate::ast::Arm;
use crate::ast::Expr;
use crate::eval;
use crate::eval::Env;
use crate::eval::Flow;
use crate::eval::Value;
use crate::vm::op::Op;
use crate::vm::run_expr;

/// Run a chunk's ops against `base`. Returns the single remaining stack value,
/// or a `Propagate` if an early-exit unwound out of the chunk.
pub(super) fn exec(ops: &[Op], base: &Env) -> anyhow::Result<Flow> {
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
    // Scope stack: index 0 is the entry scope; PushChild/PopScope add and remove.
    let mut scopes: Vec<Env> = vec![base.clone()];
    let mut ip = 0;
    while ip < ops.len() {
        let env = scopes.last().expect("scope underflow");
        match &ops[ip] {
            Op::Push(value) => stack.push(value.clone()),
            Op::Sum(tags) => stack.push(make_sum(tags, env)),
            Op::LoadVar(name) | Op::LoadTag(name) => stack.push(eval::resolve_name(name, env)?),
            Op::Closure(arms) => stack.push(make_closure(arms, env)?),
            Op::Bound(bounds) => {
                let closure = stack.pop().expect("bound underflow");
                stack.push(match closure {
                    Value::Closure(arms, captured) => {
                        Value::Bounded(arms, captured, Rc::new(bounds.clone()))
                    }
                    other => other,
                });
            }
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
/// the VM* (compile + `exec` via `run_expr`), so recursion and nested calls stay
/// in bytecode rather than dropping back to the tree-walker. Natives and
/// constructors apply directly. An early-exit from the body becomes the call's
/// value.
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
        Value::Bounded(arms, captured, bounds) => {
            for arm in arms.iter() {
                let Some(scope) = eval::bind_arm(arm, &arg, &captured) else {
                    continue;
                };
                // Resolve and thread the trait dictionaries into the call scope,
                // then run the body on the VM like any other closure.
                eval::thread_dictionaries(arm, &bounds, &scope)?;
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
