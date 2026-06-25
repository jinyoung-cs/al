//! Tree-walking evaluator. Lexical scope via a chained environment.

use std::collections::HashMap;
use std::rc::Rc;

use anyhow::Context as _;

use crate::ast::Arm;
use crate::ast::BinOp;
use crate::ast::Expr;
use crate::ast::Param;

/// The result of evaluating an expression: an ordinary value, or an in-flight
/// early-exit (`ret` / a `try` on a sum's tail variant) carrying the value to
/// return from the enclosing function. Control flow rides this channel — never
/// the error channel — so a real `Err` stays a real error and propagation can't
/// be confused with (or corrupted by) failure handling.
pub(crate) enum Flow {
    Value(Value),
    Propagate(Value),
}

/// Evaluate `expr`, short-circuiting the enclosing function on an early-exit:
/// in *value position* a `Flow::Propagate` is re-raised up the call stack until
/// `apply` (the function-call boundary) turns it into the call's result. Like
/// `?` for `Flow`, but propagating the variant rather than an error.
macro_rules! value {
    ($expr:expr) => {
        match $expr? {
            Flow::Value(value) => value,
            propagate @ Flow::Propagate(_) => return Ok(propagate),
        }
    };
}

#[derive(Clone, Debug)]
pub enum Value {
    Int(i64),
    Float(f64),
    Str(String),
    /// Labeled members (`x = 1`) and positional members keyed by index.
    Record(Vec<(Option<String>, Value)>),
    /// A sum value: constructor tag + payload.
    Tagged(String, Box<Value>),
    /// A bare constructor awaiting its payload, e.g. `Circle`.
    Ctor(String),
    /// A sum type: the set of variant tags it admits, e.g. `True | False`.
    Sum(Vec<String>),
    /// `[a, b, c]` — an ordered, homogeneous-by-convention list.
    List(Rc<Vec<Value>>),
    /// A keyed collection — insertion-ordered `(key, value)` pairs, keys
    /// compared structurally (`value_eq`). Keys are arbitrary values, so no
    /// `Hash` is required; lookup is linear, which is fine for the symbol-table
    /// scale this serves. Built/queried via the `Map`/`get`/`set`/`has`/`keys`
    /// builtins.
    Map(Rc<Vec<(Value, Value)>>),
    Closure(Rc<Vec<Arm>>, Env),
    /// A bounded function (`min = … & a: Ord`): a closure plus the constraints
    /// `(var, trait)`. On a call, each bound var is resolved to a concrete type
    /// by the runtime kind of the argument bound to it, the matching dictionary
    /// is looked up, and its methods are threaded into the call scope — so a
    /// method call in the body (`x.lt(y)` → `lt(x, y)`) resolves through the
    /// dictionary. The Wadler-Blott implicit-dictionary desugaring, done at the
    /// call boundary rather than by rewriting the body.
    Bounded(Rc<Vec<Arm>>, Env, Rc<Vec<(String, String)>>),
    /// A builtin function implemented in Rust.
    Native(&'static str, NativeFn),
    /// A lazy namespace backed by a directory — `.`-projection resolves a child
    /// `.al` file (a module) or subdirectory (another `Dir`).
    Dir(Rc<std::path::PathBuf>),
    Unit,
}

/// A native builtin: unary, taking one (possibly product) argument.
pub type NativeFn = fn(Value) -> anyhow::Result<Value>;

#[derive(Clone, Debug)]
pub struct Env {
    scope: Rc<Scope>,
    ctx: Rc<Ctx>,
    /// Directory of the file currently evaluating. Ambient names resolve from
    /// here outward to the project root — the directory analogue of the
    /// lexical scope chain.
    dir: Rc<std::path::PathBuf>,
}

/// Shared across a run: the root scope (modules evaluate as its children, so
/// they see builtins + prelude), the project root directory (the one holding
/// `.seed.al`), and the evaluated-module cache.
#[derive(Debug)]
struct Ctx {
    root_scope: Rc<Scope>,
    /// Ambient-resolution ceiling: the namespace root a file's own code resolves
    /// within. This is `<project>/src` when that directory exists, else the
    /// project root — so a project's sources live under `src/` (Rust-like) while
    /// flat single-file scripts still work.
    root_dir: std::cell::RefCell<std::path::PathBuf>,
    /// The project root — the directory holding `.seed.al`. The manifest and pod
    /// search (`std`, external deps) live here, *outside* `src/`.
    seed_root: std::cell::RefCell<std::path::PathBuf>,
    modules: std::cell::RefCell<HashMap<std::path::PathBuf, Value>>,
    /// Modules whose evaluation is in progress — re-entry means a circular
    /// import, caught here rather than recursing until the stack overflows.
    loading: std::cell::RefCell<std::collections::HashSet<std::path::PathBuf>>,
    /// Current call-nesting depth — guards against unbounded recursion turning
    /// into a process-killing stack overflow.
    depth: std::cell::Cell<usize>,
    /// Registered trait impls: `(trait, type) -> dictionary value`. A top-level
    /// `int_ord = (...): Ord(Int)` registers its record under `(Ord, Int)`; a
    /// bounded call resolves the dictionary here by the argument's runtime kind
    /// and threads its methods into the call scope (Wadler-Blott dictionaries).
    impls: std::cell::RefCell<HashMap<(String, String), Value>>,
    /// Tail-variant tags: the last constructor of each declared sum
    /// (`A | B | ... | Z` registers `Z`). `expr?` early-exits on a tail-tagged
    /// value and unwraps any other — generalizing Err/None propagation to any
    /// sum's failure case, structurally.
    tail_tags: std::cell::RefCell<std::collections::HashSet<String>>,
}

/// Maximum call nesting before bailing with a recursion error rather than
/// overflowing the native stack. The tree-walker recurses in Rust per al call,
/// so the ceiling must sit comfortably *below* where the interpreter thread's
/// stack (see `STACK_SIZE` in main) actually overflows — measured at ~99k
/// frames, so 50k leaves wide headroom. Both backends honor this constant, so
/// they hit the guard identically; the VM uses a heap scope stack but shares
/// the limit for parity. Still far deeper than any real al recursion.
const MAX_DEPTH: usize = 50_000;

/// Increments call depth on entry and decrements on drop, so the count is
/// correct on every exit path — normal return, error, or panic-unwind.
struct DepthGuard<'a>(&'a Ctx);

