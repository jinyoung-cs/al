//! al — a small symbolic language. Untyped value-fragment interpreter.

mod ast;
mod builtins;
mod eval;
mod lexer;
mod parser;

use std::io::Write as _;

use anyhow::Context as _;

const PRELUDE: &str = include_str!("prelude.al");

fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1) {
        Some(path) => run_file(&path),
        None => repl(),
    }
}

fn run_file(path: &str) -> anyhow::Result<()> {
    let src = std::fs::read_to_string(path).with_context(|| path.to_string())?;
    let env = root_env()?;
    env.set_root(project_root(path));
    let value = eval::eval_source(&src, &env)?;
    if !matches!(value, eval::Value::Unit) {
        println!("{value}");
    }
    Ok(())
}

/// The project root is the nearest ancestor of `path` containing `seed.al`;
/// absent a marker, it falls back to the file's own directory.
fn project_root(path: &str) -> std::path::PathBuf {
    let start = std::path::Path::new(path)
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let mut dir = std::fs::canonicalize(&start).unwrap_or(start);
    loop {
        if dir.join("seed.al").is_file() {
            return dir;
        }
        if !dir.pop() {
            break;
        }
    }
    std::path::Path::new(path)
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

/// REPL that buffers lines until brackets balance, so multi-line definitions
/// can be pasted or typed across prompts.
fn repl() -> anyhow::Result<()> {
    let env = root_env()?;
    let stdin = std::io::stdin();
    let mut buffer = String::new();
    loop {
        print!("{}", if buffer.is_empty() { "al> " } else { "..> " });
        std::io::stdout().flush()?;
        let mut line = String::new();
        if stdin.read_line(&mut line)? == 0 {
            return Ok(());
        }
        buffer.push_str(&line);
        if !balanced(&buffer) {
            continue;
        }
        match eval::eval_source(&buffer, &env) {
            Ok(eval::Value::Unit) => {}
            Ok(value) => println!("{value}"),
            Err(error) => eprintln!("error: {error}"),
        }
        buffer.clear();
    }
}

/// True when every opening bracket in `src` has a matching close — the signal
/// that a REPL entry is complete.
fn balanced(src: &str) -> bool {
    let mut depth = 0i32;
    let mut in_string = false;
    for ch in src.chars() {
        match ch {
            '"' => in_string = !in_string,
            '(' | '[' | '{' if !in_string => depth += 1,
            ')' | ']' | '}' if !in_string => depth -= 1,
            _ => {}
        }
    }
    depth <= 0
}

fn root_env() -> anyhow::Result<eval::Env> {
    let env = eval::Env::default();
    builtins::install(&env);
    eval::eval_source(PRELUDE, &env).context("loading prelude")?;
    Ok(env)
}
