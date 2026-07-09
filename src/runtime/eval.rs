//! Tree-walking evaluator: the `eval` recursion, application/dispatch, binary
//! ops, `.`-elimination, `try`, and trait-dictionary threading. The environment
//! it runs against lives in `crate::runtime::env`; the values it produces in
//! `crate::runtime::value`.

use std::rc::Rc;

use anyhow::Context as _;

use crate::front::ast::Arm;
use crate::front::ast::BinOp;
use crate::front::ast::Expr;
// The env and value layers live in sibling modules; re-export the surface so
// existing `eval::Env` / `eval::Value` / … paths keep resolving unchanged.
pub use crate::runtime::env::Env;
pub(crate) use crate::runtime::env::resolve_child;
pub use crate::runtime::value::NativeFn;
pub use crate::runtime::value::Value;
pub(crate) use crate::runtime::value::boolean;
use crate::runtime::value::is_opaque;
pub(crate) use crate::runtime::value::value_eq;

/// The result of evaluating an expression: an ordinary value, or an in-flight
/// early-exit (`ret` / a `try` on a sum's tail variant) carrying the value to
/// return from the enclosing function. Control flow rides this channel — never
/// the error channel — so a real `Err` stays a real error and propagation can't
/// be confused with (or corrupted by) failure handling.
pub(crate) enum Flow {
    Value(Value),
    Propagate(Value),
}

/// Evaluate `expr`, short-circuiting the enclosing function on an early-exit:
/// in *value position* a `Flow::Propagate` is re-raised up the call stack until
/// `apply` (the function-call boundary) turns it into the call's result. Like
/// `?` for `Flow`, but propagating the variant rather than an error.
macro_rules! value {
    ($expr:expr) => {
        match $expr? {
            Flow::Value(value) => value,
            propagate @ Flow::Propagate(_) => return Ok(propagate),
        }
    };
}

/// Evaluate statements, threading a scope that grows by one frame per binding.
/// Each `Bind` pushes a fresh frame: the binding's own name is visible while
/// evaluating its value (so a function can recurse), but a *later* rebinding of
/// the same name pushes a new frame that earlier closures never see — closures
/// capture by value. Returns the final value and the resulting scope (the REPL
/// and prelude thread this across calls so their bindings persist).
pub(crate) fn eval_program(stmts: &[Expr], env: &Env) -> anyhow::Result<(Value, Env)> {
    let (flow, scope) = eval_program_flow(stmts, env, true)?;
    let value = match flow {
        Flow::Value(value) | Flow::Propagate(value) => value,
    };
    Ok((value, scope))
}

/// As `eval_program`, but surfaces an in-flight early-exit (`ret` / a tail-
/// variant `try`) as `Flow::Propagate` so it can keep unwinding to the enclosing
/// function. A statement-level early-exit stops evaluating the rest of the block.
/// Trait impls register only at `top_level` — the checker rejects nested ones,
/// so the runtime must not honor them either (both backends agree).
fn eval_program_flow(stmts: &[Expr], env: &Env, top_level: bool) -> anyhow::Result<(Flow, Env)> {
    let mut current = env.clone();
    let mut last = Value::Unit;
    for stmt in stmts {
        match stmt {
            Expr::Bind(name, _annotation, value_expr) => {
                // Rebinding a name forks a frame so earlier closures keep the old
                // value (capture-by-value); set before eval so recursion resolves.
                if current.has_local(name) {
                    current = current.child();
                }
                match eval(value_expr, &current)? {
                    Flow::Value(value) => {
                        if top_level {
                            register_impl(value_expr, &value, &current);
                        }
                        current.set(name.clone(), value);
                    }
                    propagate @ Flow::Propagate(_) => return Ok((propagate, current)),
                }
                last = Value::Unit;
            }
            other => match eval(other, &current)? {
                Flow::Value(value) => last = value,
                propagate @ Flow::Propagate(_) => return Ok((propagate, current)),
            },
        }
    }
    Ok((Flow::Value(last), current))
}

