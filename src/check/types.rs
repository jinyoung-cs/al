//! ALDA — the al static analyzer (`alda check`). A gradual, bidirectional type
//! checker today; a full linter eventually.
//!
//! Gradual: an `Unknown` type is compatible with everything, so untyped code
//! type-checks and only concrete contradictions (`1 + "hi"`, `x = "s": Int`)
//! are reported. The checker is a separate pass; it never blocks the dynamic
//! runtime. Inference is local — annotations are the source of concrete types,
//! type variables unify per call site, and everything else flows from literals
//! and operators.

use crate::front::ast::BinOp;
use crate::front::ast::Expr;

/// A gradual type. `Unknown` is the dynamic type — compatible with anything.
///
/// Types are **structural**: identity is shape, not declaration site. A declared
/// name resolves to the structure it stands for, so `Point = (Int, Int)` and
/// `Pair = (Int, Int)` are the same type. There is no nominal `Named` variant —
/// the labeled-type atom (`Labeled`) plus its two combiners (`Product`, `Sum`)
/// span every composite.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    Unknown,
    Int,
    Float,
    Str,
    Unit,
    List(Box<Type>),
    /// A function from one (possibly product) argument to a result. Built from a
    /// single-arm lambda and from `(A) -> B` annotations; unified at call sites.
    Fn(Box<Type>, Box<Type>),
    /// The labeled-type atom `l: T` — a type `T` tagged by an optional label.
    /// A record field (`x: Int`) and a sum variant (`circle: Int`) are the same
    /// construct; distinct from bare `T` (the label is part of the structure) and
    /// isomorphic but not identical to it (D1). No subtyping — the payload comes
    /// out only by explicit projection.
    Labeled(Option<String>, Box<Type>),
    /// `A , B , …` — a product (record). Members are `Labeled` when named, bare
    /// otherwise. A one-member product normalizes to that member (∏{x} ≅ x).
    Product(Vec<Type>),
    /// `A | B | …` — a sum. Members are the labeled variants. A one-variant sum
    /// does NOT normalize: its eliminator is match, not projection, so it stays
    /// distinct from the bare atom (unlike a one-field product).
    Sum(Vec<Type>),
    /// A type variable — a PascalCase name in type position that names no
    /// declared type (`A` in `(x: A)`). A fresh, universally-quantified slot,
    /// resolved per call site by unification.
    Var(String),
}

/// Build a product from members, applying the normalization ∏{x} ≅ x: a single
/// member is that member. A sum is built directly (never normalized).
fn product(mut members: Vec<Type>) -> Type {
    if members.len() == 1 {
        members.pop().expect("len checked")
    } else {
        Type::Product(members)
    }
}

/// A product/record member: `Labeled(label, ty)` when named, bare `ty` otherwise.
fn member(label: Option<String>, ty: Type) -> Type {
    match label {
        Some(label) => Type::Labeled(Some(label), Box::new(ty)),
        None => ty,
    }
}

/// The boolean type, structurally: `true: Unit | false: Unit`. `Bool` is not a
/// distinct primitive — it *is* this two-variant sum (the algebra: `Bool =
/// true | false`), so there is one identity model. Comparisons produce it, `if`
/// expects it, and `named_type("Bool")` resolves to it; the prelude's
/// `Bool = true | false` declaration coincides with it exactly.
fn bool_type() -> Type {
    Type::Sum(vec![
        Type::Labeled(Some("true".into()), Box::new(Type::Unit)),
        Type::Labeled(Some("false".into()), Box::new(Type::Unit)),
    ])
}

/// True when a sum is exactly the boolean `true | false` — used only to Display
/// it as `Bool` for readable errors. Presentation, not a second identity model.
fn is_bool(ty: &Type) -> bool {
    *ty == bool_type()
}