impl<'a> DepthGuard<'a> {
    fn enter(ctx: &'a Ctx) -> anyhow::Result<DepthGuard<'a>> {
        let depth = ctx.depth.get() + 1;
        anyhow::ensure!(
            depth <= MAX_DEPTH,
            "call depth exceeded {MAX_DEPTH} — likely unbounded recursion"
        );
        ctx.depth.set(depth);
        Ok(DepthGuard(ctx))
    }
}

/// A standalone call-depth guard the VM uses to run closure bodies under the
/// same recursion limit as the tree-walker. Holds an `Env` (cheap `Rc` clones)
/// and decrements the shared depth counter on drop.
pub(crate) struct CallGuard(Env);

impl Drop for CallGuard {
    fn drop(&mut self) {
        let depth = self.0.ctx.depth.get();
        self.0.ctx.depth.set(depth - 1);
    }
}

impl Drop for DepthGuard<'_> {
    fn drop(&mut self) {
        self.0.depth.set(self.0.depth.get() - 1);
    }
}

#[derive(Debug, Default)]
struct Scope {
    vars: std::cell::RefCell<HashMap<String, Value>>,
    parent: Option<Rc<Scope>>,
}

impl Default for Env {
    fn default() -> Env {
        let scope = Rc::new(Scope::default());
        let ctx = Rc::new(Ctx {
            root_scope: Rc::clone(&scope),
            root_dir: std::cell::RefCell::new(std::path::PathBuf::from(".")),
            seed_root: std::cell::RefCell::new(std::path::PathBuf::from(".")),
            modules: std::cell::RefCell::new(HashMap::new()),
            loading: std::cell::RefCell::new(std::collections::HashSet::new()),
            depth: std::cell::Cell::new(0),
            impls: std::cell::RefCell::new(HashMap::new()),
            tail_tags: std::cell::RefCell::new(std::collections::HashSet::new()),
        });
        Env {
            scope,
            ctx,
            dir: Rc::new(std::path::PathBuf::from(".")),
        }
    }
}

impl Env {
    pub(crate) fn child(&self) -> Env {
        Env {
            scope: Rc::new(Scope {
                vars: Default::default(),
                parent: Some(Rc::clone(&self.scope)),
            }),
            ctx: Rc::clone(&self.ctx),
            dir: Rc::clone(&self.dir),
        }
    }

    /// A closure environment restricted to an explicit capture group: a fresh
    /// scope parented at the *root* (so builtins, prelude, and ambient modules
    /// still resolve) pre-filled with each named capture resolved by value from
    /// this env. A name that resolves to neither a local nor the root is an
    /// error — you cannot capture what is not in scope.
    pub(crate) fn restricted(&self, names: &[String]) -> anyhow::Result<Env> {
        let scope = Scope {
            vars: Default::default(),
            parent: Some(Rc::clone(&self.ctx.root_scope)),
        };
        for name in names {
            let value = self
                .get(name)
                .ok_or_else(|| anyhow::anyhow!("capture `{name}` is not in scope"))?;
            scope.vars.borrow_mut().insert(name.clone(), value);
        }
        Ok(Env {
            scope: Rc::new(scope),
            ctx: Rc::clone(&self.ctx),
            dir: Rc::clone(&self.dir),
        })
    }

    /// A fresh scope parented at the root, evaluating in directory `dir` — the
    /// environment a module evaluates in: it sees builtins and the prelude but
    /// not the importer's locals, and resolves ambients from its own directory.
    fn module_env(&self, dir: std::path::PathBuf) -> Env {
        Env {
            scope: Rc::new(Scope {
                vars: Default::default(),
                parent: Some(Rc::clone(&self.ctx.root_scope)),
            }),
            ctx: Rc::clone(&self.ctx),
            dir: Rc::new(dir),
        }
    }

    /// Set the project root (the directory holding `.seed.al`). The manifest and
    /// pods resolve from here; the ambient namespace ceiling becomes `root/src`
    /// when that directory exists (a structured project), else the root itself
    /// (a flat single-file script).
    pub fn set_root(&mut self, root: std::path::PathBuf) {
        let src = root.join("src");
        *self.ctx.root_dir.borrow_mut() = if src.is_dir() { src } else { root.clone() };
        *self.ctx.seed_root.borrow_mut() = root;
    }

    /// Set the directory the current file resolves ambients from (its own
    /// directory — the start of the directory chain).
    pub fn set_dir(&mut self, dir: std::path::PathBuf) {
        self.dir = Rc::new(dir);
    }

    /// Load `.seed.al` from the project root and bind each pod named in its
    /// `prelude` list into the root scope, so it is available — qualified —
    /// in every file. al is dumb by default: a pod resolves only if declared.
    pub fn load_prelude(&self) -> anyhow::Result<()> {
        let root = self.ctx.seed_root.borrow().clone();
        let marker = root.join(".seed.al");
        if !marker.is_file() {
            return Ok(());
        }
        let seed = load_module(&marker, self).context("loading .seed.al")?;
        let Value::Record(fields) = &seed else {
            anyhow::bail!(
                ".seed.al must evaluate to a record (e.g. `name, version, prelude`), got {seed}"
            );
        };
        // No `prelude` field is fine (a project with no dependencies); a
        // present-but-non-list `prelude` is a misconfiguration worth flagging.
        let prelude = fields
            .iter()
            .find(|(name, _)| name.as_deref() == Some("prelude"));
        let pods = match prelude {
            None => return Ok(()),
            Some((_, Value::List(pods))) => pods,
            Some((_, other)) => {
                anyhow::bail!("`prelude` in .seed.al must be a list of pod names, got {other}")
            }
        };
        for pod in pods.iter() {
            let Value::Str(name) = pod else {
                anyhow::bail!("prelude entries must be strings, found {pod}");
            };
            let dir = find_pod(&root, name)
                .ok_or_else(|| anyhow::anyhow!("pod {name:?} not found from {}", root.display()))?;
            self.ctx
                .root_scope
                .vars
                .borrow_mut()
                .insert(name.clone(), Value::Dir(Rc::new(dir)));
        }
        Ok(())
    }

    pub fn set(&self, name: String, value: Value) {
        self.scope.vars.borrow_mut().insert(name, value);
    }

    /// Whether `name` is bound in the current (innermost) frame only.
    pub(crate) fn has_local(&self, name: &str) -> bool {
        self.scope.vars.borrow().contains_key(name)
    }

    /// Flatten this env's frame chain into the shared root scope, so bindings
    /// made while threading (e.g. the prelude) become visible to modules, which
    /// parent off the root scope. Outer (earlier) frames are written first so
    /// later rebindings win.
    pub fn promote_to_root(&self) {
        let mut frames = Vec::new();
        let mut scope = Some(Rc::clone(&self.scope));
        while let Some(current) = scope {
            if Rc::ptr_eq(&current, &self.ctx.root_scope) {
                break;
            }
            scope = current.parent.clone();
            frames.push(current);
        }
        let root = &self.ctx.root_scope.vars;
        for frame in frames.into_iter().rev() {
            for (name, value) in frame.vars.borrow().iter() {
                root.borrow_mut().insert(name.clone(), value.clone());
            }
        }
    }