/// Lex, parse, and evaluate source in `env`, returning the value and the
/// resulting scope (so callers that persist bindings can keep threading it).
pub fn eval_source(src: &str, env: &Env) -> anyhow::Result<(Value, Env)> {
    let toks = crate::front::lexer::lex(src)?;
    let stmts = crate::front::parser::parse(toks)?;
    eval_program(&stmts, env)
}

fn eval(expr: &Expr, env: &Env) -> anyhow::Result<Flow> {
    let value = match expr {
        // Type ascription and trait bounds are checker-only — the runtime
        // evaluates the inner value.
        Expr::Ascribe(value, _) => return eval(value, env),
        // A constrained function — wrap its closure with the bounds so a call
        // can resolve and thread the trait dictionaries. A non-closure inner
        // (unusual) just evaluates transparently.
        Expr::Bound(value, bounds) => match value!(eval(value, env)) {
            Value::Closure(arm, captured) => Value::Bounded(arm, captured, Rc::new(bounds.clone())),
            other => other,
        },
        Expr::Unit => Value::Unit,
        Expr::Int(value) => Value::Int(*value),
        Expr::Float(value) => Value::Float(*value),
        Expr::Str(value) => Value::Str(value.clone()),
        // Scope chain first, then the project root tree (ambient module names).
        Expr::Var(name) => match env.get(name) {
            Some(value) => value,
            None => env
                .resolve_ambient(name)?
                .ok_or_else(|| anyhow::anyhow!("unbound variable {name}"))?,
        },
        // A PascalCase name resolves to a binding, then an ambient module, else
        // stands for its own bare constructor.
        Expr::Tag(name) => match env.get(name) {
            Some(value) => value,
            None => env
                .resolve_ambient(name)?
                .unwrap_or_else(|| Value::Ctor(name.clone())),
        },
        Expr::Bin(op, lhs, rhs) => {
            let lhs = value!(eval(lhs, env));
            let rhs = value!(eval(rhs, env));
            eval_bin(*op, lhs, rhs)?
        }
        Expr::Record(fields) => {
            // A *type* record — every field is an unlabeled `name: T` member
            // (`Field{label: None, value: Ascribe(Var, _)}`, the parser's shape
            // for a `:` field) — evaluates to a type-value carrying the raw AST,
            // WITHOUT evaluating the members (their `name`s are labels, not values
            // to read). A *value* record (`=` fields) takes the normal path. The
            // discrimination is purely structural, matching the checker's
            // `register_type_binding` guard — no name resolution. (Full-B: a type
            // expression is a value; see DECISIONS.md D5.)
            let is_type_record = fields.iter().all(|field| {
                field.label.is_none()
                    && matches!(&field.value, Expr::Ascribe(inner, _) if matches!(inner.as_ref(), Expr::Var(_)))
            });
            if is_type_record {
                Value::Type(Box::new(expr.clone()))
            } else {
                let mut members = Vec::with_capacity(fields.len());
                for field in fields {
                    members.push((field.label.clone(), value!(eval(&field.value, env))));
                }
                Value::Record(members)
            }
        }
        Expr::Sum(variants) => {
            // A sum former evaluates to a type-value (full-B) and no longer injects
            // constructor names (A3 dies) — a value of a variant is the labeled-
            // value literal `(ok = 5)`, constructed directly; a callable injection
            // is an ordinary function you write. (D6/D7.) The tail is still
            // registered so `try` keeps working until `.arm?` replaces it (C3);
            // `tail_tags` dies then.
            let tags: Vec<String> = variants.iter().map(|v| v.tag.clone()).collect();
            if let Some(tail) = tags.last() {
                env.register_tail(tail);
            }
            Value::Sum(tags)
        }
        Expr::List(items) => {
            let mut values = Vec::with_capacity(items.len());
            for item in items {
                values.push(value!(eval(item, env)));
            }
            Value::List(Rc::new(values))
        }
        Expr::Neg(inner) => match value!(eval(inner, env)) {
            Value::Int(value) => Value::Int(
                value
                    .checked_neg()
                    .context("integer overflow in negation")?,
            ),
            Value::Float(value) => Value::Float(-value),
            other => anyhow::bail!("cannot negate {other} — not a number"),
        },
        Expr::Lambda(arm) => {
            // An explicit capture group restricts the closure to exactly the
            // listed names (resolved now, by value) plus the root scope, so a
            // reference to any other local is unbound — the group's completeness
            // is self-enforcing. Without a group, capture stays implicit (the
            // whole enclosing env).
            let closure_env = match &arm.captures {
                Some(names) => env.restricted(names)?,
                None => env.clone(),
            };
            Value::Closure(Rc::new(arm.clone()), closure_env)
        }
        Expr::Apply(head, arg) => {
            let head = value!(eval(head, env));
            let arg = value!(eval(arg, env));
            return apply(head, arg);
        }
        Expr::Dot(recv, rhs) => {
            let receiver = value!(eval(recv, env));
            return dot_value(receiver, rhs, env);
        }
        Expr::Try(inner) => {
            let value = value!(eval(inner, env));
            return eval_try(value, env);
        }
        // A bind in expression position (rare); statement-level binds are
        // handled by eval_program, which threads capture-by-value frames.
        Expr::Bind(name, _annotation, value) => {
            let value = value!(eval(value, env));
            env.set(name.clone(), value);
            Value::Unit
        }
        // A block is its own scope; its bindings don't escape, so discard the
        // returned env and keep only the value (or propagate an early-exit).
        Expr::Block(stmts) => {
            return eval_program_flow(stmts, &env.child(), false).map(|(flow, _)| flow);
        }
    };
    Ok(Flow::Value(value))
}

