//! ALDA — the al static analyzer (`alda check`). A gradual, bidirectional type
//! checker today; a full linter eventually.
//!
//! Gradual: an `Unknown` type is compatible with everything, so untyped code
//! type-checks and only concrete contradictions (`1 + "hi"`, `x = "s": Int`)
//! are reported. The checker is a separate pass; it never blocks the dynamic
//! runtime. Inference is local — annotations are the source of concrete types,
//! type variables unify per call site, and everything else flows from literals
//! and operators.

use crate::ast::BinOp;
use crate::ast::Expr;

/// A gradual type. `Unknown` is the dynamic type — compatible with anything.
#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    Unknown,
    Int,
    Float,
    Str,
    Bool,
    Unit,
    List(Box<Type>),
    /// A function from one (possibly product) argument to a result. Built from a
    /// single-arm lambda and from `(A) -> B` annotations; unified at call sites.
    Fn(Box<Type>, Box<Type>),
    /// A record: labeled members (order-independent) and positional members.
    Record(Vec<(Option<String>, Type)>),
    /// A nominal/declared type referenced by name — sums, brands, user types.
    Named(String),
    /// A type variable — a PascalCase name in type position that names no
    /// declared type (`A` in `(x: A)`). A fresh, universally-quantified slot,
    /// resolved per call site by unification.
    Var(String),
}

impl std::fmt::Display for Type {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Type::Unknown => formatter.write_str("?"),
            Type::Int => formatter.write_str("Int"),
            Type::Float => formatter.write_str("Float"),
            Type::Str => formatter.write_str("Str"),
            Type::Bool => formatter.write_str("Bool"),
            Type::Unit => formatter.write_str("Unit"),
            Type::List(inner) => write!(formatter, "List({inner})"),
            Type::Fn(arg, ret) => write!(formatter, "{arg} -> {ret}"),
            Type::Named(name) | Type::Var(name) => formatter.write_str(name),
            Type::Record(members) => {
                formatter.write_str("(")?;
                for (idx, (label, ty)) in members.iter().enumerate() {
                    if idx > 0 {
                        formatter.write_str(", ")?;
                    }
                    match label {
                        Some(name) => write!(formatter, "{name}: {ty}")?,
                        None => write!(formatter, "{ty}")?,
                    }
                }
                formatter.write_str(")")
            }
        }
    }
}

/// Gradual compatibility — the consistency relation. `Unknown` is compatible
/// with anything (that is what makes the system gradual); otherwise equality is
/// structural for composites and nominal for `Named`.
pub fn compatible(left: &Type, right: &Type) -> bool {
    match (left, right) {
        (Type::Unknown, _) | (_, Type::Unknown) => true,
        // A type variable is an unresolved slot — compatible with anything until
        // unification pins it. Two distinct vars are still consistent.
        (Type::Var(_), _) | (_, Type::Var(_)) => true,
        // A Named type is nominal but, without a declaration table, its
        // underlying representation is unknown — so it stays gradually
        // compatible (a brand like `Circle = Int` may be used arithmetically).
        // Two *different* Named types are still incompatible (handled below).
        (Type::Named(a), Type::Named(b)) => a == b,
        (Type::Named(_), _) | (_, Type::Named(_)) => true,
        (Type::Int, Type::Int)
        | (Type::Float, Type::Float)
        | (Type::Str, Type::Str)
        | (Type::Bool, Type::Bool)
        | (Type::Unit, Type::Unit) => true,
        (Type::List(a), Type::List(b)) => compatible(a, b),
        (Type::Fn(a1, r1), Type::Fn(a2, r2)) => compatible(a1, a2) && compatible(r1, r2),
        (Type::Record(a), Type::Record(b)) => records_compatible(a, b),
        _ => false,
    }
}

type Member = (Option<String>, Type);

/// A variable-to-type substitution, accumulated by unification at a call site.
type Subst = std::collections::HashMap<String, Type>;

