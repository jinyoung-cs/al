//! The executor — run a compiled `Op` sequence on an operand stack. The scope
//! chain is a stack of `Env`s; the only Rust recursion is at a call boundary
//! (`vm_apply`), which is depth-guarded and where an early-exit (`Flow::Propagate`)
//! is absorbed into the call's result. Env-coupled semantics (binary ops, name
//! resolution, `.arm?`, pattern binding) reuse `eval.rs` so both backends agree.

use std::rc::Rc;

use crate::front::ast::Arm;
use crate::front::ast::Expr;
use crate::runtime::eval;
use crate::runtime::eval::Env;
use crate::runtime::eval::Flow;
use crate::runtime::eval::Value;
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
            Op::Sum(tags) => stack.push(Value::Sum(tags.clone())),
            Op::Load(name) => stack.push(eval::resolve_name(name, env)?),
            Op::Closure(arm) => {
                let closure_env = match &arm.captures {
                    Some(names) => env.restricted(names)?,
                    None => env.clone(),
                };
                stack.push(Value::Closure(Rc::clone(arm), closure_env));
            }
            Op::Bound(bounds) => {
                let closure = stack.pop().expect("bound underflow");
                stack.push(match closure {
                    Value::Closure(arm, captured) => {
                        Value::Bounded(arm, captured, Rc::new(bounds.clone()))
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
            Op::ArmProp(arm) => {
                let value = stack.pop().expect("arm? underflow");
                push_flow!(stack, eval::eval_arm_prop(value, arm));
            }
            Op::Pop => {
                stack.pop();
            }
        }
        ip += 1;
    }
    Ok(Flow::Value(stack.pop().unwrap_or(Value::Unit)))
}

/// The VM's function-call boundary. A closure runs its body *on the VM* (via
/// `run_expr`), so recursion and nested calls stay in bytecode rather than
/// dropping back to the tree-walker; natives apply directly. An early-exit from
/// the body becomes the call's value.
fn vm_apply(head: Value, arg: Value) -> anyhow::Result<Flow> {
    match head {
        Value::Native(_, func) => Ok(Flow::Value(func(arg)?)),
        Value::Closure(arm, captured) => run_vm_closure(&arm, arg, &captured, None),
        Value::Bounded(arm, captured, bounds) => {
            run_vm_closure(&arm, arg, &captured, Some(&bounds))
        }
        // record-as-match; delegated to eval::apply
        Value::Record(_) => eval::apply(head, arg),
        other => anyhow::bail!("cannot call {other} — not a function"),
    }
}

/// Run a closure body on the VM (so recursion stays in bytecode), optionally
/// threading trait dictionaries first for a bounded function.
fn run_vm_closure(
    arm: &Arm,
    arg: Value,
    captured: &Env,
    bounds: Option<&[(String, String)]>,
) -> anyhow::Result<Flow> {
    let Some(scope) = eval::bind_arm(arm, &arg, captured) else {
        anyhow::bail!("argument {arg} does not match the parameters")
    };
    if let Some(bounds) = bounds {
        eval::thread_dictionaries(arm, bounds, &scope)?;
    }
    let _frame = scope.enter_call()?;
    Ok(Flow::Value(match run_expr(&arm.body, &scope)? {
        Flow::Value(value) | Flow::Propagate(value) => value,
    }))
}

/// `recv . rhs` on the VM: positional/labeled projection, module-child
/// resolution, and type-member projection, as in the tree-walker. Projection
/// only — match is `|>` (a handler record is a function applied to the sum).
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
    let (Expr::Var(label) | Expr::Tag(label)) = rhs else {
        anyhow::bail!("`.` expects a field or index — match is `|>`, not `.`");
    };
    match &receiver {
        Value::Record(members) => members
            .iter()
            .find(|(name, _)| name.as_deref() == Some(label))
            .map(|(_, value)| Flow::Value(value.clone()))
            .ok_or_else(|| anyhow::anyhow!("record has no field {label}")),
        // `Point.x` — project a member's type out of a type-value (mirror of
        // record projection one height up); delegates to the shared eval helper.
        Value::Type(annotation) => eval::project_type_member(annotation, label)
            .map(|ty| Flow::Value(Value::Type(Box::new(ty))))
            .ok_or_else(|| anyhow::anyhow!("type {receiver} has no member {label}")),
        Value::Dir(path) => eval::resolve_child(path, label, env, true)?
            .map(Flow::Value)
            .ok_or_else(|| anyhow::anyhow!("no module {label} in {}", path.display())),
        Value::Unit => anyhow::bail!(
            "cannot read field {label} of () — a module with no trailing expression is Unit; add an export line"
        ),
        other => {
            anyhow::bail!("cannot project `{label}` from {other} — `.` is not a call; use `|>`")
        }
    }
}

/// `recv.member(arg)` on the VM — `.member` projects (a module child or record
/// field), then the projected function is applied to `arg`. A non-projectable
/// receiver is an error (reverse application is `|>`, not `.`).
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
        // `Point.x(arg)` — project the member's *type* then apply, mirroring the
        // tree-walker's two-step `Apply(Dot(..), arg)` so the failure surfaces at
        // the call step, not projection (both backends agree).
        Value::Type(annotation) => {
            let projected = eval::project_type_member(annotation, member)
                .map(|ty| Value::Type(Box::new(ty)))
                .ok_or_else(|| anyhow::anyhow!("type {receiver} has no member {member}"))?;
            vm_apply(projected, arg)
        }
        other => {
            anyhow::bail!("cannot project `{member}` from {other} — `.` is not a call; use `|>`")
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
        Value::Float(n) => Ok(Value::Float(-n)),
        other => anyhow::bail!("cannot negate {other} — not a number"),
    }
}