pub(crate) fn eval_bin(op: BinOp, lhs: Value, rhs: Value) -> anyhow::Result<Value> {
    // `==` is structural over every value kind — but a function has no
    // observable structure, so equality is undefined on it rather than silently
    // false (which would break reflexivity, `f == f`).
    if matches!(op, BinOp::Eq) {
        anyhow::ensure!(
            !is_opaque(&lhs) && !is_opaque(&rhs),
            "cannot compare functions — equality is undefined on {lhs} and {rhs}"
        );
        return Ok(boolean(value_eq(&lhs, &rhs)));
    }
    // `+` concatenates strings and lists.
    if matches!(op, BinOp::Add) {
        match (&lhs, &rhs) {
            (Value::Str(left), Value::Str(right)) => {
                return Ok(Value::Str(format!("{left}{right}")));
            }
            (Value::List(left), Value::List(right)) => {
                let mut joined = (**left).clone();
                joined.extend((**right).iter().cloned());
                return Ok(Value::List(Rc::new(joined)));
            }
            _ => {}
        }
    }

    // Float arithmetic, when both operands are floats. No checked overflow —
    // IEEE floats saturate to infinity rather than wrap, so there is nothing to
    // guard; division/modulo by zero yield inf/NaN, matching float semantics.
    if let (Value::Float(left), Value::Float(right)) = (&lhs, &rhs) {
        let (left, right) = (*left, *right);
        return Ok(match op {
            BinOp::Add => Value::Float(left + right),
            BinOp::Sub => Value::Float(left - right),
            BinOp::Mul => Value::Float(left * right),
            BinOp::Div => Value::Float(left / right),
            BinOp::Mod => Value::Float(left % right),
            BinOp::Pow => Value::Float(left.powf(right)),
            BinOp::Lt => boolean(left < right),
            BinOp::Gt => boolean(left > right),
            BinOp::Eq => unreachable!("handled above"),
        });
    }

    let (Value::Int(left), Value::Int(right)) = (&lhs, &rhs) else {
        match op {
            BinOp::Add => anyhow::bail!(
                "cannot + {lhs} and {rhs} — operands must be two Ints, two Floats, two Strs, or two Lists"
            ),
            BinOp::Lt | BinOp::Gt => {
                anyhow::bail!("cannot compare {lhs} and {rhs} — both must be Int or Float")
            }
            _ => {
                anyhow::bail!("cannot do arithmetic on {lhs} and {rhs} — both must be Int or Float")
            }
        }
    };
    let (left, right) = (*left, *right);
    Ok(match op {
        BinOp::Add => Value::Int(left.checked_add(right).context("integer overflow in +")?),
        BinOp::Sub => Value::Int(left.checked_sub(right).context("integer overflow in -")?),
        BinOp::Mul => Value::Int(left.checked_mul(right).context("integer overflow in *")?),
        BinOp::Div => {
            anyhow::ensure!(right != 0, "division by zero");
            Value::Int(left.checked_div(right).context("integer overflow in /")?)
        }
        BinOp::Mod => {
            anyhow::ensure!(right != 0, "modulo by zero");
            Value::Int(left.rem_euclid(right))
        }
        BinOp::Pow => {
            anyhow::ensure!(right >= 0, "negative exponent {right}");
            let exp = u32::try_from(right).context("exponent too large")?;
            Value::Int(left.checked_pow(exp).context("integer overflow in ^")?)
        }
        BinOp::Lt => boolean(left < right),
        BinOp::Gt => boolean(left > right),
        BinOp::Eq => unreachable!("handled above"),
    })
}