/// Unify `param` (which may contain type variables) against a concrete `arg`,
/// recording variable bindings in `subst`. Best-effort and gradual: `Unknown`
/// and unresolvable shapes succeed silently — this drives inference, not errors
/// (mismatches are reported by `compatible` at the call site).
fn unify(param: &Type, arg: &Type, subst: &mut Subst) {
    match (param, arg) {
        (Type::Var(name), _) if !matches!(arg, Type::Var(_) | Type::Unknown) => {
            subst.insert(name.clone(), arg.clone());
        }
        (Type::List(p), Type::List(a)) => unify(p, a, subst),
        (Type::Fn(pa, pr), Type::Fn(aa, ar)) => {
            unify(pa, aa, subst);
            unify(pr, ar, subst);
        }
        (Type::Record(ps), Type::Record(as_)) if ps.len() == as_.len() => {
            for ((_, p), (_, a)) in ps.iter().zip(as_) {
                unify(p, a, subst);
            }
        }
        _ => {}
    }
}

/// Replace any type variables in `ty` with their bindings from `subst`.
fn apply_subst(ty: &Type, subst: &Subst) -> Type {
    match ty {
        Type::Var(name) => subst.get(name).cloned().unwrap_or_else(|| ty.clone()),
        Type::List(inner) => Type::List(Box::new(apply_subst(inner, subst))),
        Type::Fn(arg, ret) => Type::Fn(
            Box::new(apply_subst(arg, subst)),
            Box::new(apply_subst(ret, subst)),
        ),
        Type::Record(members) => Type::Record(
            members
                .iter()
                .map(|(label, ty)| (label.clone(), apply_subst(ty, subst)))
                .collect(),
        ),
        _ => ty.clone(),
    }
}

/// Records compatible as sets when both sides are fully labeled (match by
/// label, order-independent); otherwise positionally (same arity, pairwise
/// compatible). The positional fallback keeps gradual checks lenient when one
/// side is a positional parameter list and the other carries shorthand labels.
fn records_compatible(left: &[Member], right: &[Member]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let all_labeled = |members: &[Member]| members.iter().all(|(label, _)| label.is_some());
    if all_labeled(left) && all_labeled(right) {
        return left.iter().all(|(label, ty)| {
            right
                .iter()
                .find(|(other, _)| other == label)
                .is_some_and(|(_, other_ty)| compatible(ty, other_ty))
        });
    }
    left.iter()
        .zip(right)
        .all(|((_, a), (_, b))| compatible(a, b))
}

/// An accumulated type error, with a human-readable message. (No spans yet —
/// the lexer doesn't carry positions; messages name the offending types.)
#[derive(Debug)]
pub struct TypeError(pub String);

/// Check a program, returning all type errors found (empty = clean). Every
/// bound function must annotate its parameters and return type — al is a
/// dictator on style, so full annotation is the law, not an opt-in. (Anonymous
/// lambdas are exempt; their types are contextual.)
pub fn check_program(stmts: &[Expr]) -> Vec<TypeError> {
    let mut checker = Checker {
        block_depth: 0,
        scope: Vec::new(),
        variant_of: std::collections::HashMap::new(),
        head_payload: std::collections::HashMap::new(),
        declared_types: std::collections::HashSet::new(),
        impls: std::collections::HashMap::new(),
        bounds: std::collections::HashMap::new(),
        errors: Vec::new(),
    };
    checker.push_frame();
    // Pre-pass: register sum declarations (constructor -> sum) and trait impls
    // (`value: Ord(Int)` -> the canonical Ord-for-Int), so both forward and
    // backward references resolve and coherence can be enforced.
    for stmt in stmts {
        checker.register_sum(stmt);
        checker.register_impl(stmt);
    }
    for stmt in stmts {
        checker.check_stmt(stmt);
    }
    checker.errors
}

