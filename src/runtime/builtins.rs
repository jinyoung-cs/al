//! Native functions seeded into the root scope. Each is unary; multi-argument
//! builtins take a record/list and destructure it.

use std::rc::Rc;

use crate::runtime::eval::Env;
use crate::runtime::eval::NativeFn;
use crate::runtime::eval::Value;

/// Install every builtin into `env`.
pub fn install(env: &Env) {
    let natives: &[(&'static str, NativeFn)] = &[
        ("first", first),
        ("rest", rest),
        ("prepend", prepend),
        ("empty", empty),
        ("print", print),
        ("chars", chars),
        ("join", join),
        ("split", split),
        ("slice", slice),
        ("read", read_int),
        ("read_float", read_float),
        ("read_file", read_file),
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

fn empty(arg: Value) -> anyhow::Result<Value> {
    Ok(crate::runtime::eval::boolean(as_list(&arg)?.is_empty()))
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
    let tail = as_list(list)?;
    let mut out = Vec::with_capacity(tail.len() + 1);
    out.push(element.clone());
    out.extend(tail.iter().cloned());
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

/// `split(text, sep)` — split `text` on each occurrence of `sep`, yielding a
/// list of the pieces. An empty separator splits into single characters.
fn split(arg: Value) -> anyhow::Result<Value> {
    let (text, sep) = two_strs(&arg, "split")?;
    let pieces: Vec<Value> = if sep.is_empty() {
        text.chars().map(|ch| Value::Str(ch.to_string())).collect()
    } else {
        text.split(sep)
            .map(|piece| Value::Str(piece.to_string()))
            .collect()
    };
    Ok(Value::List(Rc::new(pieces)))
}

/// `slice(text, start, end)` — the substring over the half-open character range
/// `[start, end)`, clamped to the string's bounds. Negative or reversed ranges
/// yield the empty string.
fn slice(arg: Value) -> anyhow::Result<Value> {
    let Value::Record(members) = &arg else {
        anyhow::bail!("slice expects (text, start, end), found {arg}");
    };
    let [(_, text), (_, start), (_, end)] = members.as_slice() else {
        anyhow::bail!("slice expects exactly three arguments (text, start, end)");
    };
    let (Value::Str(text), Value::Int(start), Value::Int(end)) = (text, start, end) else {
        anyhow::bail!("slice expects (Str, Int, Int), found {arg}");
    };
    let len = text.chars().count() as i64;
    let lo = (*start).clamp(0, len) as usize;
    let hi = (*end).clamp(0, len) as usize;
    let out: String = if lo >= hi {
        String::new()
    } else {
        text.chars().skip(lo).take(hi - lo).collect()
    };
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

/// Read a string as a float, or `Unit` if it is not a valid float.
fn read_float(arg: Value) -> anyhow::Result<Value> {
    let Value::Str(text) = &arg else {
        anyhow::bail!("read_float expects a Str, found {arg}");
    };
    Ok(text
        .trim()
        .parse::<f64>()
        .map(Value::Float)
        .unwrap_or(Value::Unit))
}

/// `read_file(path)` — the file's contents as a string. Errors if the path
/// can't be read (missing, no permission, not UTF-8).
fn read_file(arg: Value) -> anyhow::Result<Value> {
    let Value::Str(path) = &arg else {
        anyhow::bail!("read_file expects a Str path, found {arg}");
    };
    let text = std::fs::read_to_string(path)
        .map_err(|err| anyhow::anyhow!("read_file {path:?}: {err}"))?;
    Ok(Value::Str(text))
}

/// Destructure a two-argument record of strings, for binary string builtins.
fn two_strs<'a>(arg: &'a Value, name: &str) -> anyhow::Result<(&'a str, &'a str)> {
    let Value::Record(members) = arg else {
        anyhow::bail!("{name} expects two string arguments, found {arg}");
    };
    let [(_, Value::Str(a)), (_, Value::Str(b))] = members.as_slice() else {
        anyhow::bail!("{name} expects exactly two strings, found {arg}");
    };
    Ok((a, b))
}
