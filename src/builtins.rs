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
        ("size", size),
        ("split", split),
        ("slice", slice),
        ("read", read_int),
        ("read_float", read_float),
        ("read_file", read_file),
        ("kind", kind),
        ("Map", map_new),
        ("set", map_set),
        ("get", map_get),
        ("has", map_has),
        ("keys", map_keys),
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

/// The number of characters in a string.
fn size(arg: Value) -> anyhow::Result<Value> {
    let Value::Str(text) = &arg else {
        anyhow::bail!("size expects a string, found {arg}");
    };
    Ok(Value::Int(text.chars().count() as i64))
}

/// `split(text, sep)` — split `text` on each occurrence of `sep`, yielding a
/// list of the pieces. An empty separator splits into single characters.
fn split(arg: Value) -> anyhow::Result<Value> {
    let (Value::Str(text), Value::Str(sep)) = two_strs(&arg, "split")? else {
        unreachable!("two_strs guarantees two strings")
    };
    let pieces: Vec<Value> = if sep.is_empty() {
        text.chars().map(|ch| Value::Str(ch.to_string())).collect()
    } else {
        text.split(sep.as_str())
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
fn two_strs<'a>(arg: &'a Value, name: &str) -> anyhow::Result<(&'a Value, &'a Value)> {
    let Value::Record(members) = arg else {
        anyhow::bail!("{name} expects two string arguments, found {arg}");
    };
    let [(_, a), (_, b)] = members.as_slice() else {
        anyhow::bail!("{name} expects exactly two arguments");
    };
    if !matches!((a, b), (Value::Str(_), Value::Str(_))) {
        anyhow::bail!("{name} expects two strings, found {arg}");
    }
    Ok((a, b))
}

/// `Map(pairs)` — build a map from a list of `(key, value)` pairs (a list of
/// two-member records). `Map([])` is the empty map. A later pair for an existing
/// key overwrites the earlier one.
fn map_new(arg: Value) -> anyhow::Result<Value> {
    let pairs = as_list(&arg)?;
    let mut entries: Vec<(Value, Value)> = Vec::new();
    for pair in pairs.iter() {
        let Value::Record(members) = pair else {
            anyhow::bail!("Map expects a list of (key, value) pairs, found {pair}");
        };
        let [(_, key), (_, value)] = members.as_slice() else {
            anyhow::bail!("Map pair must have exactly two members, found {pair}");
        };
        insert(&mut entries, key.clone(), value.clone());
    }
    Ok(Value::Map(Rc::new(entries)))
}

/// `set(m, k, v)` — a new map with key `k` bound to `v` (overwriting any prior).
fn map_set(arg: Value) -> anyhow::Result<Value> {
    let Value::Record(members) = &arg else {
        anyhow::bail!("set expects (map, key, value), found {arg}");
    };
    let [(_, map), (_, key), (_, value)] = members.as_slice() else {
        anyhow::bail!("set expects exactly three arguments (map, key, value)");
    };
    let mut entries = as_map(map)?.as_ref().clone();
    insert(&mut entries, key.clone(), value.clone());
    Ok(Value::Map(Rc::new(entries)))
}

/// `get(m, k)` — `Some(value)` if `k` is present, else `None`.
fn map_get(arg: Value) -> anyhow::Result<Value> {
    let (map, key) = two_args(&arg, "get")?;
    let found = as_map(map)?
        .iter()
        .find(|(k, _)| crate::eval::value_eq(k, key))
        .map(|(_, v)| v.clone());
    Ok(match found {
        Some(value) => Value::Tagged("Some".into(), Box::new(value)),
        None => Value::Ctor("None".into()),
    })
}

/// `has(m, k)` — whether key `k` is present.
fn map_has(arg: Value) -> anyhow::Result<Value> {
    let (map, key) = two_args(&arg, "has")?;
    Ok(boolean(
        as_map(map)?
            .iter()
            .any(|(k, _)| crate::eval::value_eq(k, key)),
    ))
}

/// `keys(m)` — the map's keys, in insertion order.
fn map_keys(arg: Value) -> anyhow::Result<Value> {
    let keys = as_map(&arg)?.iter().map(|(k, _)| k.clone()).collect();
    Ok(Value::List(Rc::new(keys)))
}

fn as_map(value: &Value) -> anyhow::Result<&Rc<Vec<(Value, Value)>>> {
    match value {
        Value::Map(entries) => Ok(entries),
        other => anyhow::bail!("expected a map, found {other}"),
    }
}

/// Insert/overwrite a key in an entry list, preserving insertion order.
fn insert(entries: &mut Vec<(Value, Value)>, key: Value, value: Value) {
    if let Some(slot) = entries
        .iter_mut()
        .find(|(k, _)| crate::eval::value_eq(k, &key))
    {
        slot.1 = value;
    } else {
        entries.push((key, value));
    }
}

/// Destructure a two-argument record, for binary builtins over mixed types.
fn two_args<'a>(arg: &'a Value, name: &str) -> anyhow::Result<(&'a Value, &'a Value)> {
    let Value::Record(members) = arg else {
        anyhow::bail!("{name} expects two arguments, found {arg}");
    };
    let [(_, a), (_, b)] = members.as_slice() else {
        anyhow::bail!("{name} expects exactly two arguments");
    };
    Ok((a, b))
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
        Value::Map(_) => "Map",
        Value::Record(_) => "Record",
        Value::Closure(..) | Value::Bounded(..) | Value::Native(..) => "Fn",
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
