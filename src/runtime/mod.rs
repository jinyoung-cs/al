//! The runtime: AST → values. `value` is the inert data, `env` the scope chain
//! and module resolution, `eval` the tree-walking evaluator, `builtins` the
//! native functions. The reference semantics behind both backends (the VM in
//! `crate::vm` reuses this `Value`/`Env` and delegates the hard cases here).

pub mod builtins;
pub mod env;
pub mod eval;
pub mod value;
