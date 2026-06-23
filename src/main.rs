//! al — a small symbolic language. Untyped value-fragment interpreter.

mod ast;
mod builtins;
mod eval;
mod lexer;
mod parser;

use std::io::Write as _;

fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1) {
        Some(path) => run_file(&path),
        None => repl(),
    }
}

fn run_file(path: &str) -> anyhow::Result<()> {
    let src = std::fs::read_to_string(path)?;
    let env = root_env();
    let value = run(&src, &env)?;
    if !matches!(value, eval::Value::Unit) {
        println!("{value}");
    }
    Ok(())
}

fn repl() -> anyhow::Result<()> {
    let env = root_env();
    let stdin = std::io::stdin();
    let mut line = String::new();
    loop {
        print!("al> ");
        std::io::stdout().flush()?;
        line.clear();
        if stdin.read_line(&mut line)? == 0 {
            return Ok(());
        }
        match run(&line, &env) {
            Ok(eval::Value::Unit) => {}
            Ok(value) => println!("{value}"),
            Err(error) => eprintln!("error: {error}"),
        }
    }
}

fn root_env() -> eval::Env {
    let env = eval::Env::default();
    builtins::install(&env);
    env
}

fn run(src: &str, env: &eval::Env) -> anyhow::Result<eval::Value> {
    let toks = lexer::lex(src)?;
    let stmts = parser::parse(toks)?;
    eval::eval_program(&stmts, env)
}
