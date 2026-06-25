//! Native functions seeded into the root scope. Each is unary; multi-argument
//! builtins take a record/list and destructure it.

use std::rc::Rc;

use crate::eval::Env;
use crate::eval::NativeFn;
use crate::eval::Value;

/// Install every builtin into `env`.
pub fn install(env: &Env) {
    let natives: &[(&'static str, NativeFn)] = &[
        ("len", len),
        ("first", first),
        ("rest", rest),
        ("prepend", prepend),
        ("empty", empty),
        ("print", print),
        ("show", show),
        ("chars", chars),
        ("join", join),
        ("read", read_int),
        ("kind", kind),
    ];
    for (name, func) in natives {
        env.set((*name).to_string(), Value::Native(name, *func));
    }
}

fn as_list(value: &Value) -> anyhow::Result<&Rc<Vec<Value>>> {
    match value {
        Value::List(items) => Ok(items),
        other => anyhow::bail!("expected a list, found {other}"),
    }
}

fn len(arg: Value) -> anyhow::Result<Value> {
    Ok(Value::Int(as_list(&arg)?.len() as i64))
}

fn empty(arg: Value) -> anyhow::Result<Value> {
    Ok(boolean(as_list(&arg)?.is_empty()))
}

fn first(arg: Value) -> anyhow::Result<Value> {
    let items = as_list(&arg)?;
    items
        .first()
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("first of empty list"))
}

fn rest(arg: Value) -> anyhow::Result<Value> {
    let items = as_list(&arg)?;
    anyhow::ensure!(!items.is_empty(), "rest of empty list");
    Ok(Value::List(Rc::new(items[1..].to_vec())))
}

/// `prepend(x, xs)` — a new list with `x` added to the front of `xs`.
fn prepend(arg: Value) -> anyhow::Result<Value> {
    let Value::Record(members) = &arg else {
        anyhow::bail!("prepend expects (element, list), found {arg}");
    };
    let [(_, element), (_, list)] = members.as_slice() else {
        anyhow::bail!("prepend expects exactly two arguments");
    };
    let mut out = Vec::with_capacity(as_list(list)?.len() + 1);
    out.push(element.clone());
    out.extend(as_list(list)?.iter().cloned());
    Ok(Value::List(Rc::new(out)))
}

/// Print a value for human consumption: a string is emitted raw (no quotes);
/// every other value uses its Display form.
fn print(arg: Value) -> anyhow::Result<Value> {
    match &arg {
        Value::Str(text) => println!("{text}"),
        other => println!("{other}"),
    }
    Ok(Value::Unit)
}

/// Render a value to its `Str` form. A string renders to itself (no quotes),
/// matching `print`; structured values use Display.
fn show(arg: Value) -> anyhow::Result<Value> {
    match arg {
        Value::Str(text) => Ok(Value::Str(text)),
        other => Ok(Value::Str(format!("{other}"))),
    }
}

/// Split a string into a list of single-character strings.
fn chars(arg: Value) -> anyhow::Result<Value> {
    let Value::Str(text) = &arg else {
        anyhow::bail!("chars expects a string, found {arg}");
    };
    let out = text.chars().map(|ch| Value::Str(ch.to_string())).collect();
    Ok(Value::List(Rc::new(out)))
}

/// Concatenate a list of strings into one.
fn join(arg: Value) -> anyhow::Result<Value> {
    let items = as_list(&arg)?;
    let mut out = String::new();
    for item in items.iter() {
        let Value::Str(part) = item else {
            anyhow::bail!("join expects a list of strings, found {item}");
        };
        out.push_str(part);
    }
    Ok(Value::Str(out))
}

/// Read a string as an integer, or `Unit` if it is not a valid integer.
fn read_int(arg: Value) -> anyhow::Result<Value> {
    let Value::Str(text) = &arg else {
        anyhow::bail!("read expects a Str, found {arg}");
    };
    Ok(text
        .trim()
        .parse::<i64>()
        .map(Value::Int)
        .unwrap_or(Value::Unit))
}

/// The PascalCase type name of a value, as a constructor — uniform with user
/// types: `Int`, `Str`, `Char`, `Unit`, `List`, `Record`, `Fn`, or a sum's tag.
fn kind(arg: Value) -> anyhow::Result<Value> {
    let name = match &arg {
        Value::Int(_) => "Int",
        Value::Float(_) => "Float",
        Value::Str(text) if text.chars().count() == 1 => "Char",
        Value::Str(_) => "Str",
        Value::Unit => "Unit",
        Value::List(_) => "List",
        Value::Record(_) => "Record",
        Value::Closure(..) | Value::Native(..) => "Fn",
        Value::Sum(_) => "Type",
        Value::Dir(_) => "Module",
        // a sum value reports its own constructor tag.
        Value::Ctor(tag) | Value::Tagged(tag, _) => return Ok(Value::Ctor(tag.clone())),
    };
    Ok(Value::Ctor(name.to_string()))
}

fn boolean(cond: bool) -> Value {
    Value::Tagged(
        if cond { "True" } else { "False" }.into(),
        Box::new(Value::Unit),
    )
}
