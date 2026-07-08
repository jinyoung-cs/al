//! `alda` — the al command line. A tree-walking interpreter plus ALDA, the
//! static analyzer (`alda check`). Subcommands: `run`, `check`, `repl`.

mod check;
mod front;
mod runtime;
mod vm;

use std::io::Write as _;

use anyhow::Context as _;

const USAGE: &str = "\
alda — the al toolchain (알다, \"to know\")

usage:
  alda <file.al>            run a program (shorthand for `alda run`)
  alda run <file.al>        run a program
  alda check <file.al>      type-check without running; every bound function
                            must annotate its parameters and return type
  alda repl                 start an interactive session
  alda --help | --version";

/// The always-loaded core of the standard library (Bool, Result, Option, the
/// list combinators). Embedded so it's available without a project on disk;
/// `std/math`, `std/list`, `std/str` are opt-in via the prelude declaration.
const STD_CORE: &str = include_str!("../std/core.al");

/// Stack size for the interpreter thread. The tree-walker recurses in Rust per
/// al-level call; this margin ensures the `MAX_DEPTH` guard (50k) is reached
/// well before the native stack overflows, on both backends. Virtual on 64-bit
/// — only touched pages commit, so the headroom is effectively free.
const STACK_SIZE: usize = 4 * 1024 * 1024 * 1024;

fn main() -> anyhow::Result<()> {
    std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(run)?
        .join()
        .map_err(|_| anyhow::anyhow!("interpreter thread panicked"))?
}

fn run() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        None => repl(),
        Some("repl") => repl(),
        Some("--help" | "-h") => {
            println!("{USAGE}");
            Ok(())
        }
        Some("--version" | "-V") => {
            println!("alda {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("check") => match args.next().as_deref() {
            // `--strict` is gone — full annotation is now the default. Hint
            // rather than fail with a confusing "file not found: --strict".
            Some("--strict") => {
                anyhow::bail!("`--strict` is the default now — just `alda check <file.al>`")
            }
            Some(path) => check_file(path),
            None => anyhow::bail!("usage: alda check <file.al>"),
        },
        Some("run") => match args.next() {
            Some(path) => run_file(&path),
            None => anyhow::bail!("usage: alda run <file.al>"),
        },
        // A bare path is shorthand for `run`. An unknown `--flag` is an error
        // (rather than a mystifying "file not found").
        Some(arg) if arg.starts_with('-') => {
            anyhow::bail!("unknown option `{arg}`\n\n{USAGE}")
        }
        Some(path) => run_file(path),
    }
}

fn run_file(path: &str) -> anyhow::Result<()> {
    let root = project_root(path);
    let mut env = root_env()?;
    env.set_root(root.clone());
    env.set_dir(entry_dir(path));
    env.load_prelude()?;
    // The bytecode VM is opt-in via `ALDA_VM=1` while it earns parity with the
    // tree-walker (the reference semantics). Same `Value`/`Env`, so output is
    // identical; the whole test suite runs under both. On the VM, a run goes
    // through the artifact cache (`tgt/`): compile once to an artifact, then
    // reload and run it without re-parsing until the source changes.
    let (value, _) = if use_vm() {
        vm::artifact::run_cached(path, &root, &env)?
    } else {
        let src = std::fs::read_to_string(path).with_context(|| path.to_string())?;
        runtime::eval::eval_source(&src, &env)?
    };
    if !matches!(value, runtime::eval::Value::Unit) {
        println!("{value}");
    }
    Ok(())
}

/// Whether to run on the bytecode VM rather than the tree-walker.
fn use_vm() -> bool {
    std::env::var_os("ALDA_VM").is_some_and(|value| value == "1")
}

/// Type-check a file with ALDA and exit non-zero if anything is wrong. Every
/// bound function must annotate its parameters and return type. Parse errors are
/// reported the same way; the dynamic runtime is never invoked.
fn check_file(path: &str) -> anyhow::Result<()> {
    let src = std::fs::read_to_string(path).with_context(|| path.to_string())?;
    let stmts = front::parser::parse(front::lexer::lex(&src)?)?;
    let errors = check::types::check_program(&stmts);
    if errors.is_empty() {
        println!("{path}: no type errors");
        return Ok(());
    }
    for check::types::TypeError(message) in &errors {
        eprintln!("type error: {message}");
    }
    anyhow::bail!("{} type error(s)", errors.len());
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
        print!(
            "{}",
            if buffer.is_empty() {
                "alda> "
            } else {
                "....> "
            }
        );
        std::io::stdout().flush()?;
        let mut line = String::new();
        if stdin.read_line(&mut line)? == 0 {
            return Ok(());
        }
        buffer.push_str(&line);
        if !balanced(&buffer) {
            continue;
        }
        let outcome = if use_vm() {
            vm::run_source(&buffer, &env)
        } else {
            runtime::eval::eval_source(&buffer, &env)
        };
        match outcome {
            // Thread the resulting scope forward so bindings persist across
            // lines (each entry's frames become the next entry's base).
            Ok((value, next)) => {
                env = next;
                if !matches!(value, runtime::eval::Value::Unit) {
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
fn root_env() -> anyhow::Result<runtime::eval::Env> {
    let env = runtime::eval::Env::default();
    runtime::builtins::install(&env);
    let (_, after_core) = runtime::eval::eval_source(STD_CORE, &env).context("loading std core")?;
    // Lift core bindings into the shared root scope so imported modules
    // (which parent off root, not the threaded chain) can see them.
    after_core.promote_to_root();
    Ok(after_core)
}