    pub(crate) fn get(&self, name: &str) -> Option<Value> {
        let mut scope = Some(Rc::clone(&self.scope));
        while let Some(current) = scope {
            if let Some(value) = current.vars.borrow().get(name) {
                return Some(value.clone());
            }
            scope = current.parent.clone();
        }
        None
    }

    /// Resolve a name against the directory chain: the current file's directory,
    /// then each ancestor up to and including the project root — the directory
    /// analogue of the lexical scope chain. Both sibling `.al` files and
    /// subdirectories resolve at every level *within the project*, so a project
    /// freely organizes its own code into folders (`lex/`, `parse/`). External
    /// pods like `std` live *outside* the project tree and are reached only via
    /// the prelude — al stays dumb about dependencies, not about its own code.
    /// Register a sum's tail (last) variant — the `try` exit case. Idempotent.
    pub(crate) fn register_tail(&self, tag: &str) {
        self.ctx.tail_tags.borrow_mut().insert(tag.to_string());
    }

    /// Register a trait dictionary under `(trait, type)`, e.g. `int_ord` as the
    /// `Ord(Int)`. A bounded call resolves dictionaries from here.
    fn register_dict(&self, trait_name: String, type_name: String, dict: Value) {
        self.ctx
            .impls
            .borrow_mut()
            .insert((trait_name, type_name), dict);
    }

    /// Look up the registered dictionary for `(trait, type)`.
    fn dict(&self, trait_name: &str, type_name: &str) -> Option<Value> {
        self.ctx
            .impls
            .borrow()
            .get(&(trait_name.to_string(), type_name.to_string()))
            .cloned()
    }

    /// Enter a call frame: bump the shared depth counter (erroring past
    /// `MAX_DEPTH`) and return a guard that decrements it on drop. The VM uses
    /// this to run closure bodies under the same recursion bound as `apply`.
    pub(crate) fn enter_call(&self) -> anyhow::Result<CallGuard> {
        let depth = self.ctx.depth.get() + 1;
        anyhow::ensure!(
            depth <= MAX_DEPTH,
            "call depth exceeded {MAX_DEPTH} — likely unbounded recursion"
        );
        self.ctx.depth.set(depth);
        Ok(CallGuard(self.clone()))
    }

    pub(crate) fn resolve_ambient(&self, name: &str) -> anyhow::Result<Option<Value>> {
        let root = self.ctx.root_dir.borrow().clone();
        let mut dir: &std::path::Path = &self.dir;
        loop {
            if let Some(value) = resolve_child(dir, name, self, true)? {
                return Ok(Some(value));
            }
            if dir == root {
                return Ok(None);
            }
            match dir.parent() {
                Some(parent) => dir = parent,
                None => return Ok(None),
            }
        }
    }
}

/// Resolve `name` as a child of directory `dir`, in precedence order — a
/// sibling `name.al` file (its module value); else a `name/` subdirectory with
/// a same-named `name/name.al` self-module (so `lex.scan` works without the
/// `lex.scan.scan` doubling — al's `mod.al` analogue, named after the folder,
/// never required); else a bare `name/` subdirectory as a lazy `Dir` (when
/// `allow_dir`). `Ok(None)` means "not found here"; a module that fails to
/// parse/evaluate propagates as `Err` rather than being swallowed.
pub(crate) fn resolve_child(
    dir: &std::path::Path,
    name: &str,
    env: &Env,
    allow_dir: bool,
) -> anyhow::Result<Option<Value>> {
    let file = dir.join(format!("{name}.al"));
    if file.is_file() {
        return Ok(Some(load_module(&file, env)?));
    }
    let subdir = dir.join(name);
    if allow_dir && subdir.is_dir() {
        // A folder with a same-named `name.al` is its own module — the folder's
        // public surface is that file, not a directory of files.
        let self_module = subdir.join(format!("{name}.al"));
        if self_module.is_file() {
            return Ok(Some(load_module(&self_module, env)?));
        }
        return Ok(Some(Value::Dir(Rc::new(subdir))));
    }
    Ok(None)
}

/// Find a pod directory named `name`, searching the project root and each
/// ancestor — so a nested project shares an ancestor's pods (e.g. a monorepo's
/// `std/`) without copying them.
fn find_pod(root: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    let mut dir = Some(root);
    while let Some(current) = dir {
        let candidate = current.join(name);
        if candidate.is_dir() {
            return Some(candidate);
        }
        dir = current.parent();
    }
    None
}

/// Evaluate a `.al` file as a module against the root scope, caching by
/// canonical path so repeated resolution returns the same value.
fn load_module(path: &std::path::Path, env: &Env) -> anyhow::Result<Value> {
    let key = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if let Some(cached) = env.ctx.modules.borrow().get(&key) {
        return Ok(cached.clone());
    }
    anyhow::ensure!(
        env.ctx.loading.borrow_mut().insert(key.clone()),
        "circular import: {} is already being loaded",
        path.display()
    );
    let _guard = LoadGuard {
        ctx: &env.ctx,
        key: key.clone(),
    };
    let src = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
    let dir = key
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let (module, _) = eval_source(&src, &env.module_env(dir))
        .with_context(|| format!("module {}", path.display()))?;
    env.ctx.modules.borrow_mut().insert(key, module.clone());
    Ok(module)
}

/// Removes a path from the in-progress set when module loading finishes or
/// errors, so a failed load doesn't poison later loads of the same file.
struct LoadGuard<'a> {
    ctx: &'a Ctx,
    key: std::path::PathBuf,
}

impl Drop for LoadGuard<'_> {
    fn drop(&mut self) {
        self.ctx.loading.borrow_mut().remove(&self.key);
    }
}

/// Evaluate statements, threading a scope that grows by one frame per binding.
/// Each `Bind` pushes a fresh frame: the binding's own name is visible while
/// evaluating its value (so a function can recurse), but a *later* rebinding of
/// the same name pushes a new frame that earlier closures never see — closures
/// capture by value. Returns the final value and the resulting scope (the REPL
/// and prelude thread this across calls so their bindings persist).
pub fn eval_program(stmts: &[Expr], env: &Env) -> anyhow::Result<(Value, Env)> {
    let (flow, scope) = eval_program_flow(stmts, env)?;
    let value = match flow {
        Flow::Value(value) | Flow::Propagate(value) => value,
    };
    Ok((value, scope))
}