struct Checker {
    /// Block nesting depth — 0 at the top level. Trait impls are top-level only,
    /// so an impl-shaped binding at depth > 0 is rejected.
    block_depth: usize,
    /// A stack of scope frames mapping names to their inferred types.
    scope: Vec<std::collections::HashMap<String, Type>>,
    /// Variant-tag -> owning sum type name, from `Shape = circle | square`.
    variant_of: std::collections::HashMap<String, String>,
    /// Sum type name -> its head variant's payload type, from a typed sum decl
    /// (`Result = ok: T | err: E` records `Result -> T`). `try` on a value of
    /// that sum unwraps the head, so this is the type it yields.
    head_payload: std::collections::HashMap<String, Type>,
    /// PascalCase names bound to a declared type (sums, and the built-in
    /// primitives). A PascalCase name in type position that is NOT here is a
    /// type variable; a declared one is that concrete type.
    declared_types: std::collections::HashSet<String>,
    /// Registered trait impls: `(trait, type) -> impl binding name`. Populated
    /// from `value: Trait(Type)` ascriptions; a second entry for the same key is
    /// an overlap (coherence) error.
    impls: std::collections::HashMap<(String, String), String>,
    /// Bounds carried by a bound function name: `fn -> [(var, trait)]`, so a
    /// call site can require a registered impl for the type the var resolves to.
    bounds: std::collections::HashMap<String, Vec<(String, String)>>,
    errors: Vec<TypeError>,
}

impl Checker {
    fn push_frame(&mut self) {
        self.scope.push(std::collections::HashMap::new());
    }

    fn pop_frame(&mut self) {
        self.scope.pop();
    }

    fn bind(&mut self, name: &str, ty: Type) {
        if let Some(frame) = self.scope.last_mut() {
            frame.insert(name.to_string(), ty);
        }
    }

    fn lookup(&self, name: &str) -> Option<Type> {
        self.scope
            .iter()
            .rev()
            .find_map(|frame| frame.get(name).cloned())
    }

    fn error(&mut self, message: String) {
        self.errors.push(TypeError(message));
    }

    /// Record a `Name = A | B | ...` sum declaration, mapping each variant tag
    /// to the declared type name. A variant declared in two sums is flagged.
    fn register_sum(&mut self, stmt: &Expr) {
        let Expr::Bind(name, _, value) = stmt else {
            return;
        };
        let Expr::Sum(variants) = value.as_ref() else {
            return;
        };
        self.declared_types.insert(name.clone());
        for (index, variant) in variants.iter().enumerate() {
            // `ok: t` carries a payload type, bare `true` carries none (Unit).
            let payload = variant
                .payload
                .as_ref()
                .map(|ann| self.type_of_annotation(ann));
            if let Some(existing) = self.variant_of.get(&variant.tag) {
                if existing != name {
                    self.error(format!(
                        "constructor `{}` declared in both `{existing}` and `{name}`",
                        variant.tag
                    ));
                }
            } else {
                self.variant_of.insert(variant.tag.clone(), name.clone());
            }
            // The head (first) variant's payload is what `try` unwraps to.
            if index == 0
                && let Some(payload) = payload
            {
                self.head_payload.insert(name.clone(), payload);
            }
        }
    }

    /// The type a constructor tag produces: its declared sum if known, else
    /// Unknown — an unregistered constructor (e.g. declared in another module
    /// the single-file checker can't see) stays gradual rather than minting a
    /// distinct nominal type that would spuriously clash.
    fn tag_type(&self, tag: &str) -> Type {
        match self.variant_of.get(tag) {
            Some(sum) => Type::Named(sum.clone()),
            None => Type::Unknown,
        }
    }

    /// Register a trait impl from a top-level `name = record: Trait(Type)`. The
    /// trailing ascription names the canonical impl for `(Trait, Type)`. A second
    /// impl for the same pair is an overlap — the coherence error. Impls are
    /// **top-level only** (this pre-pass runs over top-level statements), so the
    /// impl set is a finite, statically-knowable list; a nested impl-shaped
    /// ascription is rejected in `infer`. The orphan rule (an impl must live with
    /// the trait or the type) needs the cross-module graph and stays deferred.
    fn register_impl(&mut self, stmt: &Expr) {
        let Expr::Bind(name, _, value) = stmt else {
            return;
        };
        let Some((trait_name, type_name)) = impl_shape(value) else {
            return;
        };
        let key = (trait_name.clone(), type_name.clone());
        if let Some(existing) = self.impls.get(&key) {
            self.error(format!(
                "overlapping impls for `{trait_name}({type_name})`: `{existing}` and `{name}`"
            ));
        } else {
            self.impls.insert(key, name.clone());
        }
    }