impl std::fmt::Display for Type {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Type::Unknown => formatter.write_str("?"),
            Type::Int => formatter.write_str("Int"),
            Type::Float => formatter.write_str("Float"),
            Type::Str => formatter.write_str("Str"),
            Type::Unit => formatter.write_str("Unit"),
            Type::List(inner) => write!(formatter, "List({inner})"),
            Type::Fn(arg, ret) => write!(formatter, "{arg} -> {ret}"),
            Type::Var(name) => formatter.write_str(name),
            Type::Labeled(Some(label), ty) => write!(formatter, "{label}: {ty}"),
            Type::Labeled(None, ty) => write!(formatter, "{ty}"),
            Type::Product(members) => {
                formatter.write_str("(")?;
                for (idx, member) in members.iter().enumerate() {
                    if idx > 0 {
                        formatter.write_str(", ")?;
                    }
                    write!(formatter, "{member}")?;
                }
                formatter.write_str(")")
            }
            Type::Sum(_) if is_bool(self) => formatter.write_str("Bool"),
            Type::Sum(variants) => {
                for (idx, variant) in variants.iter().enumerate() {
                    if idx > 0 {
                        formatter.write_str(" | ")?;
                    }
                    write!(formatter, "{variant}")?;
                }
                Ok(())
            }
        }
    }
}

/// Gradual compatibility — the consistency relation. `Unknown` is compatible
/// with anything (that is what makes the system gradual); otherwise equality is
/// structural throughout (identity is shape, D-repr).
pub fn compatible(left: &Type, right: &Type) -> bool {
    match (left, right) {
        (Type::Unknown, _) | (_, Type::Unknown) => true,
        // A type variable is an unresolved slot — compatible with anything until
        // unification pins it. Two distinct vars are still consistent.
        (Type::Var(_), _) | (_, Type::Var(_)) => true,
        (Type::Int, Type::Int)
        | (Type::Float, Type::Float)
        | (Type::Str, Type::Str)
        | (Type::Unit, Type::Unit) => true,
        (Type::List(a), Type::List(b)) => compatible(a, b),
        (Type::Fn(a1, r1), Type::Fn(a2, r2)) => compatible(a1, a2) && compatible(r1, r2),
        // A labeled atom is compatible with another only when labels agree and
        // payloads are compatible. Against a bare type it is a distinct type (no
        // subtyping, D1) — but a bare unlabeled atom (`Labeled(None, T)`) is just
        // `T`, so it unwraps.
        (Type::Labeled(None, a), other) | (other, Type::Labeled(None, a)) => compatible(a, other),
        // A labeled value `(ok = 5)` : `ok: Int` is a value of a sum that *contains*
        // that variant — injection (D6/D7). `(ok = 5): Result` checks because
        // `Result` has an `ok: Int` variant. Directional in meaning (a variant fits
        // its sum, not vice-versa), but the consistency relation accepts either
        // order. A whole sum is not compatible with a single labeled slot unless it
        // is that one-variant sum (handled by the Labeled/Labeled arm after this).
        (Type::Labeled(Some(l), a), Type::Sum(variants))
        | (Type::Sum(variants), Type::Labeled(Some(l), a)) => variants.iter().any(|variant| {
            matches!(variant, Type::Labeled(Some(vl), vp) if vl == l && compatible(a, vp))
        }),
        (Type::Labeled(la, a), Type::Labeled(lb, b)) => la == lb && compatible(a, b),
        (Type::Product(a), Type::Product(b)) => product_compatible(a, b),
        (Type::Sum(a), Type::Sum(b)) => sum_compatible(a, b),
        _ => false,
    }
}

/// Two sums are compatible as **multisets** of variants — order-independent, via
/// a bijection (each right variant consumed at most once). A one-directional
/// existential would wrongly accept `ok | ok | err` ≡ `ok | err | err`; greedily
/// consuming matched variants enforces the true set equality (mirrors the runtime
/// bijection in `value_eq`). Gradual: a variant may match via `compatible`.
fn sum_compatible(left: &[Type], right: &[Type]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut used = vec![false; right.len()];
    left.iter().all(|variant| {
        match right
            .iter()
            .enumerate()
            .find(|(idx, other)| !used[*idx] && compatible(variant, other))
        {
            Some((idx, _)) => {
                used[idx] = true;
                true
            }
            None => false,
        }
    })
}

