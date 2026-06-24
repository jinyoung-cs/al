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
        ("head", head),
        ("tail", tail),
        ("cons", cons),
        ("empty", empty),
        ("print", print),
        ("show", show),
        ("chars", chars),
        ("join", join),
        ("int", parse_int),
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

fn head(arg: Value) -> anyhow::Result<Value> {
    let items = as_list(&arg)?;
    items
        .first()
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("head of empty list"))
}

fn tail(arg: Value) -> anyhow::Result<Value> {
    let items = as_list(&arg)?;
    anyhow::ensure!(!items.is_empty(), "tail of empty list");
    Ok(Value::List(Rc::new(items[1..].to_vec())))
}

/// `cons (x, xs)` — prepend `x` to list `xs`.
fn cons(arg: Value) -> anyhow::Result<Value> {
    let Value::Record(members) = &arg else {
        anyhow::bail!("cons expects (element, list), found {arg}");
    };
    let [(_, element), (_, list)] = members.as_slice() else {
        anyhow::bail!("cons expects exactly two arguments");
    };
    let mut out = Vec::with_capacity(as_list(list)?.len() + 1);
    out.push(element.clone());
    out.extend(as_list(list)?.iter().cloned());
    Ok(Value::List(Rc::new(out)))
}

fn print(arg: Value) -> anyhow::Result<Value> {
    println!("{arg}");
    Ok(Value::Unit)
}

/// Render a value to its `String` form.
fn show(arg: Value) -> anyhow::Result<Value> {
    Ok(Value::Str(format!("{arg}")))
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

/// Parse a string to an integer, or `Unit` if it is not a valid integer.
fn parse_int(arg: Value) -> anyhow::Result<Value> {
    let Value::Str(text) = &arg else {
        anyhow::bail!("int expects a string, found {arg}");
    };
    Ok(text.trim().parse::<i64>().map(Value::Int).unwrap_or(Value::Unit))
}

fn boolean(cond: bool) -> Value {
    Value::Tagged(if cond { "True" } else { "False" }.into(), Box::new(Value::Unit))
}
