//! The front end: source text → AST. `lexer` tokenizes, `parser` builds the
//! `Expr` tree (`ast`). This is the phase earmarked for self-hosting — a
//! string→tree transformation al can eventually express in al itself.

pub mod ast;
pub mod lexer;
pub mod parser;