/// As `eval_program`, but surfaces an in-flight early-exit (`ret` / a tail-
/// variant `try`) as `Flow::Propagate` so it can keep unwinding to the enclosing
/// function. A statement-level early-exit stops evaluating the rest of the block.
fn eval_program_flow(stmts: &[Expr], env: &Env) -> anyhow::Result<(Flow, Env)> {
    let mut current = env.clone();
    let mut last = Value::Unit;
    for stmt in stmts {
        match stmt {
            Expr::Bind(name, _annotation, value_expr) => {
                // Distinct names accumulate in one frame, so sibling bindings
                // see each other (mutual recursion) via the shared scope a
                // closure captures. Rebinding a name already in this frame
                // pushes a fresh frame, so earlier closures keep the old value
                // (capture-by-value). The name is set *before* evaluating its
                // own value so self-recursion resolves.
                if current.has_local(name) {
                    current = current.child();
                }
                match eval(value_expr, &current)? {
                    Flow::Value(value) => {
                        // A top-level impl (`int_ord = (…): Ord(Int)`) registers
                        // its dictionary so bounded calls can resolve it.
                        register_impl(value_expr, &value, &current);
                        current.set(name.clone(), value);
                    }
                    propagate @ Flow::Propagate(_) => return Ok((propagate, current)),
                }
                last = Value::Unit;
            }
            other => match eval(other, &current)? {
                Flow::Value(value) => last = value,
                propagate @ Flow::Propagate(_) => return Ok((propagate, current)),
            },
        }
    }
    Ok((Flow::Value(last), current))
}

/// Lex, parse, and evaluate source in `env`, returning the value and the
/// resulting scope (so callers that persist bindings can keep threading it).
pub fn eval_source(src: &str, env: &Env) -> anyhow::Result<(Value, Env)> {
    let toks = crate::lexer::lex(src)?;
    let stmts = crate::parser::parse(toks)?;
    eval_program(&stmts, env)
}

fn eval(expr: &Expr, env: &Env) -> anyhow::Result<Flow> {
    let value = match expr {
        // Type ascription and trait bounds are checker-only — the runtime
        // evaluates the inner value.
        Expr::Ascribe(value, _) => return eval(value, env),
        // A constrained function — wrap its closure with the bounds so a call
        // can resolve and thread the trait dictionaries. A non-closure inner
        // (unusual) just evaluates transparently.
        Expr::Bound(value, bounds) => match value!(eval(value, env)) {
            Value::Closure(arms, captured) => {
                Value::Bounded(arms, captured, Rc::new(bounds.clone()))
            }
            other => other,
        },
        Expr::Unit => Value::Unit,
        Expr::Int(value) => Value::Int(*value),
        Expr::Float(value) => Value::Float(*value),
        Expr::Str(value) => Value::Str(value.clone()),
        // Scope chain first, then the project root tree (ambient module names).
        Expr::Var(name) => match env.get(name) {
            Some(value) => value,
            None => env
                .resolve_ambient(name)?
                .ok_or_else(|| anyhow::anyhow!("unbound variable {name}"))?,
        },
        // A PascalCase name resolves to a binding, then an ambient module, else
        // stands for its own bare constructor.
        Expr::Tag(name) => match env.get(name) {
            Some(value) => value,
            None => env
                .resolve_ambient(name)?
                .unwrap_or_else(|| Value::Ctor(name.clone())),
        },
        Expr::Bin(op, lhs, rhs) => {
            let lhs = value!(eval(lhs, env));
            let rhs = value!(eval(rhs, env));
            eval_bin(*op, lhs, rhs)?
        }
        Expr::Record(fields) => {
            let mut members = Vec::with_capacity(fields.len());
            for field in fields {
                members.push((field.label.clone(), value!(eval(&field.value, env))));
            }
            Value::Record(members)
        }
        Expr::Sum(variants) => {
            // A variant is a bare tag (`Circle`) or a tag with a payload type
            // (`Ok(a)`); the runtime keeps only the tag name — the payload type
            // is checker-only.
            let tags: Vec<String> = variants
                .iter()
                .map(|variant| match variant {
                    Expr::Tag(name) => Ok(name.clone()),
                    Expr::Apply(head, _) if matches!(head.as_ref(), Expr::Tag(_)) => {
                        let Expr::Tag(name) = head.as_ref() else {
                            unreachable!()
                        };
                        Ok(name.clone())
                    }
                    other => anyhow::bail!("sum variant must be a constructor, found {other:?}"),
                })
                .collect::<anyhow::Result<_>>()?;
            // The last variant is the sum's "tail" — its `try` exit case.
            if let Some(tail) = tags.last() {
                env.ctx.tail_tags.borrow_mut().insert(tail.clone());
            }
            Value::Sum(tags)
        }
        Expr::List(items) => {
            let mut values = Vec::with_capacity(items.len());
            for item in items {
                values.push(value!(eval(item, env)));
            }
            Value::List(Rc::new(values))
        }
        Expr::Neg(inner) => match value!(eval(inner, env)) {
            Value::Int(value) => Value::Int(
                value
                    .checked_neg()
                    .context("integer overflow in negation")?,
            ),
            other => anyhow::bail!("cannot negate {other} — not an Int"),
        },
        Expr::Lambda(arms) => {
            // An explicit capture group restricts the closure to exactly the
            // listed names (resolved now, by value) plus the root scope. A
            // reference to any other local is then unbound — making the group's
            // completeness self-enforcing. If no arm declares a group, capture
            // stays implicit (the whole enclosing env).
            let closure_env = if arms.iter().any(|arm| arm.captures.is_some()) {
                let names: Vec<String> = arms
                    .iter()
                    .filter_map(|arm| arm.captures.as_ref())
                    .flatten()
                    .cloned()
                    .collect();
                env.restricted(&names)?
            } else {
                env.clone()
            };
            Value::Closure(Rc::new(arms.clone()), closure_env)
        }
        Expr::Apply(head, arg) => {
            // UFCS: `recv.f(args)` calls `f(recv, args)` when `recv` is an
            // ordinary value being piped. When `recv` is a module/record (a
            // `Dir` or `Record`), `recv.f` is a normal projection and `(args)`
            // applies to the projected function — module calls keep working.
            if let Expr::Dot(recv, func) = head.as_ref()
                && let Expr::Var(name) | Expr::Tag(name) = func.as_ref()
            {
                let receiver = value!(eval(recv, env));
                match &receiver {
                    // Module member: `std.list.take(xs, 3)` — resolve `take`
                    // inside the module, then apply the original args normally.
                    Value::Dir(path) => {
                        let member = resolve_child(path, name, env, true)?.ok_or_else(|| {
                            anyhow::anyhow!("no module {name} in {}", path.display())
                        })?;
                        return apply(member, value!(eval(arg, env)));
                    }
                    // Record field that is a function: project then apply.
                    Value::Record(_) => {
                        if let Some(projected) = project_member(&receiver, name) {
                            return apply(projected, value!(eval(arg, env)));
                        }
                        anyhow::bail!("record has no field {name}");
                    }
                    // Ordinary value: UFCS — `f(recv, arg)`.
                    _ => {
                        let callee = value!(eval(func, env));
                        return apply(callee, prepend_arg(receiver, value!(eval(arg, env))));
                    }
                }
            }
            let head = value!(eval(head, env));
            let arg = value!(eval(arg, env));
            return apply(head, arg);
        }
        Expr::Dot(recv, rhs) => return eval_dot(recv, rhs, env),
        Expr::Try(inner) => {
            let value = value!(eval(inner, env));
            return eval_try(value, env);
        }
        // `ret expr` — early-return: hand the value back as a `Propagate` that
        // unwinds to the enclosing call boundary, where `apply` returns it.
        Expr::Ret(value) => return Ok(Flow::Propagate(value!(eval(value, env)))),
        Expr::If {
            cond,
            pattern,
            then,
            els,
        } => return eval_if(cond, pattern.as_deref(), then, els.as_deref(), env),
        // A bind in expression position (rare); statement-level binds are
        // handled by eval_program, which threads capture-by-value frames.
        Expr::Bind(name, _annotation, value) => {
            let value = value!(eval(value, env));
            env.set(name.clone(), value);
            Value::Unit
        }
        // A block is its own scope; its bindings don't escape, so discard the
        // returned env and keep only the value (or propagate an early-exit).
        Expr::Block(stmts) => return eval_program_flow(stmts, &env.child()).map(|(flow, _)| flow),
    };
    Ok(Flow::Value(value))
}