/// Structural equality across value kinds; differing kinds compare unequal.
/// Project a labeled field `name` from a record; `None` if the receiver is not
/// a record or the field is absent.
pub(crate) fn project_member(receiver: &Value, name: &str) -> Option<Value> {
    match receiver {
        Value::Record(members) => members
            .iter()
            .find(|(label, _)| label.as_deref() == Some(name))
            .map(|(_, value)| value.clone()),
        _ => None,
    }
}

/// Project a member's payload type out of a type-record annotation: given the
/// `(x: Int, y: Int)` AST and `"x"`, return the `Int` annotation. A type-record's
/// members are `Ascribe(Var(label), payload)`; match `label` and yield `payload`.
/// Shared with the VM's `.`-projection so both backends agree.
pub(crate) fn project_type_member(annotation: &Expr, name: &str) -> Option<Expr> {
    let Expr::Record(fields) = annotation else {
        return None;
    };
    fields.iter().find_map(|field| match &field.value {
        Expr::Ascribe(inner, payload) if matches!(inner.as_ref(), Expr::Var(label) if label == name) => {
            Some((**payload).clone())
        }
        _ => None,
    })
}

/// `recv . rhs` — universal elimination, never reverse-application (that is
/// `|>`). Project a product member by label (`r.x`) or index (`r.0`), resolve a
/// module child (`dir.child`), or match a sum by applying an inline handler
/// record (`s.(a = …, b = …)`). A `.` that fits none of these is an error — it
/// no longer silently pipes.
fn dot_value(receiver: Value, rhs: &Expr, env: &Env) -> anyhow::Result<Flow> {
    // `record.0` / `record.1` — positional projection by index.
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
    // `sum.(handlers)` — match: apply the handler record to the sum value.
    if matches!(rhs, Expr::Record(_)) {
        return apply(value!(eval(rhs, env)), receiver);
    }
    let (Expr::Var(label) | Expr::Tag(label)) = rhs else {
        anyhow::bail!("`.` expects a field, index, or handler record");
    };
    match &receiver {
        Value::Record(members) => members
            .iter()
            .find(|(name, _)| name.as_deref() == Some(label))
            .map(|(_, value)| Flow::Value(value.clone()))
            .ok_or_else(|| anyhow::anyhow!("record has no field {label}")),
        // `Point.x` — project a member's *type* out of a type-value: the mirror
        // of record projection one height up (`point.x` gives the value, `Point.x`
        // the type). Yields the labeled member's payload annotation as a type-
        // value. (full-B: projection is one operation across values and types.)
        Value::Type(annotation) => project_type_member(annotation, label)
            .map(|ty| Flow::Value(Value::Type(Box::new(ty))))
            .ok_or_else(|| anyhow::anyhow!("type {receiver} has no member {label}")),
        // `dir.child` resolves a `.al` module or nested subdirectory.
        Value::Dir(path) => resolve_child(path, label, env, true)?
            .map(Flow::Value)
            .ok_or_else(|| anyhow::anyhow!("no module {label} in {}", path.display())),
        // Projecting off Unit is the common "bind-only module" mistake.
        Value::Unit => anyhow::bail!(
            "cannot read field {label} of () — a module with no trailing expression is Unit; add an export line"
        ),
        other => {
            anyhow::bail!("cannot project `{label}` from {other} — `.` is not a call; use `|>`")
        }
    }
}