/// Canonicalize a type for use as a `HashMap` key: sort a fully-labeled product's
/// members by label, recursively. Structural identity treats a labeled product as
/// an order-independent set (`product_compatible`), but the derived `Hash`/`Eq`
/// used for map keys is order-*sensitive* — so a reordered `(y: Int, x: Int)`
/// would miss a key stored as `(x: Int, y: Int)`. Canonicalizing both the stored
/// key and the lookup makes the map agree with `compatible`. (Unlabeled products
/// stay positional; sums are left as-is — variant reordering in impl keys is not
/// yet exercised and folds into the same helper when it is.)
fn canonicalize(ty: &Type) -> Type {
    match ty {
        Type::List(inner) => Type::List(Box::new(canonicalize(inner))),
        Type::Fn(arg, ret) => Type::Fn(Box::new(canonicalize(arg)), Box::new(canonicalize(ret))),
        Type::Labeled(label, inner) => Type::Labeled(label.clone(), Box::new(canonicalize(inner))),
        Type::Product(members) => {
            let mut members: Vec<Type> = members.iter().map(canonicalize).collect();
            if members.iter().all(|m| member_parts(m).0.is_some()) {
                members.sort_by(|a, b| member_parts(a).0.cmp(&member_parts(b).0));
            }
            Type::Product(members)
        }
        Type::Sum(members) => Type::Sum(members.iter().map(canonicalize).collect()),
        _ => ty.clone(),
    }
}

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
        (Type::Labeled(_, p), Type::Labeled(_, a)) => unify(p, a, subst),
        (Type::Product(ps), Type::Product(as_)) | (Type::Sum(ps), Type::Sum(as_))
            if ps.len() == as_.len() =>
        {
            for (p, a) in ps.iter().zip(as_) {
                unify(p, a, subst);
            }
        }
        _ => {}
    }
}

/// Replace any type variables in `ty` with their bindings from `subst`.
fn apply_subst(ty: &Type, subst: &Subst) -> Type {
    let recur = |members: &[Type]| members.iter().map(|ty| apply_subst(ty, subst)).collect();
    match ty {
        Type::Var(name) => subst.get(name).cloned().unwrap_or_else(|| ty.clone()),
        Type::List(inner) => Type::List(Box::new(apply_subst(inner, subst))),
        Type::Fn(arg, ret) => Type::Fn(
            Box::new(apply_subst(arg, subst)),
            Box::new(apply_subst(ret, subst)),
        ),
        Type::Labeled(label, inner) => {
            Type::Labeled(label.clone(), Box::new(apply_subst(inner, subst)))
        }
        Type::Product(members) => Type::Product(recur(members)),
        Type::Sum(members) => Type::Sum(recur(members)),
        _ => ty.clone(),
    }
}

/// The optional label and payload of a product member (a `Labeled` atom, or a
/// bare unlabeled type).
fn member_parts(member: &Type) -> (Option<&str>, &Type) {
    match member {
        Type::Labeled(label, ty) => (label.as_deref(), ty),
        other => (None, other),
    }
}