pub(crate) fn eval_bin(op: BinOp, lhs: Value, rhs: Value) -> anyhow::Result<Value> {
    // `==` is structural over every value kind.
    if matches!(op, BinOp::Eq) {
        return Ok(boolean(value_eq(&lhs, &rhs)));
    }
    // `+` concatenates strings and lists.
    if matches!(op, BinOp::Add) {
        match (&lhs, &rhs) {
            (Value::Str(left), Value::Str(right)) => {
                return Ok(Value::Str(format!("{left}{right}")));
            }
            (Value::List(left), Value::List(right)) => {
                let mut joined = (**left).clone();
                joined.extend((**right).iter().cloned());
                return Ok(Value::List(Rc::new(joined)));
            }
            _ => {}
        }
    }

    // Float arithmetic, when both operands are floats. No checked overflow —
    // IEEE floats saturate to infinity rather than wrap, so there is nothing to
    // guard; division/modulo by zero yield inf/NaN, matching float semantics.
    if let (Value::Float(left), Value::Float(right)) = (&lhs, &rhs) {
        let (left, right) = (*left, *right);
        return Ok(match op {
            BinOp::Add => Value::Float(left + right),
            BinOp::Sub => Value::Float(left - right),
            BinOp::Mul => Value::Float(left * right),
            BinOp::Div => Value::Float(left / right),
            BinOp::Mod => Value::Float(left % right),
            BinOp::Pow => Value::Float(left.powf(right)),
            BinOp::Lt => boolean(left < right),
            BinOp::Gt => boolean(left > right),
            BinOp::Eq => unreachable!("handled above"),
        });
    }

    let (Value::Int(left), Value::Int(right)) = (&lhs, &rhs) else {
        match op {
            BinOp::Add => anyhow::bail!(
                "cannot + {lhs} and {rhs} — operands must be two Ints, two Floats, two Strs, or two Lists"
            ),
            BinOp::Lt | BinOp::Gt => {
                anyhow::bail!("cannot compare {lhs} and {rhs} — both must be Int or Float")
            }
            _ => {
                anyhow::bail!("cannot do arithmetic on {lhs} and {rhs} — both must be Int or Float")
            }
        }
    };
    let (left, right) = (*left, *right);
    Ok(match op {
        BinOp::Add => Value::Int(left.checked_add(right).context("integer overflow in +")?),
        BinOp::Sub => Value::Int(left.checked_sub(right).context("integer overflow in -")?),
        BinOp::Mul => Value::Int(left.checked_mul(right).context("integer overflow in *")?),
        BinOp::Div => {
            anyhow::ensure!(right != 0, "division by zero");
            Value::Int(left.checked_div(right).context("integer overflow in /")?)
        }
        BinOp::Mod => {
            anyhow::ensure!(right != 0, "modulo by zero");
            Value::Int(left.rem_euclid(right))
        }
        BinOp::Pow => {
            anyhow::ensure!(right >= 0, "negative exponent {right}");
            let exp = u32::try_from(right).context("exponent too large")?;
            Value::Int(left.checked_pow(exp).context("integer overflow in ^")?)
        }
        BinOp::Lt => boolean(left < right),
        BinOp::Gt => boolean(left > right),
        BinOp::Eq => unreachable!("handled above"),
    })
}

/// Structural equality across value kinds; differing kinds compare unequal.
pub(crate) fn value_eq(lhs: &Value, rhs: &Value) -> bool {
    match (lhs, rhs) {
        (Value::Int(left), Value::Int(right)) => left == right,
        (Value::Float(left), Value::Float(right)) => left == right,
        (Value::Str(left), Value::Str(right)) => left == right,
        (Value::Unit, Value::Unit) => true,
        (Value::Ctor(left), Value::Ctor(right)) => left == right,
        (Value::Tagged(left, lp), Value::Tagged(right, rp)) => left == right && value_eq(lp, rp),
        // A nullary tag and its applied-Unit form are the same value.
        (Value::Ctor(tag), Value::Tagged(other, payload))
        | (Value::Tagged(other, payload), Value::Ctor(tag)) => {
            tag == other && matches!(**payload, Value::Unit)
        }
        (Value::List(left), Value::List(right)) => {
            left.len() == right.len() && left.iter().zip(right.iter()).all(|(a, b)| value_eq(a, b))
        }
        (Value::Record(left), Value::Record(right)) => record_eq(left, right),
        // Maps are equal as key→value sets: same size and every entry matches by
        // structural key + value, order-independent.
        (Value::Map(left), Value::Map(right)) => {
            left.len() == right.len()
                && left.iter().all(|(lk, lv)| {
                    right
                        .iter()
                        .find(|(rk, _)| value_eq(lk, rk))
                        .is_some_and(|(_, rv)| value_eq(lv, rv))
                })
        }
        // Sum types are equal when they admit the same multiset of variant
        // tags, regardless of order.
        (Value::Sum(left), Value::Sum(right)) => bijection(left, right, |a, b| a == b),
        _ => false,
    }
}