/// Resolve a name like the `Var`/`Tag` eval arms: scope chain, then ambient; a
/// PascalCase name with no binding falls back to a bare constructor. Used by
/// UFCS dispatch and the VM's `Op::Load`.
pub(crate) fn resolve_name(name: &str, env: &Env) -> anyhow::Result<Value> {
    if let Some(value) = env.get(name) {
        return Ok(value);
    }
    if let Some(value) = env.resolve_ambient(name)? {
        return Ok(value);
    }
    if name.starts_with(char::is_uppercase) {
        Ok(Value::Ctor(name.to_string()))
    } else {
        anyhow::bail!("unbound variable {name}")
    }
}

/// `try expr` on a sum value: if it occupies the *tail* variant (the last-
/// declared constructor of its sum), early-exit the enclosing function with the
/// whole value (a `Flow::Propagate`); otherwise unwrap the head payload.
/// Generalizes Err/None propagation to any sum's failure case — structurally,
/// by tail position, not by name.
pub(crate) fn eval_try(value: Value, env: &Env) -> anyhow::Result<Flow> {
    // The variant tag + payload — from a Tagged/Ctor or, under the dissolved
    // construction (D7), a one-field labeled record `(ok = 5)`.
    let (tag, payload) = match &value {
        Value::Tagged(tag, payload) => (tag.clone(), (**payload).clone()),
        Value::Ctor(tag) => (tag.clone(), Value::Unit),
        _ => match single_labeled(&value) {
            Some((label, payload)) => (label.to_string(), payload.clone()),
            None => anyhow::bail!("`try` expects a sum value, found {value}"),
        },
    };
    if env.is_tail(&tag) {
        return Ok(Flow::Propagate(value));
    }
    // Non-tail: unwrap the payload (a nullary variant yields Unit).
    Ok(Flow::Value(payload))
}

/// Apply `head` to `arg`. This is the function-call boundary, so an early-exit
/// unwinding from the body (`Flow::Propagate`) stops here and becomes the
/// call's value — `ret` returns from *this* function, not its caller.
pub(crate) fn apply(head: Value, arg: Value) -> anyhow::Result<Flow> {
    match head {
        Value::Native(_, func) => Ok(Flow::Value(func(arg)?)),
        Value::Ctor(tag) => Ok(Flow::Value(Value::Tagged(tag, Box::new(arg)))),
        Value::Closure(arm, captured) => run_closure(&arm, arg, captured, None),
        Value::Bounded(arm, captured, bounds) => run_closure(&arm, arg, captured, Some(&bounds)),
        // Applying a *record of handlers* to a sum value is a match: project the
        // field named by the value's variant tag and call it with the payload.
        // `(ok = v -> …, err = e -> …)` applied to `ok(5)` runs the `ok` handler
        // on `5`. A `_` field is the fallback when no tag field matches. This is
        // the one elimination rule — no special match construct.
        Value::Record(handlers) => dispatch(&handlers, arg),
        other => anyhow::bail!("cannot call {other} — not a function"),
    }
}