/// Products compatible when both sides are fully labeled (match by label,
/// order-independent) or both positional (same arity, pairwise compatible). A
/// *mixed* pairing — one side fully labeled, the other not — is incompatible: a
/// labeled product `(x: Int, y: Str)` is a distinct type from the tuple `(Int,
/// Str)` (D1, no label-stripping). Gradual members (`Unknown`/`Var`) still match
/// via `compatible` within the positional branch, so an unannotated param list
/// stays lenient without needing to strip concrete labels.
fn product_compatible(left: &[Type], right: &[Type]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let all_labeled = |members: &[Type]| members.iter().all(|m| member_parts(m).0.is_some());
    let (left_labeled, right_labeled) = (all_labeled(left), all_labeled(right));
    if left_labeled != right_labeled {
        return false;
    }
    if left_labeled {
        return left.iter().all(|member| {
            let (label, ty) = member_parts(member);
            right
                .iter()
                .find(|other| member_parts(other).0 == label)
                .is_some_and(|other| compatible(ty, member_parts(other).1))
        });
    }
    left.iter()
        .zip(right)
        .all(|(a, b)| compatible(member_parts(a).1, member_parts(b).1))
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
        declared_types: std::collections::HashMap::new(),
        impls: std::collections::HashMap::new(),
        bounds: std::collections::HashMap::new(),
        errors: Vec::new(),
    };
    checker.push_frame();
    // Pre-pass: register every declared type (so a name resolves to its
    // structure), then every impl (whose type argument must resolve against the
    // full set). A payload that forward-references a *sibling sum/product* still
    // resolves because the sweep registers all such names first; a forward-ref to
    // a bare *alias* (`A = foo: B`, `B = Int`) does NOT resolve, because a bare-
    // name-RHS binding (`B = Int`) is not registered as a type alias — whether it
    // should be is a types-as-values decision (is `B = Int` a type alias or a value
    // binding?). Deferred; today `B` stays a gradual `Var`, so the forward-ref is
    // gradual, not wrong.
    for stmt in stmts {
        checker.register_type_binding(stmt);
    }
    for stmt in stmts {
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
    /// Variant-tag -> the structural sum it belongs to, from `Shape = circle |
    /// square`. A constructor `circle` produces this sum; `.arm?` reads a variant.
    variant_of: std::collections::HashMap<String, Type>,
    /// A declared PascalCase name -> the structure it stands for (`Result` ->
    /// `Sum[ok: T | err: E]`). Identity is structural, so a name is a transparent
    /// alias for its structure; a PascalCase name absent here is a type variable.
    declared_types: std::collections::HashMap<String, Type>,
    /// Registered trait impls: `(trait, structural type) -> impl binding name`.
    /// The type key is structural (D-repr), so coherence is by shape, not name; a
    /// second entry for the same key is an overlap (coherence) error.
    impls: std::collections::HashMap<(String, Type), String>,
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

    /// Register a PascalCase `Name = <type-expr>` binding into `declared_types`,
    /// mapping the name to the *structure* it stands for. This covers both sum
    /// declarations (`Result = ok: T | err: E`) and product/record type
    /// declarations (`Ord = (lt: (A,A) -> Bool)`, `Point = (x: Int, y: Int)`) —
    /// a name is a "trait" only by *use* (an impl ascription or bound), never by
    /// its declaration shape, so there is no shape heuristic. Checker-only: the
    /// runtime never sees this. A sum additionally maps each variant tag to its
    /// sum, for constructor typing and the duplicate-constructor check.
    fn register_type_binding(&mut self, stmt: &Expr) {
        let Expr::Bind(name, _, value) = stmt else {
            return;
        };
        if !name.starts_with(char::is_uppercase) {
            return;
        }
        match value.as_ref() {
            Expr::Sum(variants) => {
                let sum = self.sum_type(variants);
                self.declared_types.insert(name.clone(), sum.clone());
                for variant in variants {
                    // Only a *labeled* variant registers a constructor tag; an
                    // unlabeled variant (a bare type) is selected by its type, not a
                    // name, so it has nothing to register.
                    let Some(tag) = &variant.tag else {
                        continue;
                    };
                    match self.variant_of.get(tag) {
                        // Same structure (re-declaration or a structurally-
                        // identical sum) is fine — identity is structure. Only a
                        // tag in two *distinct* sums is a genuine collision.
                        // Compared with `compatible` (set-based), so variant order
                        // never spuriously clashes.
                        Some(existing) if !compatible(existing, &sum) => {
                            self.error(format!("constructor `{tag}` declared in two distinct sums"))
                        }
                        Some(_) => {}
                        None => {
                            self.variant_of.insert(tag.clone(), sum.clone());
                        }
                    }
                }
            }
            // A product/record *type* expression (`(x: Int, y: Int)`) — register
            // its structure so the name resolves structurally (fixes product-A4 on
            // the checker side and lets impl ascriptions find a declared trait
            // type). A *value* record (`(x = 1)`, fields carry `=`-labels) is a
            // value binding, not a type declaration — skip it.
            Expr::Record(fields) if fields.iter().all(|field| field.label.is_none()) => {
                let ty = self.type_of_annotation(value);
                self.declared_types.insert(name.clone(), ty);
            }
            _ => {}
        }
    }

    /// The structural type of a sum's variant list. A labeled `tag: Payload` →
    /// `Labeled(Some(tag), payload)`; a bare `tag` → `Labeled(Some(tag), Unit)`; an
    /// unlabeled variant (a bare type `Int`) → `Labeled(None, type)` — the same
    /// atom a product uses, selected by type not label.
    fn sum_type(&mut self, variants: &[crate::front::ast::Variant]) -> Type {
        let members = variants
            .iter()
            .map(|variant| {
                let payload = match &variant.payload {
                    Some(ann) => self.type_of_annotation(ann),
                    None => Type::Unit,
                };
                Type::Labeled(variant.tag.clone(), Box::new(payload))
            })
            .collect();
        Type::Sum(members)
    }

    /// The type a constructor tag produces: the structural sum it belongs to, or
    /// Unknown — an unregistered constructor (e.g. declared in another module the
    /// single-file checker can't see) stays gradual rather than clashing.
    fn tag_type(&self, tag: &str) -> Type {
        self.variant_of.get(tag).cloned().unwrap_or(Type::Unknown)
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
        let Some((record, trait_name, type_name)) = impl_shape(value) else {
            return;
        };
        let ty = self.named_type(&type_name);
        // Gradual: if the trait is a *declared* type, structurally check the impl
        // against it (this closes the wrong-fields hole — an impl whose shape does
        // not match the declared dictionary is rejected). If the trait is NOT
        // declared here, stay gradual — consistent with an unregistered
        // constructor, it may be a trait from another module the single-file
        // checker can't see. (A typo'd undeclared name is therefore not caught —
        // the same known gradual limitation as an undeclared constructor.)
        if let Some(trait_ty) = self.declared_types.get(&trait_name).cloned() {
            let impl_ty = self.infer(record);
            let mut subst = Subst::new();
            // Bind *every* free type variable in the trait to the impl target. A
            // single-arg ascription (`Ord(Int)`) supplies one type; a single-
            // parameter trait whose variable repeats (`Ord`'s `A`) binds exactly
            // right. The prior code bound only the *first* free var, leaving any
            // others gradual and silently accepting a mismatched later field —
            // that soundness leak is closed. A trait with multiple *distinct*
            // parameters over-constrains under a single arg (errs toward
            // rejection, never toward silent acceptance) until multi-arg
            // ascriptions (`Convert(Int, Str)`) land.
            for param in free_vars(&trait_ty) {
                subst.insert(param, ty.clone());
            }
            let expected = apply_subst(&trait_ty, &subst);
            if !compatible(&expected, &impl_ty) {
                self.error(format!(
                    "impl `{name}` does not satisfy trait `{trait_name}({type_name})`: expected {expected}, found {impl_ty}"
                ));
            }
        }
        let key = (trait_name.clone(), canonicalize(&ty));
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
            // Unresolved shapes stay gradual — only pinned concrete types demand
            // an impl. The key is the resolved structural type, matching what
            // `register_impl` stored.
            if matches!(ty, Type::Unknown | Type::Var(_)) {
                continue;
            }
            if !self
                .impls
                .contains_key(&(trait_name.clone(), canonicalize(ty)))
            {
                self.error(format!(
                    "no impl `{trait_name}({ty})` for the call to `{callee}` (required by `{var}: {trait_name}`)"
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
                    && let Some((_, trait_name, type_name)) = impl_shape(value)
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
                    Type::Unknown | Type::Var(_) => Type::Unknown,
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
            Expr::Record(fields) => product(
                fields
                    .iter()
                    .map(|field| member(field.label.clone(), self.infer(&field.value)))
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
                // A record of handlers applied to a sum value is a match (sum
                // elimination): `sum |> (ok = v -> …, err = e -> …)`. Type each
                // handler against its variant's payload — the same precision the
                // retired `.()` had, so migrating `.()` → `|>` loses nothing. A
                // constructed value `(ok = 5)` infers as a one-variant `Labeled`
                // (D6); treat it as a one-variant sum so its handler is typed too.
                // A *type*-record head (all unlabeled `name: T`) is not callable —
                // `(x: Str, y: Int)(arg)` is an error on both runtimes, so reject it
                // here rather than letting the gradual `Product => Unknown` arm below
                // swallow it. Mirrors the runtime's `is_type_record` guard.
                if let Expr::Record(fields) = head.as_ref()
                    && is_type_record(fields)
                {
                    let head_ty = self.infer(head);
                    self.error(format!(
                        "cannot call a type-record {head_ty} — not a function"
                    ));
                    return Type::Unknown;
                }
                // A *handler* record has `label = value` fields; applied to a sum it
                // is a match — type each handler against its variant's payload.
                if let Expr::Record(handlers) = head.as_ref() {
                    let variants = match &arg_ty {
                        Type::Sum(variants) => Some(variants.as_slice()),
                        Type::Labeled(Some(_), _) => Some(std::slice::from_ref(&arg_ty)),
                        _ => None,
                    };
                    if let Some(variants) = variants {
                        return self.check_match(variants, handlers);
                    }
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
                    // Applying a product (handler record) to a value is sum
                    // elimination (match): the product is a set of handlers,
                    // dispatched by the value's variant. Gradual result here (a
                    // known-sum arg is typed precisely by the check_match branch
                    // above; this arm is the fallback for a gradual scrutinee).
                    Type::Product(_) | Type::Labeled(..) => Type::Unknown,
                    // Stay callable for the gradual cases: `Unknown` and a bare
                    // type variable (not pinned yet). Only a known non-function
                    // (Int, Str, a list, a sum) is an error.
                    Type::Unknown | Type::Var(_) => Type::Unknown,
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
                // `recv.label` on a known product projects the member's payload; a
                // missing member is an error. On anything else (a piped receiver,
                // an unknown one) it stays gradual — resolved at the call, not here.
                let members_slice: Option<&[Type]> = match &recv_ty {
                    Type::Product(members) => Some(members.as_slice()),
                    // A one-field record normalizes to Labeled (product() invariant).
                    Type::Labeled(Some(_), _) => std::slice::from_ref(&recv_ty).into(),
                    _ => None,
                };
                if let (Some(members), Expr::Var(label) | Expr::Tag(label)) =
                    (members_slice, rhs.as_ref())
                {
                    return match members.iter().find_map(|m| match m {
                        Type::Labeled(Some(name), ty) if name == label => Some(ty),
                        _ => None,
                    }) {
                        Some(ty) => (**ty).clone(),
                        None => {
                            self.error(format!("no field `{label}` on record {recv_ty}"));
                            Type::Unknown
                        }
                    };
                }
                // `.` is projection only; a match is a handler record applied to
                // the sum (`sum |> handlers`), typed by the Apply arm's check_match.
                self.infer(rhs);
                Type::Unknown
            }
            Expr::ArmProp(recv, arm) => {
                // `recv.arm?` keeps the named arm (yielding its payload) and
                // propagates every other variant, so the operand must be a sum. A
                // declared sum types structurally as `Sum[..]`; a labeled value is
                // a one-variant sum (D7). The result is the named arm's payload.
                // `Unknown`/`Var` stay gradual; a plain scalar is an error.
                let recv_ty = self.infer(recv);
                let payload_of = |variants: &[Type]| {
                    variants.iter().find_map(|variant| match variant {
                        Type::Labeled(Some(tag), payload) if tag == arm => {
                            Some((**payload).clone())
                        }
                        _ => None,
                    })
                };
                match &recv_ty {
                    // A fully-known sum: the arm MUST name a variant, else the arm
                    // can never match and the code after it is dead — a static error.
                    Type::Sum(variants) => match payload_of(variants) {
                        Some(payload) => payload,
                        None => {
                            self.error(format!("`.{arm}?` is not a variant of {recv_ty}"));
                            Type::Unknown
                        }
                    },
                    Type::Labeled(Some(tag), payload) if tag == arm => (**payload).clone(),
                    // A one-variant labeled value naming a different arm is gradual
                    // (it may be an unascribed fragment of a larger sum).
                    Type::Labeled(..) => Type::Unknown,
                    Type::Unknown | Type::Var(_) => Type::Unknown,
                    other => {
                        self.error(format!("`.{arm}?` expects a sum value, found {other}"));
                        Type::Unknown
                    }
                }
            }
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

    /// Type a match `scrut |> handlers` where `scrut` is a known sum. Each handler
    /// `variant = binder -> body` is typed with `binder` bound to that variant's
    /// declared payload, so a mistyped use of the payload is caught. The result is
    /// the common body type across arms, or gradual when they disagree or a handler
    /// shape is unexpected. A `_` handler matches any remaining variant (payload
    /// gradual, since it spans several).
    fn check_match(&mut self, variants: &[Type], handlers: &[crate::front::ast::Field]) -> Type {
        let payload_of = |name: &str| {
            variants.iter().find_map(|variant| match variant {
                Type::Labeled(Some(tag), payload) if tag == name => Some((**payload).clone()),
                _ => None,
            })
        };
        let mut result = Type::Unknown;
        for handler in handlers {
            // A handler is `label = lambda`; the label names the variant.
            let payload = match &handler.label {
                Some(label) if label != "_" => payload_of(label).unwrap_or(Type::Unknown),
                _ => Type::Unknown, // `_` fallback spans variants — gradual payload
            };
            let body_ty = match &handler.value {
                Expr::Lambda(arm) => {
                    self.push_frame();
                    // Bind the (single) handler param to the variant payload.
                    if let [param] = arm.params.as_slice() {
                        self.bind(&param.bind, payload);
                    }
                    let body_ty = self.infer(&arm.body);
                    self.pop_frame();
                    body_ty
                }
                other => self.infer(other),
            };
            let gradual = |ty: &Type| matches!(ty, Type::Unknown | Type::Var(_));
            if gradual(&result) {
                result = body_ty;
            } else if !gradual(&body_ty) && !compatible(&result, &body_ty) {
                result = Type::Unknown; // arms disagree — stay gradual, like `if`
            }
        }
        result
    }

    /// Bind a lambda arm's parameters into the current frame and return the
    /// parameter type: a lone param's type, or a positional product for several.
    fn bind_params(&mut self, params: &[crate::front::ast::Param]) -> Type {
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
            many => Type::Product(many.to_vec()),
        }
    }

    fn infer_bin(&mut self, op: BinOp, lhs: &Expr, rhs: &Expr) -> Type {
        let left = self.infer(lhs);
        let right = self.infer(rhs);
        // A numeric operand is Int, Float, or gradual (Unknown, or an unresolved
        // type variable). Arithmetic and `< >` work on either numeric type,
        // preserving the concrete one.
        let numeric =
            |ty: &Type| matches!(ty, Type::Int | Type::Float | Type::Unknown | Type::Var(_));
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
                bool_type()
            }
            // `==` is structural over any matching kinds.
            BinOp::Eq => {
                if !compatible(&left, &right) {
                    self.error(format!(
                        "cannot compare {left} and {right} — different types"
                    ));
                }
                bool_type()
            }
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
            // built-in container with a dedicated `Type::List`; other applied
            // heads (parameterized type functions) stay gradual until the type-
            // function layer exists — the argument still recurses for nesting.
            Expr::Apply(head, arg) => match head.as_ref() {
                Expr::Tag(name) if name == "List" => {
                    Type::List(Box::new(self.type_of_annotation(arg)))
                }
                Expr::Tag(_) => Type::Unknown,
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
            // `l: T | ...` — an inline sum annotation, built structurally.
            Expr::Sum(variants) => self.sum_type(variants),
            // `A, B` product annotation — members are labeled atoms or bare.
            Expr::Record(fields) => product(
                fields
                    .iter()
                    .map(|field| member(field.label.clone(), self.type_of_annotation(&field.value)))
                    .collect(),
            ),
            // `l: T` ascription in type position — the labeled atom itself.
            Expr::Ascribe(label, ty) if matches!(label.as_ref(), Expr::Var(_)) => {
                let Expr::Var(label) = label.as_ref() else {
                    unreachable!()
                };
                Type::Labeled(Some(label.clone()), Box::new(self.type_of_annotation(ty)))
            }
            _ => Type::Unknown,
        }
    }

    /// Resolve a PascalCase name in type position: a known primitive, then a
    /// declared type (resolved to its *structure* — identity is structural, so a
    /// name is a transparent alias), else a fresh type variable. `Fn`/`Type` are
    /// gradual opaque markers (function values; the kind of types) until their
    /// layers exist.
    fn named_type(&self, name: &str) -> Type {
        match name {
            "Int" => Type::Int,
            "Float" => Type::Float,
            "Str" => Type::Str,
            "Bool" => bool_type(),
            "Char" => Type::Str,
            "Unit" => Type::Unit,
            "Fn" | "Type" => Type::Unknown,
            _ => self
                .declared_types
                .get(name)
                .cloned()
                .unwrap_or_else(|| Type::Var(name.to_string())),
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
/// with a concrete type argument — return `(record, trait, type)`. Only a record
/// value is an impl: `xs = [..]: List(Int)` ascribes a list, not a dictionary, so
/// it is not registered. The trait/type are both PascalCase (an applied head with
/// Whether a record's fields are all unlabeled `name: T` members — a *type*
/// record, not a handler/value record. Mirrors the runtime's `is_type_record`
/// (eval.rs) so the checker treats a type-record head as non-callable, not a match.
fn is_type_record(fields: &[crate::front::ast::Field]) -> bool {
    !fields.is_empty()
        && fields.iter().all(|field| {
            field.label.is_none()
                && matches!(&field.value, Expr::Ascribe(inner, _) if matches!(inner.as_ref(), Expr::Var(_)))
        })
}

/// one concrete argument). The record is returned so the caller can structurally
/// check it against the trait shape.
fn impl_shape(value: &Expr) -> Option<(&Expr, String, String)> {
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
        (Expr::Tag(trait_name), Some(type_name)) => Some((record, trait_name.clone(), type_name)),
        _ => None,
    }
}

/// Every free type variable in a type — a trait's declared type parameter(s)
/// (`A` in `Ord = (lt: (A, A) -> Bool, …)`, appearing more than once). All bind
/// to the impl's concrete target so no field is left silently gradual.
fn free_vars(ty: &Type) -> std::collections::HashSet<String> {
    let mut vars = std::collections::HashSet::new();
    fn walk(ty: &Type, vars: &mut std::collections::HashSet<String>) {
        match ty {
            Type::Var(name) => {
                vars.insert(name.clone());
            }
            Type::List(inner) | Type::Labeled(_, inner) => walk(inner, vars),
            Type::Fn(arg, ret) => {
                walk(arg, vars);
                walk(ret, vars);
            }
            Type::Product(members) | Type::Sum(members) => {
                members.iter().for_each(|m| walk(m, vars));
            }
            _ => {}
        }
    }
    walk(ty, &mut vars);
    vars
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