    /// For a bounded callee, require a registered impl for the concrete type
    /// each bound variable resolved to at this call. A variable still unresolved
    /// (Unknown, or another variable) stays gradual — the bound rides along to
    /// wherever it is eventually pinned.
    fn require_impls(&mut self, callee: &str, subst: &Subst) {
        let Some(bounds) = self.bounds.get(callee).cloned() else {
            return;
        };
        for (var, trait_name) in bounds {
            let Some(ty) = subst.get(&var) else {
                continue;
            };
            let type_name = match ty {
                Type::Int => "Int",
                Type::Str => "Str",
                Type::Bool => "Bool",
                Type::Unit => "Unit",
                Type::Named(name) => name,
                _ => continue,
            };
            if !self
                .impls
                .contains_key(&(trait_name.clone(), type_name.to_string()))
            {
                self.error(format!(
                    "no impl `{trait_name}({type_name})` for the call to `{callee}` (required by `{var}: {trait_name}`)"
                ));
            }
        }
    }

    fn check_stmt(&mut self, stmt: &Expr) {
        match stmt {
            Expr::Bind(name, annotation, value) => {
                // Trait impls are top-level only: an impl-shaped binding inside a
                // block can't be registered (the impl set must be statically
                // knowable), so reject it rather than silently ignore it.
                if self.block_depth > 0
                    && let Some((trait_name, type_name)) = impl_shape(value)
                {
                    self.error(format!(
                        "impl `{trait_name}({type_name})` (binding `{name}`) must be a top-level item, not nested in a block"
                    ));
                }
                // A constrained function `fn & a: Ord` wraps the lambda in a
                // `Bound`; record its constraints under the binding name so call
                // sites can require an impl, and see through it for strict checks.
                let (value, value_bounds) = match value.as_ref() {
                    Expr::Bound(inner, bounds) => (inner.as_ref(), bounds.as_slice()),
                    other => (other, &[][..]),
                };
                if !value_bounds.is_empty() {
                    let vars = signature_vars(value);
                    for (var, trait_name) in value_bounds {
                        if !vars.contains(var) {
                            self.error(format!(
                                "constraint `{var}: {trait_name}` bounds a type variable not in the signature"
                            ));
                        }
                    }
                    self.bounds.insert(name.clone(), value_bounds.to_vec());
                }
                // A function binding must annotate every parameter and its return
                // type — al's style law. A lambda with at least one parameter is a
                // function; its body must be ascribed (`-> body: Ret`).
                if let Expr::Lambda(arm) = value {
                    for param in &arm.params {
                        // A param is annotated if it carries a type expression
                        // (`ann`) — `n: Int`, `xs: List(a)`, `f: (a) -> b`.
                        if param.bind != "_" && param.ann.is_none() {
                            self.error(format!(
                                "bound function `{name}`: parameter `{}` needs a type annotation",
                                param.bind
                            ));
                        }
                    }
                    if !arm.params.is_empty() && !matches!(arm.body.as_ref(), Expr::Ascribe(..)) {
                        self.error(format!(
                            "bound function `{name}`: needs a return-type annotation (`-> body: Type`)"
                        ));
                    }
                }
                let inferred = self.infer(value);
                if let Some(annotation) = annotation {
                    let declared = self.type_of_annotation(annotation);
                    if !compatible(&declared, &inferred) {
                        self.error(format!(
                            "binding `{name}`: declared {declared} but value is {inferred}"
                        ));
                    }
                    self.bind(name, declared);
                } else {
                    self.bind(name, inferred);
                }
            }
            other => {
                self.infer(other);
            }
        }
    }