/// True when `left` and `right` have a one-to-one matching under `eq` — a true
/// bijection, so duplicates can't share a partner. O(n²), fine for small n.
fn bijection<T>(left: &[T], right: &[T], eq: impl Fn(&T, &T) -> bool) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut used = vec![false; right.len()];
    for item in left {
        let Some(idx) = right
            .iter()
            .enumerate()
            .position(|(idx, candidate)| !used[idx] && eq(item, candidate))
        else {
            return false;
        };
        used[idx] = true;
    }
    true
}

type Member = (Option<String>, Value);

/// Record equality respecting the "product is a set" model: labeled members
/// match by label regardless of order; unlabeled members match positionally
/// (an unlabeled product is an ordered tuple).
fn record_eq(left: &[Member], right: &[Member]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let unlabeled = |members: &[Member]| -> Vec<Value> {
        members
            .iter()
            .filter(|(label, _)| label.is_none())
            .map(|(_, v)| v.clone())
            .collect()
    };
    let left_pos = unlabeled(left);
    let right_pos = unlabeled(right);
    if left_pos.len() != right_pos.len()
        || !left_pos
            .iter()
            .zip(right_pos.iter())
            .all(|(a, b)| value_eq(a, b))
    {
        return false;
    }
    // Labeled members match by (label, value) under a true bijection, so
    // duplicate labels can't share a partner.
    let left_lab = labeled_members(left);
    let right_lab = labeled_members(right);
    bijection(&left_lab, &right_lab, |(ln, lv), (rn, rv)| {
        ln == rn && value_eq(lv, rv)
    })
}

fn labeled_members(members: &[Member]) -> Vec<(&str, &Value)> {
    members
        .iter()
        .filter_map(|(label, value)| label.as_deref().map(|name| (name, value)))
        .collect()
}

/// Comparisons yield the nullary sum constructors `True` / `False`, so they
/// compose with match like any other tag.
pub(crate) fn boolean(cond: bool) -> Value {
    Value::Tagged(
        if cond { "True" } else { "False" }.into(),
        Box::new(Value::Unit),
    )
}

/// `if cond { then } else { els }`. With a `pattern`, `cond` is a scrutinee
/// matched against the constructor pattern (binding its payload in `then`'s
/// scope); without one, `cond` must be a Bool. An absent, untaken `else` yields
/// Unit. Branches evaluate in a child scope so pattern bindings don't leak.
fn eval_if(
    cond: &Expr,
    pattern: Option<&Param>,
    then: &Expr,
    els: Option<&Expr>,
    env: &Env,
) -> anyhow::Result<Flow> {
    let scrutinee = value!(eval(cond, env));
    let taken = match pattern {
        // `if scrut is Pat { … }` — match and bind in a fresh scope.
        Some(param) => {
            let branch = env.child();
            if bind_param(param, &scrutinee, &branch).is_some() {
                return eval(then, &branch);
            }
            false
        }
        // Plain Bool condition.
        None => match &scrutinee {
            Value::Tagged(tag, _) | Value::Ctor(tag) if tag == "True" => true,
            Value::Tagged(tag, _) | Value::Ctor(tag) if tag == "False" => false,
            other => anyhow::bail!("`if` condition must be a Bool, found {other}"),
        },
    };
    if taken {
        return eval(then, env);
    }
    match els {
        Some(branch) => eval(branch, env),
        None => Ok(Flow::Value(Value::Unit)),
    }
}

/// `recv . rhs` — project a record member or a directory child by name;
/// otherwise reverse-apply (`recv` becomes the argument to `rhs`).
/// Project record member `name`, for the record-call path of UFCS.
pub(crate) fn project_member(receiver: &Value, name: &str) -> Option<Value> {
    match receiver {
        Value::Record(members) => members
            .iter()
            .find(|(label, _)| label.as_deref() == Some(name))
            .map(|(_, value)| value.clone()),
        _ => None,
    }
}

/// Build a UFCS argument: `recv` followed by the original argument(s). A
/// product argument is extended; anything else becomes a two-member product.
pub(crate) fn prepend_arg(receiver: Value, arg: Value) -> Value {
    match arg {
        Value::Record(mut members) => {
            members.insert(0, (None, receiver));
            Value::Record(members)
        }
        other => Value::Record(vec![(None, receiver), (None, other)]),
    }
}

fn eval_dot(recv: &Expr, rhs: &Expr, env: &Env) -> anyhow::Result<Flow> {
    let receiver = value!(eval(recv, env));
    dot_value(receiver, rhs, env)
}

/// `recv . rhs` with the receiver already evaluated: positional/labeled
/// projection, module-child resolution, else reverse-apply (`rhs(recv)`). Shared
/// by the tree-walker (`eval_dot`) and the VM (`Op::Dot`).
fn dot_value(receiver: Value, rhs: &Expr, env: &Env) -> anyhow::Result<Flow> {
    // `record.0` / `record.1` — positional projection by index.
    if let Expr::Int(index) = rhs
        && let Value::Record(members) = &receiver
    {
        let value = usize::try_from(*index)
            .ok()
            .and_then(|idx| members.get(idx))
            .map(|(_, value)| value.clone())
            .ok_or_else(|| anyhow::anyhow!("record has no member at index {index}"))?;
        return Ok(Flow::Value(value));
    }
    if let Expr::Var(label) | Expr::Tag(label) = rhs {
        match &receiver {
            // On a record, `.label` is projection. A missing field errors
            // rather than silently falling through to reverse-apply — that
            // fallthrough turned typos into stray function calls. Pipe a record
            // into a function with explicit application, `f(record)`.
            Value::Record(members) => {
                let value = members
                    .iter()
                    .find(|(name, _)| name.as_deref() == Some(label))
                    .map(|(_, value)| value.clone())
                    .ok_or_else(|| anyhow::anyhow!("record has no field {label}"))?;
                return Ok(Flow::Value(value));
            }
            // `dir.child` resolves a `.al` module or nested subdirectory.
            Value::Dir(path) => {
                let value = resolve_child(path, label, env, true)?
                    .ok_or_else(|| anyhow::anyhow!("no module {label} in {}", path.display()))?;
                return Ok(Flow::Value(value));
            }
            // Projecting a field off Unit is the common "bind-only module"
            // mistake — give a clear message instead of trying to pipe.
            Value::Unit => {
                anyhow::bail!(
                    "cannot read field {label} of () — a module with no trailing expression is Unit; add an export line"
                );
            }
            _ => {}
        }
    }
    apply(value!(eval(rhs, env)), receiver)
}

