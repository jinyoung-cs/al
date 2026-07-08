//! The runtime environment: the lexical scope chain (`Env`/`Scope`), the
//! run-shared context (`Ctx` — root scope, module cache, trait-impl and
//! tail-tag registries, recursion depth), and filesystem module resolution
//! (`resolve_child`/`load_module`/pod lookup). The evaluator (`crate::runtime::eval`)
//! drives these; the data it produces lives in `crate::runtime::value`.

use std::collections::HashMap;
use std::rc::Rc;

use anyhow::Context as _;

use crate::runtime::eval::eval_source;
use crate::runtime::value::Value;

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

/// Maximum call nesting before bailing rather than overflowing the native
/// stack. Both backends share this constant so they hit the guard identically.
const MAX_DEPTH: usize = 50_000;

/// A call-depth guard: entering a call bumps the shared depth counter (via
/// `Env::enter_call`, erroring past `MAX_DEPTH`); dropping it decrements. Holds
/// an `Env` (cheap `Rc` clones). Both backends run closure bodies under it, so
/// they hit the recursion bound identically.
pub(crate) struct CallGuard(Env);

impl Drop for CallGuard {
    fn drop(&mut self) {
        let depth = self.0.ctx.depth.get();
        self.0.ctx.depth.set(depth - 1);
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

    /// Register a sum's tail (last) variant — the `try` exit case. Idempotent.
    pub(crate) fn register_tail(&self, tag: &str) {
        self.ctx.tail_tags.borrow_mut().insert(tag.to_string());
    }

    /// Whether `tag` is a registered tail variant (a `try` exit case).
    pub(crate) fn is_tail(&self, tag: &str) -> bool {
        self.ctx.tail_tags.borrow().contains(tag)
    }

    /// Register a trait dictionary under `(trait, type)`, e.g. `int_ord` as the
    /// `Ord(Int)`. A bounded call resolves dictionaries from here.
    pub(crate) fn register_dict(&self, trait_name: String, type_name: String, dict: Value) {
        self.ctx
            .impls
            .borrow_mut()
            .insert((trait_name, type_name), dict);
    }

    /// Look up the registered dictionary for `(trait, type)`.
    pub(crate) fn dict(&self, trait_name: &str, type_name: &str) -> Option<Value> {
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

    /// Resolve a name against the directory chain: the current file's directory,
    /// then each ancestor up to and including the project root — the directory
    /// analogue of the lexical scope chain. Both sibling `.al` files and
    /// subdirectories resolve at every level *within the project*, so a project
    /// freely organizes its own code into folders (`lex/`, `parse/`). External
    /// pods like `std` live *outside* the project tree and are reached only via
    /// the prelude — al stays dumb about dependencies, not about its own code.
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