    /// Infer a (gradual) type for an expression, recording any errors found.
    fn infer(&mut self, expr: &Expr) -> Type {
        match expr {
            // `value : Type` — verify the value is compatible, return the
            // declared type (ascription pins the type going forward).
            Expr::Ascribe(value, ty) => {
                let declared = self.type_of_annotation(ty);
                let actual = self.infer(value);
                if !compatible(&declared, &actual) {
                    self.error(format!(
                        "ascription: value is {actual} but annotated {declared}"
                    ));
                }
                declared
            }
            Expr::Int(_) => Type::Int,
            Expr::Float(_) => Type::Float,
            Expr::Str(_) => Type::Str,
            Expr::Unit => Type::Unit,
            // A bound name; a bare/nullary constructor (`none`, `true`) resolves
            // to its declared sum type when it isn't otherwise bound.
            Expr::Var(name) => self.lookup(name).unwrap_or_else(|| self.tag_type(name)),
            Expr::Tag(tag) => self.tag_type(tag),
            Expr::Neg(inner) => {
                let ty = self.infer(inner);
                match ty {
                    Type::Int | Type::Float => ty,
                    Type::Unknown | Type::Var(_) | Type::Named(_) => Type::Unknown,
                    other => {
                        self.error(format!("cannot negate {other} — not a number"));
                        Type::Unknown
                    }
                }
            }
            Expr::Bin(op, lhs, rhs) => self.infer_bin(*op, lhs, rhs),
            Expr::List(items) => {
                let mut element = Type::Unknown;
                for item in items {
                    let ty = self.infer(item);
                    if element == Type::Unknown {
                        element = ty;
                    } else if !compatible(&element, &ty) {
                        self.error(format!("list elements differ: {element} vs {ty}"));
                    }
                }
                Type::List(Box::new(element))
            }
            Expr::Record(fields) => Type::Record(
                fields
                    .iter()
                    .map(|field| (field.label.clone(), self.infer(&field.value)))
                    .collect(),
            ),
            // Blocks introduce a scope; the value is the last statement. Bindings
            // here are nested (block_depth > 0), so an impl-shaped one is rejected.
            Expr::Block(stmts) => {
                self.push_frame();
                self.block_depth += 1;
                let mut last = Type::Unit;
                for stmt in stmts {
                    match stmt {
                        Expr::Bind(..) => self.check_stmt(stmt),
                        other => last = self.infer(other),
                    }
                }
                self.block_depth -= 1;
                self.pop_frame();
                last
            }
            Expr::Lambda(arm) => {
                self.push_frame();
                let param_ty = self.bind_params(&arm.params);
                let body_ty = self.infer(&arm.body);
                self.pop_frame();
                Type::Fn(Box::new(param_ty), Box::new(body_ty))
            }
            Expr::Apply(head, arg) => {
                let arg_ty = self.infer(arg);
                // Applying a constructor (`ok(5)`) yields its sum type.
                if let Expr::Var(tag) = head.as_ref()
                    && self.variant_of.contains_key(tag)
                {
                    return self.tag_type(tag);
                }
                match self.infer(head) {
                    Type::Fn(param, ret) => {
                        if !compatible(&param, &arg_ty) {
                            self.error(format!(
                                "argument type {arg_ty} does not match parameter type {param}"
                            ));
                        }
                        // Resolve the function's type variables from this call's
                        // argument, then substitute into the return — so
                        // `id(5): Int`, `id("hi"): Str`, locally per call.
                        let mut subst = Subst::new();
                        unify(&param, &arg_ty, &mut subst);
                        // If the callee is a bounded function, require a
                        // registered impl for the concrete type each bound
                        // variable resolved to (`min(3,5)` needs `Ord(Int)`).
                        if let Expr::Var(callee) = head.as_ref() {
                            self.require_impls(callee, &subst);
                        }
                        apply_subst(&ret, &subst)
                    }
                    // Applying a record to a value is sum elimination (match):
                    // the record is a set of handlers, dispatched by the value's
                    // variant. Its result type is gradual (handlers may disagree
                    // on brand). This is what `x |> handlers` and `x.(handlers)`
                    // both desugar to.
                    Type::Record(_) => Type::Unknown,
                    // Stay callable for the gradual cases: `Unknown`, a bare type
                    // variable (type not pinned yet), and any `Named` type — a
                    // nominal brand whose representation is unknown, so it may be
                    // a function (std annotates function params as `Fn`). Only a
                    // known non-function (Int, Str, a list) is an error.
                    Type::Unknown | Type::Var(_) | Type::Named(_) => Type::Unknown,
                    other => {
                        self.error(format!(
                            "cannot call a value of type {other} — not a function"
                        ));
                        Type::Unknown
                    }
                }
            }
            Expr::Dot(recv, rhs) => {
                let recv_ty = self.infer(recv);
                // `recv.label` on a known record projects the field's type; a
                // missing field is an error. On anything else (UFCS pipe, an
                // unknown receiver) it stays gradual — `xs.map(f)` is sugar for
                // `map(xs, f)`, resolved at the call, not here.
                if let (Type::Record(fields), Expr::Var(label) | Expr::Tag(label)) =
                    (&recv_ty, rhs.as_ref())
                {
                    return match fields
                        .iter()
                        .find(|(name, _)| name.as_deref() == Some(label))
                    {
                        Some((_, ty)) => ty.clone(),
                        None => {
                            self.error(format!("no field `{label}` on record {recv_ty}"));
                            Type::Unknown
                        }
                    };
                }
                self.infer(rhs);
                Type::Unknown
            }
            Expr::Try(inner) => {
                // `try expr` unwraps a sum's head (or exits on its tail variant),
                // so the operand must be a sum. A `Named` type is a declared sum
                // and a constructor types as its sum, so both pass; `Unknown`/`Var`
                // stay gradual. A plain scalar/record is an error. When the sum
                // declared a typed head payload (`Result = ok: t | err: e`), the
                // unwrapped value has that type; otherwise it stays gradual.
                let inner_ty = self.infer(inner);
                match &inner_ty {
                    Type::Named(sum) => {
                        self.head_payload.get(sum).cloned().unwrap_or(Type::Unknown)
                    }
                    Type::Unknown | Type::Var(_) => Type::Unknown,
                    other => {
                        self.error(format!("`try` expects a sum value, found {other}"));
                        Type::Unknown
                    }
                }
            }
            // `ret expr` early-returns; its own type is irrelevant here (it never
            // yields a value locally), but recurse so nested errors surface.
            Expr::Ret(value) => {
                self.infer(value);
                Type::Unknown
            }
            Expr::If {
                cond,
                pattern,
                then,
                els,
            } => self.infer_if(cond, pattern.as_ref(), then, els.as_deref()),
            Expr::Sum(_) => Type::Unknown,
            Expr::Bind(..) => {
                self.check_stmt(expr);
                Type::Unit
            }
            // A constrained function `fn & a: Ord`: each bounded variable must
            // appear in the signature (a bound on an absent variable is a typo).
            // The inner function's type is inferred transparently.
            Expr::Bound(inner, bounds) => {
                let vars = signature_vars(inner);
                for (var, trait_name) in bounds {
                    if !vars.contains(var) {
                        self.error(format!(
                            "constraint `{var}: {trait_name}` bounds a type variable not in the signature"
                        ));
                    }
                }
                self.infer(inner)
            }
        }
    }