/// `recv.member(arg)` with `recv` and `arg` already evaluated: module member
/// Resolve a name like the `Var`/`Tag` eval arms: scope chain, then ambient; a
/// PascalCase name with no binding falls back to a bare constructor. Used by
/// UFCS dispatch (the method name) and the VM's `LoadVar`/`LoadTag` share this.
pub(crate) fn resolve_name(name: &str, env: &Env) -> anyhow::Result<Value> {
    if let Some(value) = env.get(name) {
        return Ok(value);
    }
    if let Some(value) = env.resolve_ambient(name)? {
        return Ok(value);
    }
    if name.starts_with(char::is_uppercase) {
        Ok(Value::Ctor(name.to_string()))
    } else {
        anyhow::bail!("unbound variable {name}")
    }
}

/// `try expr` on a sum value: if it occupies the *tail* variant (the last-
/// declared constructor of its sum), early-exit the enclosing function with the
/// whole value (a `Flow::Propagate`); otherwise unwrap the head payload.
/// Generalizes Err/None propagation to any sum's failure case — structurally,
/// by tail position, not by name.
pub(crate) fn eval_try(value: Value, env: &Env) -> anyhow::Result<Flow> {
    let tag = match &value {
        Value::Tagged(tag, _) | Value::Ctor(tag) => tag.clone(),
        other => anyhow::bail!("`try` expects a sum value, found {other}"),
    };
    if env.ctx.tail_tags.borrow().contains(&tag) {
        return Ok(Flow::Propagate(value));
    }
    // Non-tail: unwrap the payload (a bare constructor yields Unit).
    Ok(Flow::Value(match value {
        Value::Tagged(_, payload) => *payload,
        _ => Value::Unit,
    }))
}

/// Apply `head` to `arg`. This is the function-call boundary, so an early-exit
/// unwinding from the body (`Flow::Propagate`) stops here and becomes the
/// call's value — `ret` returns from *this* function, not its caller.
pub(crate) fn apply(head: Value, arg: Value) -> anyhow::Result<Flow> {
    match head {
        Value::Native(_, func) => Ok(Flow::Value(func(arg)?)),
        Value::Ctor(tag) => Ok(Flow::Value(Value::Tagged(tag, Box::new(arg)))),
        Value::Closure(arms, captured) => {
            for arm in arms.iter() {
                let Some(scope) = bind_arm(arm, &arg, &captured) else {
                    continue;
                };
                let _frame = DepthGuard::enter(&scope.ctx)?;
                // An early-exit from the body resolves to this call's value.
                return Ok(Flow::Value(match eval(&arm.body, &scope)? {
                    Flow::Value(value) | Flow::Propagate(value) => value,
                }));
            }
            anyhow::bail!("no matching case for argument {arg}")
        }
        Value::Bounded(arms, captured, bounds) => {
            for arm in arms.iter() {
                let Some(scope) = bind_arm(arm, &arg, &captured) else {
                    continue;
                };
                thread_dictionaries(arm, &bounds, &scope)?;
                let _frame = DepthGuard::enter(&scope.ctx)?;
                return Ok(Flow::Value(match eval(&arm.body, &scope)? {
                    Flow::Value(value) | Flow::Propagate(value) => value,
                }));
            }
            anyhow::bail!("no matching case for argument {arg}")
        }
        other => anyhow::bail!("cannot call {other} — not a function"),
    }
}

/// Resolve each `(var, trait)` bound to a concrete type — by the runtime kind of
/// an argument whose parameter is annotated with that var — look up the matching
/// dictionary, and bind its fields into the call scope. So a method call in the
/// body (`x.lt(y)`, which UFCS-desugars to `lt(x, y)`) finds `lt` in scope. This
/// is the Wadler-Blott implicit-dictionary pass, applied at the call boundary.
pub(crate) fn thread_dictionaries(
    arm: &Arm,
    bounds: &[(String, String)],
    scope: &Env,
) -> anyhow::Result<()> {
    for (var, trait_name) in bounds {
        // Find a parameter annotated with this type variable, and the runtime
        // kind of the value bound to it — that concrete type selects the impl.
        let type_name = arm
            .params
            .iter()
            .find(|param| matches!(param.ann.as_deref(), Some(Expr::Var(name)) if name == var))
            .and_then(|param| param.bind.as_ref())
            .and_then(|name| scope.get(name))
            .map(|value| value_kind(&value));
        let Some(type_name) = type_name else {
            continue; // unresolved here — a caller deeper in may pin it
        };
        let Some(dict) = scope.dict(trait_name, &type_name) else {
            anyhow::bail!(
                "no impl `{trait_name}({type_name})` in scope for bound `{var}: {trait_name}`"
            );
        };
        // Thread the dictionary's methods into the call scope.
        if let Value::Record(members) = dict {
            for (label, value) in members {
                if let Some(label) = label {
                    scope.set(label, value);
                }
            }
        }
    }
    Ok(())
}

/// The concrete type name of a value, for impl selection — mirrors `kind` for
/// primitives and reports a tagged value's sum is unknown here, so we use the
/// primitive/structural name.
fn value_kind(value: &Value) -> String {
    match value {
        Value::Int(_) => "Int",
        Value::Float(_) => "Float",
        Value::Str(_) => "Str",
        Value::Unit => "Unit",
        Value::List(_) => "List",
        Value::Map(_) => "Map",
        Value::Record(_) => "Record",
        Value::Closure(..) | Value::Bounded(..) | Value::Native(..) => "Fn",
        Value::Ctor(tag) | Value::Tagged(tag, _) => tag,
        Value::Sum(_) => "Type",
        Value::Dir(_) => "Module",
    }
    .to_string()
}

/// Register a top-level impl: if `expr` is `record: Trait(Type)`, store the
/// evaluated dictionary `value` under `(Trait, Type)`. The dictionary is keyed
/// by the runtime kind a bounded call will compute for its arguments.
pub(crate) fn register_impl(expr: &Expr, value: &Value, env: &Env) {
    let Expr::Ascribe(_, ty) = expr else {
        return;
    };
    let Expr::Apply(head, arg) = ty.as_ref() else {
        return;
    };
    let (Expr::Tag(trait_name), Expr::Tag(type_name)) = (head.as_ref(), arg.as_ref()) else {
        return;
    };
    if matches!(value, Value::Record(_)) {
        env.register_dict(trait_name.clone(), type_name.clone(), value.clone());
    }
}

