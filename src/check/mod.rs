//! The static analyzer (ALDA): AST → diagnostics. `types` is the gradual,
//! structural, bidirectional type checker (`alda check`); a full linter grows
//! here later.

pub mod types;