    /// Type an `if`. A plain condition must be Bool; an `is`-pattern condition
    /// is a sum (gradual) and binds its payload in the `then` branch. Both
    /// branches must agree on a concrete result type; the `if`'s type is that
    /// (or Unknown when there's no `else`, since the untaken path yields Unit).
    fn infer_if(
        &mut self,
        cond: &Expr,
        pattern: Option<&crate::ast::Pattern>,
        then: &Expr,
        els: Option<&Expr>,
    ) -> Type {
        let cond_ty = self.infer(cond);
        match pattern {
            None => self.require(&cond_ty, &Type::Bool, "`if` condition"),
            // `is variant(binder)` binds the payload; without payload-typed sums
            // the binder is gradual, so register it as Unknown in the branch scope.
            Some(pattern) => {
                if let Some(bind) = &pattern.bind {
                    self.bind(bind, Type::Unknown);
                }
            }
        }
        let then_ty = self.infer(then);
        match els {
            None => Type::Unknown,
            Some(branch) => {
                let els_ty = self.infer(branch);
                let gradual =
                    |ty: &Type| matches!(ty, Type::Unknown | Type::Var(_) | Type::Named(_));
                if !gradual(&then_ty) && !gradual(&els_ty) && !compatible(&then_ty, &els_ty) {
                    self.error(format!(
                        "`if` branches disagree on result type: {then_ty} vs {els_ty}"
                    ));
                }
                if gradual(&then_ty) { els_ty } else { then_ty }
            }
        }
    }