/// Binds an arm against `arg`, returning the call scope on a match.
///
/// A single-parameter arm binds the whole argument. A multi-parameter arm
/// (`(a, b) -> ...`) destructures a product argument positionally — one
/// parameter per member. Returns None if any parameter's pattern fails to match.
pub(crate) fn bind_arm(arm: &Arm, arg: &Value, captured: &Env) -> Option<Env> {
    let scope = captured.child();
    match arm.params.as_slice() {
        // `() -> body` — nullary: accepts and ignores its argument.
        [] => {}
        [param] => bind_param(param, arg, &scope)?,
        params => {
            let Value::Record(members) = arg else {
                return None;
            };
            if members.len() != params.len() {
                return None;
            }
            for (param, (_, value)) in params.iter().zip(members.iter()) {
                bind_param(param, value, &scope)?;
            }
        }
    }
    Some(scope)
}

/// Match one parameter against one value, inserting its binding into `scope`.
/// An annotation (`tag`) is type-dispatch: against a tagged value it checks the
/// constructor and binds the payload; against a primitive it matches only when
/// the tag names that primitive's own kind (`Int`, `Str`, …). Returns None on a
/// mismatch, so a constructor arm like `n: Circle` does not swallow an `Int`.
/// Match `param` against `value`, binding into `scope`; returns whether it
/// matched. The VM's `IsPattern` op uses this for `if x is Pat`.
pub(crate) fn bind_param_public(param: &Param, value: &Value, scope: &Env) -> bool {
    bind_param(param, value, scope).is_some()
}

fn bind_param(param: &Param, value: &Value, scope: &Env) -> Option<()> {
    // Literal pattern (`"+" -> ...`, `0 -> ...`): match the value by equality,
    // bind nothing. A singleton member match, dual to a nullary constructor.
    if let Some(lit) = &param.lit {
        let lit_value = match lit {
            Expr::Int(n) => Value::Int(*n),
            Expr::Str(s) => Value::Str(s.clone()),
            _ => return None,
        };
        return value_eq(value, &lit_value).then_some(());
    }
    let bound = match (&param.tag, &param.bind, value) {
        // `n: Circle` — match the constructor, bind its payload.
        (Some(tag), Some(_), Value::Tagged(actual, payload)) if tag == actual => {
            (**payload).clone()
        }
        (Some(tag), Some(_), Value::Ctor(actual)) if tag == actual => Value::Unit,
        // `n: Int` against a primitive — matches only when the annotation names
        // the value's own primitive kind, binding the whole value.
        (Some(tag), Some(_), value) if !is_tagged(value) && primitive_matches(tag, value) => {
            value.clone()
        }
        // A type-hint annotation (from a parenthesized param list) that didn't
        // match a constructor or primitive kind is gradual — bind the value as-is.
        (Some(_), Some(_), value) if param.type_hint => value.clone(),
        (Some(_), Some(_), _) => return None,
        // `True` — nullary tag pattern, no binder. Matches a bare constructor
        // or a tag carrying Unit (e.g. comparison results), but NOT a tag with
        // a real payload — `Foo` does not match `Foo(42)`.
        (Some(tag), None, Value::Ctor(actual)) if tag == actual => Value::Unit,
        (Some(tag), None, Value::Tagged(actual, payload))
            if tag == actual && matches!(**payload, Value::Unit) =>
        {
            Value::Unit
        }
        // `Unit ->` matches the unit value, like `True ->` matches a True tag.
        (Some(tag), None, Value::Unit) if tag == "Unit" => Value::Unit,
        (Some(_), None, _) => return None,
        // `n` — catch-all.
        (None, _, value) => value.clone(),
    };
    if let Some(name) = &param.bind {
        scope.set(name.clone(), bound);
    }
    Some(())
}

/// Whether a value carries a constructor tag (so an arm annotation dispatches
/// on it rather than being an ignored type hint).
fn is_tagged(value: &Value) -> bool {
    matches!(value, Value::Tagged(..) | Value::Ctor(_))
}

/// Whether a primitive (non-tagged) value satisfies a type annotation `tag`.
/// `Char` is a single-char `Str`, so both `Str` and `Char` accept a string.
fn primitive_matches(tag: &str, value: &Value) -> bool {
    match value {
        Value::Int(_) => tag == "Int",
        Value::Float(_) => tag == "Float",
        Value::Str(text) => tag == "Str" || (tag == "Char" && text.chars().count() == 1),
        Value::Unit => tag == "Unit",
        Value::List(_) => tag == "List",
        Value::Record(_) => tag == "Record",
        Value::Closure(..) | Value::Native(..) => tag == "Fn",
        _ => false,
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Int(value) => write!(formatter, "{value}"),
            // `{value:?}` keeps a trailing `.0` (`2.0`, not `2`) so a float reads
            // distinctly from an Int.
            Value::Float(value) => write!(formatter, "{value:?}"),
            Value::Str(value) => write!(formatter, "{value:?}"),
            Value::Unit => write!(formatter, "()"),
            Value::Ctor(tag) => write!(formatter, "{tag}"),
            Value::Sum(tags) => write!(formatter, "{}", tags.join(" | ")),
            Value::Tagged(tag, payload) => match **payload {
                Value::Unit => write!(formatter, "{tag}"),
                _ => write!(formatter, "{tag} {payload}"),
            },
            Value::Closure(..) | Value::Bounded(..) => write!(formatter, "<fn>"),
            Value::Native(name, _) => write!(formatter, "<native {name}>"),
            Value::Dir(path) => write!(formatter, "<dir {}>", path.display()),
            Value::List(items) => {
                write!(formatter, "[")?;
                for (idx, value) in items.iter().enumerate() {
                    if idx > 0 {
                        write!(formatter, ", ")?;
                    }
                    write!(formatter, "{value}")?;
                }
                write!(formatter, "]")
            }
            Value::Record(members) => {
                write!(formatter, "(")?;
                for (idx, (label, value)) in members.iter().enumerate() {
                    if idx > 0 {
                        write!(formatter, ", ")?;
                    }
                    match label {
                        Some(name) => write!(formatter, "{name} = {value}")?,
                        None => write!(formatter, "{value}")?,
                    }
                }
                write!(formatter, ")")
            }
            // `Map{k = v, …}` — distinct from a record's `(…)`.
            Value::Map(entries) => {
                write!(formatter, "Map{{")?;
                for (idx, (key, value)) in entries.iter().enumerate() {
                    if idx > 0 {
                        write!(formatter, ", ")?;
                    }
                    write!(formatter, "{key} = {value}")?;
                }
                write!(formatter, "}}")
            }
        }
    }
}
