//! The bytecode instruction set — the shared vocabulary of the compiler
//! (`compile`) and the executor (`exec`).

use std::rc::Rc;

use crate::ast::Arm;
use crate::ast::BinOp;
use crate::ast::Expr;
use crate::ast::Param;
use crate::eval::Value;

/// One bytecode instruction. Operands that need rich data (literals, names,
/// nested lambdas, sub-expressions) carry it inline rather than via a constant
/// pool — chunks are produced per body, so the simplicity wins.
pub(super) enum Op {
    /// Push a constant value.
    Push(Value),
    /// Build a `Value::Sum` from the given variant tags, registering the tail.
    Sum(Vec<String>),
    /// Resolve a lowercase name (scope chain, then ambient) and push it.
    LoadVar(String),
    /// Resolve a PascalCase name (binding, ambient, else bare constructor).
    LoadTag(String),
    /// Make a closure value from these arms, capturing the current env.
    Closure(Rc<Vec<Arm>>),
    /// Wrap the closure on top of stack with trait bounds, making a bounded
    /// function whose call threads the trait dictionaries.
    Bound(Vec<(String, String)>),
    /// Negate the top of stack (Int).
    Neg,
    /// Apply a binary operator to the top two values (`lhs op rhs`).
    Bin(BinOp),
    /// Pop `n` values into a record with the given labels (bottom-to-top order).
    Record(Vec<Option<String>>),
    /// Pop `n` values into a list (bottom-to-top order).
    List(usize),
    /// Pop callee then argument (argument on top) and apply.
    Call,
    /// `recv.rhs` — projection or reverse-apply for the receiver on top of stack.
    /// The rhs AST rides inline (it may be a projection or a pipe target).
    Dot(Box<Expr>),
    /// UFCS / module / record dispatch for `recv.member(arg)`. `recv` then `arg`
    /// are on the stack (arg on top); `member` is the name.
    DotCall(String),
    /// Bind the top of stack to `name` in the current scope.
    Bind(String),
    /// Open a fresh child scope (a block, or an `is`-pattern branch whose payload
    /// binding must not leak). Balanced by exactly one `PopScope`.
    PushChild,
    /// Before rebinding an already-bound local, fork the *current* scope in place
    /// (replace the top of the scope stack with a child) so earlier closures keep
    /// the old value — capture-by-value — without adding a scope-stack entry the
    /// block would have to balance. A no-op when the name isn't a local yet.
    ForkScope(String),
    /// Close the innermost scope opened by `PushChild`.
    PopScope,
    /// `try` the top of stack: unwrap a sum head, or early-exit on its tail.
    Try,
    /// Early-return with the top of stack (`ret`).
    Ret,
    /// Match the top of stack against a constructor pattern, binding its payload
    /// in the current scope. Pushes a Bool tag (matched / not).
    IsPattern(Box<Param>),
    /// Pop a Bool; jump to the target if it is `False`.
    JumpIfFalse(usize),
    /// Unconditional jump.
    Jump(usize),
    /// Discard the top of stack (statement separator).
    Pop,
}

/// A compiled body: a flat instruction sequence. The result is whatever remains
/// on the operand stack when the chunk ends.
pub(super) struct Chunk {
    pub(super) ops: Vec<Op>,
}

impl Chunk {
    pub(super) fn new() -> Chunk {
        Chunk { ops: Vec::new() }
    }
}
