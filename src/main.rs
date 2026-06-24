//! al — a small symbolic language. Untyped value-fragment interpreter.

mod ast;
mod builtins;
mod eval;
mod lexer;
mod parser;

use std::io::Write as _;

use anyhow::Context as _;

/// The always-loaded core of the standard library (Bool, Result, Option, the
/// list combinators). Embedded so it's available without a project on disk;
/// `std/math`, `std/list`, `std/str` are opt-in via the prelude declaration.
const STD_CORE: &str = include_str!("../std/core.al");

/// Stack size for the interpreter thread. The tree-walker recurses in Rust per
/// al-level call, so a generous native stack lets legitimate deep recursion run
/// up to the MAX_DEPTH guard rather than overflowing first.
const STACK_SIZE: usize = 1024 * 1024 * 1024;

fn main() -> anyhow::Result<()> {
    std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(run)?
        .join()
        .map_err(|_| anyhow::anyhow!("interpreter thread panicked"))?
}

fn run() -> anyhow::Result<()> {
    match std::env::args().nth(1) {
        Some(path) => run_file(&path),
        None => repl(),
    }
}

fn run_file(path: &str) -> anyhow::Result<()> {
    let src = std::fs::read_to_string(path).with_context(|| path.to_string())?;
    let mut env = root_env()?;
    env.set_root(project_root(path));
    env.set_dir(entry_dir(path));
    env.load_prelude()?;
    let (value, _) = eval::eval_source(&src, &env)?;
    if !matches!(value, eval::Value::Unit) {
        println!("{value}");
    }
    Ok(())
}

/// The canonical directory containing the entry file.
fn entry_dir(path: &str) -> std::path::PathBuf {
    let parent = std::path::Path::new(path)
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    std::fs::canonicalize(&parent).unwrap_or(parent)
}

/// The project root is the nearest ancestor of the entry file containing
/// `.seed.al`; absent a marker, the entry file's own directory.
fn project_root(path: &str) -> std::path::PathBuf {
    let entry = entry_dir(path);
    let mut dir = entry.clone();
    loop {
        if dir.join(".seed.al").is_file() {
            return dir;
        }
        if !dir.pop() {
            return entry;
        }
    }
}

/// REPL that buffers lines until brackets balance, so multi-line definitions
/// can be pasted or typed across prompts.
fn repl() -> anyhow::Result<()> {
    let mut env = root_env()?;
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
            // Thread the resulting scope forward so bindings persist across
            // lines (each entry's frames become the next entry's base).
            Ok((value, next)) => {
                env = next;
                if !matches!(value, eval::Value::Unit) {
                    println!("{value}");
                }
            }
            Err(error) => eprintln!("error: {error}"),
        }
        buffer.clear();
    }
}

/// True when every opening bracket in `src` has a matching close — the signal
/// that a REPL entry is complete. Mirrors the lexer's string-escape and
/// line-comment handling so brackets inside `"..."` or after `//` don't count.
fn balanced(src: &str) -> bool {
    let mut depth = 0i32;
    let mut in_string = false;
    let mut chars = src.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_string {
            match ch {
                '\\' => {
                    chars.next(); // skip the escaped char
                }
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '/' if chars.peek() == Some(&'/') => {
                // line comment: skip to end of line
                while let Some(&next) = chars.peek() {
                    if next == '\n' {
                        break;
                    }
                    chars.next();
                }
            }
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
    }
    depth <= 0 && !in_string
}

/// Build the base environment: builtins installed, std core evaluated. Returns
/// the env threaded through core so its bindings are visible to callers
/// (bindings accumulate in threaded frames, not the root scope).
fn root_env() -> anyhow::Result<eval::Env> {
    let env = eval::Env::default();
    builtins::install(&env);
    let (_, after_core) = eval::eval_source(STD_CORE, &env).context("loading std core")?;
    // Lift core bindings into the shared root scope so imported modules
    // (which parent off root, not the threaded chain) can see them.
    after_core.promote_to_root();
    Ok(after_core)
}