    /// Bind a lambda arm's parameters into the current frame and return the
    /// parameter type: a lone param's type, or a positional product for several.
    fn bind_params(&mut self, params: &[crate::ast::Param]) -> Type {
        let types: Vec<Type> = params
            .iter()
            .map(|param| match &param.ann {
                Some(ann) => self.type_of_annotation(ann),
                None => Type::Unknown,
            })
            .collect();
        for (param, ty) in params.iter().zip(&types) {
            self.bind(&param.bind, ty.clone());
        }
        match types.as_slice() {
            [] => Type::Unit,
            [single] => single.clone(),
            many => Type::Record(many.iter().map(|ty| (None, ty.clone())).collect()),
        }
    }

    fn infer_bin(&mut self, op: BinOp, lhs: &Expr, rhs: &Expr) -> Type {
        let left = self.infer(lhs);
        let right = self.infer(rhs);
        // A numeric operand is Int, Float, or gradual (Unknown, a type variable,
        // or a `Named` brand whose representation is unknown — e.g. std's `A`).
        // Arithmetic and `< >` work on either numeric type, preserving the
        // concrete one.
        let numeric = |ty: &Type| {
            matches!(
                ty,
                Type::Int | Type::Float | Type::Unknown | Type::Var(_) | Type::Named(_)
            )
        };
        let concrete = |a: &Type, b: &Type| {
            if *a == Type::Unknown {
                b.clone()
            } else {
                a.clone()
            }
        };
        match op {
            // `+` is overloaded: numeric + numeric, Str+Str, List+List.
            BinOp::Add => {
                if !compatible(&left, &right)
                    || !(numeric(&left) || matches!(left, Type::Str | Type::List(_)))
                {
                    self.error(format!("cannot + {left} and {right}"));
                    return Type::Unknown;
                }
                concrete(&left, &right)
            }
            BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Pow => {
                if !numeric(&left) || !numeric(&right) || !compatible(&left, &right) {
                    self.error(format!(
                        "arithmetic on {left} and {right} — both must be Int or Float"
                    ));
                    return Type::Unknown;
                }
                concrete(&left, &right)
            }
            BinOp::Lt | BinOp::Gt => {
                if !numeric(&left) || !numeric(&right) || !compatible(&left, &right) {
                    self.error(format!(
                        "comparison of {left} and {right} — both must be Int or Float"
                    ));
                }
                Type::Bool
            }
            // `==` is structural over any matching kinds.
            BinOp::Eq => {
                if !compatible(&left, &right) {
                    self.error(format!(
                        "cannot compare {left} and {right} — different types"
                    ));
                }
                Type::Bool
            }
        }
    }

    /// Record an error if `actual` is not compatible with `expected`.
    fn require(&mut self, actual: &Type, expected: &Type, context: &str) {
        if !compatible(actual, expected) {
            self.error(format!("{context}: expected {expected}, found {actual}"));
        }
    }