/// Run a closure body with `arg` bound to its parameters, optionally threading
/// trait dictionaries first (for a bounded function). This is a *call boundary*:
/// an early-exit (`Flow::Propagate`) from the body stops here and becomes the
/// call's value — `ret`/`try` return from *this* function, not its caller.
fn run_closure(
    arm: &Arm,
    arg: Value,
    captured: Env,
    bounds: Option<&[(String, String)]>,
) -> anyhow::Result<Flow> {
    Ok(Flow::Value(
        match run_closure_body(arm, arg, captured, bounds)? {
            Flow::Value(value) | Flow::Propagate(value) => value,
        },
    ))
}

/// Bind a closure's params and evaluate its body, returning the raw `Flow` —
/// a `Propagate` is *not* absorbed. `run_closure` wraps this to absorb (a call);
/// `dispatch` uses it directly so a match handler is **propagation-transparent**:
/// a `try`/early-exit inside a match arm unwinds to the enclosing function, just
/// as it does inside an `if` branch (a match is a branch, not a call).
fn run_closure_body(
    arm: &Arm,
    arg: Value,
    captured: Env,
    bounds: Option<&[(String, String)]>,
) -> anyhow::Result<Flow> {
    let Some(scope) = bind_arm(arm, &arg, &captured) else {
        anyhow::bail!("argument {arg} does not match the parameters")
    };
    if let Some(bounds) = bounds {
        thread_dictionaries(arm, bounds, &scope)?;
    }
    let _frame = scope.enter_call()?;
    eval(&arm.body, &scope)
}

/// Dispatch a sum value against a record of handlers (a match). The value's tag
/// selects the handler field; the payload is passed to it. A `_` field handles
/// any tag with no dedicated field. A propagation from the chosen handler flows
/// out as the match's result.
fn dispatch(handlers: &[(Option<String>, Value)], scrutinee: Value) -> anyhow::Result<Flow> {
    let (tag, payload) = match scrutinee {
        Value::Tagged(tag, payload) => (tag, *payload),
        Value::Ctor(tag) => (tag, Value::Unit),
        // A one-field labeled record IS a sum value under the dissolved
        // `(label = value)` construction (D7) — dispatch on its label. A multi-
        // field record has no single variant, so it is not matchable.
        Value::Record(members) => match members.as_slice() {
            [(Some(label), payload)] => (label.clone(), payload.clone()),
            _ => anyhow::bail!(
                "cannot match {} — a match scrutinee must be a single-variant value",
                Value::Record(members)
            ),
        },
        other => anyhow::bail!("cannot match {other} — not a sum value"),
    };
    let field = |name: &str| {
        handlers
            .iter()
            .find(|(label, _)| label.as_deref() == Some(name))
            .map(|(_, handler)| handler.clone())
    };
    match field(&tag).or_else(|| field("_")) {
        // A closure handler runs *transparently* — an early-exit in its body
        // unwinds to the enclosing function (a match arm is a branch, not a
        // call), mirroring an `if` branch. Non-closure handlers (a constructor
        // reused as `_ = err`, a native) apply normally.
        Some(Value::Closure(arm, captured)) => run_closure_body(&arm, payload, captured, None),
        Some(Value::Bounded(arm, captured, bounds)) => {
            run_closure_body(&arm, payload, captured, Some(&bounds))
        }
        Some(handler) => apply(handler, payload),
        None => anyhow::bail!("no handler for variant `{tag}` in this match"),
    }
}

/// Resolve each `(var, trait)` bound to a concrete type — by the runtime kind of
/// an argument whose parameter is annotated with that var — look up the matching
/// dictionary, and bind its fields into the call scope. So a method call in the
/// body (`x.lt(y)`, which UFCS-desugars to `lt(x, y)`) finds `lt` in scope. This
/// is the Wadler-Blott implicit-dictionary pass, applied at the call boundary.
pub(crate) fn thread_dictionaries(
    arm: &Arm,
    bounds: &[(String, String)],
    scope: &Env,
) -> anyhow::Result<()> {
    for (var, trait_name) in bounds {
        // Find a parameter annotated with this type variable, and the runtime
        // kind of the value bound to it — that concrete type selects the impl.
        let type_name = arm
            .params
            .iter()
            .find(|param| matches!(param.ann.as_deref(), Some(Expr::Tag(name)) if name == var))
            .and_then(|param| scope.get(&param.bind))
            .map(|value| value_kind(&value));
        let Some(type_name) = type_name else {
            continue; // unresolved here — a caller deeper in may pin it
        };
        let Some(dict) = scope.dict(trait_name, &type_name) else {
            anyhow::bail!(
                "no impl `{trait_name}({type_name})` in scope for bound `{var}: {trait_name}`"
            );
        };
        // Thread the dictionary's methods into the call scope.
        if let Value::Record(members) = dict {
            for (label, value) in members {
                if let Some(label) = label {
                    scope.set(label, value);
                }
            }
        }
    }
    Ok(())
}