    /// Interpret a type annotation expression as a `Type`. A name in type
    /// position obeys the casing law: PascalCase is a type (a known primitive, a
    /// declared sum, else a fresh type variable); lowercase is a value name,
    /// which is illegal here — a type annotation may not name a value.
    fn type_of_annotation(&mut self, expr: &Expr) -> Type {
        match expr {
            Expr::Tag(name) => self.named_type(name),
            Expr::Var(name) => {
                self.error(format!(
                    "type annotation names a value `{name}` — types are PascalCase"
                ));
                Type::Unknown
            }
            // Applied type constructor: `List(A)`, `Map(K, V)`. `List` is the
            // built-in container with a dedicated `Type::List`; others stay
            // nominal (the element types still recurse for nested annotations).
            Expr::Apply(head, arg) => match head.as_ref() {
                Expr::Tag(name) if name == "List" => {
                    Type::List(Box::new(self.type_of_annotation(arg)))
                }
                Expr::Tag(name) => Type::Named(name.clone()),
                _ => Type::Unknown,
            },
            // A function-type annotation `(A) -> B`, parsed as a lambda: the
            // param annotation is the argument type, the body the result type.
            Expr::Lambda(arm) => {
                let arg = match arm.params.as_slice() {
                    [param] => match param.ann.as_deref() {
                        Some(ann) => self.type_of_annotation(ann),
                        None => Type::Unknown,
                    },
                    _ => Type::Unknown,
                };
                let ret = self.type_of_annotation(&arm.body);
                Type::Fn(Box::new(arg), Box::new(ret))
            }
            // `A | B | ...` — a sum; without a name we treat it as Unknown for
            // now (nominal sums are named at their binding site).
            Expr::Sum(_) => Type::Unknown,
            // `A, B` product annotation.
            Expr::Record(fields) => Type::Record(
                fields
                    .iter()
                    .map(|field| {
                        let value = self.type_of_annotation(&field.value);
                        (field.label.clone(), value)
                    })
                    .collect(),
            ),
            _ => Type::Unknown,
        }
    }

    /// Resolve a PascalCase name in type position: a known primitive, then a
    /// declared sum (`Named`), else a fresh type variable. `Fn`/`Type` are known
    /// opaque types (function values, the kind of types), not variables.
    fn named_type(&self, name: &str) -> Type {
        match name {
            "Int" => Type::Int,
            "Float" => Type::Float,
            "Str" => Type::Str,
            "Bool" => Type::Bool,
            "Char" => Type::Str,
            "Unit" => Type::Unit,
            "Fn" | "Type" => Type::Named(name.to_string()),
            _ if self.declared_types.contains(name) => Type::Named(name.to_string()),
            _ => Type::Var(name.to_string()),
        }
    }
}

/// The concrete type name of an impl's type argument (`Int` in `Ord(Int)`).
/// Only a PascalCase tag is a concrete impl target; a lowercase variable
/// (`Ord(a)`) is a generic shape, not a registerable impl.
fn type_arg_name(arg: &Expr) -> Option<String> {
    match arg {
        Expr::Tag(name) => Some(name.clone()),
        _ => None,
    }
}

/// If `value` is an impl — a *record* ascribed to a trait type `Trait(Type)`
/// with a concrete type argument — return `(trait, type)`. Only a record value
/// is an impl: `xs = [..]: List(Int)` ascribes a list, not a dictionary, so it
/// is not registered. The trait/type are both PascalCase (an applied head with
/// one concrete argument).
fn impl_shape(value: &Expr) -> Option<(String, String)> {
    let Expr::Ascribe(record, ty) = value else {
        return None;
    };
    if !matches!(record.as_ref(), Expr::Record(_)) {
        return None;
    }
    let Expr::Apply(head, arg) = ty.as_ref() else {
        return None;
    };
    match (head.as_ref(), type_arg_name(arg)) {
        (Expr::Tag(trait_name), Some(type_name)) => Some((trait_name.clone(), type_name)),
        _ => None,
    }
}

/// The set of type-variable names mentioned in a function value's signature —
/// its parameter annotations and return ascription. Used to validate that every
/// bounded variable actually appears in the signature it constrains.
fn signature_vars(expr: &Expr) -> std::collections::HashSet<String> {
    let mut vars = std::collections::HashSet::new();
    collect_vars(expr, &mut vars);
    vars
}

fn collect_vars(expr: &Expr, vars: &mut std::collections::HashSet<String>) {
    match expr {
        // A type variable is a PascalCase name in type position (concrete types
        // are filtered by the caller, which only checks bound vars appear here).
        Expr::Tag(name) => {
            vars.insert(name.clone());
        }
        Expr::Lambda(arm) => {
            for param in &arm.params {
                if let Some(ann) = &param.ann {
                    collect_vars(ann, vars);
                }
            }
            collect_vars(&arm.body, vars);
        }
        Expr::Apply(head, arg) => {
            collect_vars(head, vars);
            collect_vars(arg, vars);
        }
        Expr::Ascribe(value, ty) => {
            collect_vars(value, vars);
            collect_vars(ty, vars);
        }
        _ => {}
    }
}