/// The concrete type name of a value, for impl selection — mirrors `kind` for
/// primitives and reports a tagged value's sum is unknown here, so we use the
/// primitive/structural name.
fn value_kind(value: &Value) -> String {
    // A one-field labeled record is a sum value (`(ok = 5)`), so its kind is its
    // label — the sum-dissolve makes `(true = ())` etc. report `true`, keeping
    // trait dispatch (e.g. `Ord(Bool)`) resolving by variant. (D7.)
    if let Some((label, _)) = single_labeled(value) {
        return label.to_string();
    }
    match value {
        Value::Int(_) => "Int",
        Value::Float(_) => "Float",
        Value::Str(_) => "Str",
        Value::Unit => "Unit",
        Value::List(_) => "List",
        Value::Map(_) => "Map",
        Value::Record(_) => "Record",
        Value::Closure(..) | Value::Bounded(..) | Value::Native(..) => "Fn",
        Value::Ctor(tag) | Value::Tagged(tag, _) => tag,
        Value::Sum(_) | Value::Type(_) => "Type",
        Value::Dir(_) => "Module",
    }
    .to_string()
}

/// If `value` is a one-field record with a labeled member (`(ok = 5)`), return
/// `(label, payload)` — the sum value's variant tag and payload under the
/// dissolved `(label = value)` construction (D7). `None` otherwise.
pub(crate) fn single_labeled(value: &Value) -> Option<(&str, &Value)> {
    match value {
        Value::Record(members) => match members.as_slice() {
            [(Some(label), payload)] => Some((label, payload)),
            _ => None,
        },
        _ => None,
    }
}

/// Register a top-level impl: if `expr` is `record: Trait(Type)`, store the
/// evaluated dictionary `value` under `(Trait, Type)`. The dictionary is keyed
/// by the runtime kind a bounded call will compute for its arguments.
pub(crate) fn register_impl(expr: &Expr, value: &Value, env: &Env) {
    let Expr::Ascribe(_, ty) = expr else {
        return;
    };
    let Expr::Apply(head, arg) = ty.as_ref() else {
        return;
    };
    let (Expr::Tag(trait_name), Expr::Tag(type_name)) = (head.as_ref(), arg.as_ref()) else {
        return;
    };
    if matches!(value, Value::Record(_)) {
        env.register_dict(trait_name.clone(), type_name.clone(), value.clone());
    }
}

/// Binds an arm's parameters against `arg`, returning the call scope.
///
/// One parameter binds the whole argument; several (`(a, b) -> …`) destructure a
/// product positionally — one parameter per member. Returns None only on an
/// arity mismatch against a product (the sole structural failure); parameters
/// themselves always bind (al is dynamically typed — annotations don't gate).
pub(crate) fn bind_arm(arm: &Arm, arg: &Value, captured: &Env) -> Option<Env> {
    let scope = captured.child();
    match arm.params.as_slice() {
        // `() -> body` — nullary: accepts and ignores its argument.
        [] => {}
        [param] => scope.set(param.bind.clone(), arg.clone()),
        params => {
            let Value::Record(members) = arg else {
                return None;
            };
            if members.len() != params.len() {
                return None;
            }
            for (param, (_, value)) in params.iter().zip(members.iter()) {
                scope.set(param.bind.clone(), value.clone());
            }
        }
    }
    Some(scope)
}
