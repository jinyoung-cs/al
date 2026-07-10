#![allow(missing_docs, reason = "integration tests")]

use std::process::Command;

/// Run a snippet through the built `al` binary, return trimmed stdout.
fn run(src: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snippet.al");
    std::fs::write(&path, src).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_alda"))
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "al exited non-zero: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// Run a snippet from within the project root, so .seed.al is found and the
/// prelude (std) resolves. `tag` names a unique file to avoid cross-test races.
fn run_in_project(tag: &str, src: &str) -> String {
    let root = env!("CARGO_MANIFEST_DIR");
    let path = std::path::Path::new(root)
        .join("target")
        .join(format!("snippet_{tag}.al"));
    std::fs::write(&path, src).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_alda"))
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "al exited non-zero: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// Run a snippet expected to fail; returns stderr. Asserts a clean non-zero
/// exit (an error, not a crash/signal).
fn run_err(src: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snippet.al");
    std::fs::write(&path, src).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_alda"))
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        !output.status.success(),
        "expected failure, but it succeeded"
    );
    assert_eq!(
        output.status.code(),
        Some(1),
        "expected clean exit 1, not a crash"
    );
    String::from_utf8(output.stderr).unwrap()
}

/// Type-check a snippet via `alda check`. Returns (passed, stderr). The checker
/// always requires full annotations on bound functions — there is no loose mode.
fn check(src: &str) -> (bool, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snippet.al");
    std::fs::write(&path, src).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_alda"))
        .arg("check")
        .arg(&path)
        .output()
        .unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn bound_functions_require_full_annotation() {
    // a bound function must annotate its params
    let (ok, err) = check("add = (a, b) -> a + b");
    assert!(!ok && err.contains("needs a type annotation"), "got: {err}");
    // and its return type
    let (ok, err) = check("add = (a: Int, b: Int) -> a + b");
    assert!(!ok && err.contains("return-type"), "got: {err}");
    // params + return type passes
    assert!(check("add = (a: Int, b: Int) -> a + b: Int").0);
    // anonymous lambdas are exempt — only *bound* functions are required
    assert!(check("r = [1, 2, 3] |> map((x) -> x * 2)").0);
}

#[test]
fn all_library_and_examples_pass_check() {
    // The whole shipped corpus (std + every example) must keep passing `alda
    // check`: every bound function annotates its parameters and return type.
    let root = env!("CARGO_MANIFEST_DIR");
    let files = [
        "std/core.al",
        "std/list.al",
        "std/math.al",
        "std/str.al",
        "examples/tour/src/main.al",
    ];
    for file in files {
        let path = format!("{root}/{file}");
        let output = Command::new(env!("CARGO_BIN_EXE_alda"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{file} fails `alda check`: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn typed_sum_payloads() {
    // a sum variant carries a payload type after the `:` — `Result = ok: t | err: e`.
    // The runtime keeps just the tag, so construction works by applying the variant.
    assert_eq!(run("Result = ok: t | err: e\n(ok = 5)"), "(ok = 5)");
    // with a typed arm payload, `.arm?` knows the unwrapped type — using it at a
    // wrong type is caught
    let typed = "Result = ok: Int | err: Str\nf = () -> {\n  n = (ok = 5).ok?\n  bad = n: Str\n  (ok = n)\n}: Result\nf(())";
    let (ok, err) = check(typed);
    assert!(
        !ok && err.contains("Int") && err.contains("Str"),
        "got: {err}"
    );
    // using it at the right type passes and runs
    let good = "Result = ok: Int | err: Str\nf = () -> {\n  n = (ok = 5).ok?\n  (ok = n + 1)\n}: Result\nf(())";
    assert!(check(good).0);
    assert_eq!(run(good), "(ok = 6)");
    // `.arm?` on a non-sum is still rejected
    let (ok, err) = check("bad = 5.ok?");
    assert!(!ok && err.contains("expects a sum"), "got: {err}");
}

#[test]
fn string_builtins() {
    assert_eq!(run(r#"split("a,b,c", ",")"#), "[\"a\", \"b\", \"c\"]");
    assert_eq!(run(r#"split("abc", "")"#), "[\"a\", \"b\", \"c\"]");
    assert_eq!(run(r#"slice("hello", 1, 4)"#), "\"ell\"");
    assert_eq!(run(r#"slice("hi", 0, 99)"#), "\"hi\""); // clamps to bounds
    assert_eq!(run(r#"slice("hi", 3, 1)"#), "\"\""); // reversed → empty
    assert_eq!(run(r#"read_float("3.14")"#), "3.14");
    // a non-float reads as Unit — observe it by comparing to () (a bare Unit
    // prints as nothing at top level).
    assert_eq!(
        run("x = read_float(\"nope\")\n(x == ()) |> (true = _ -> \"unit\", false = _ -> \"no\")"),
        "\"unit\""
    );
}

#[test]
fn read_file_builtin() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data.txt");
    std::fs::write(&data, "line one\nline two\n").unwrap();
    let prog = dir.path().join("p.al");
    std::fs::write(&prog, format!("read_file({:?})", data.to_str().unwrap())).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_alda"))
        .arg(&prog)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        "\"line one\\nline two\\n\""
    );
    // a missing file is a clean error, not a crash
    std::fs::write(&prog, "read_file(\"/no/such/file/here.al\")").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_alda"))
        .arg(&prog)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8(out.stderr).unwrap().contains("read_file"));
}

#[test]
fn floats() {
    // literals keep a decimal so they read distinctly from Int
    assert_eq!(run("3.14"), "3.14");
    assert_eq!(run("4.0"), "4.0");
    // arithmetic + comparison on floats
    assert_eq!(run("3.5 + 1.5"), "5.0");
    assert_eq!(run("7.0 / 2.0"), "3.5");
    assert_eq!(run("2.0 ^ 3.0"), "8.0");
    assert_eq!(run("(3.14 < 3.2) |> (true = _ -> 1, false = _ -> 0)"), "1");
    // digit-dot-digit is a float; digit-dot-ident lexes as two tokens (value,
    // `.`, field) not a float — so `10.inc` is a projection on an Int (an error,
    // since Int has no fields), never a malformed float. `.0` is positional
    // projection on a record. The lexer disambiguates on the char after the dot.
    let err = run_err("inc = (n: Int) -> n + 1: Int\n10.inc");
    assert!(
        err.contains("not a call") || err.contains("project"),
        "got: {err}"
    );
    assert_eq!(run("p = (10, 20)\np.0"), "10");
    // a function typed over Float checks and runs
    assert_eq!(
        run("circle = (r: Float) -> 3.0 * r * r: Float\ncircle(2.0)"),
        "12.0"
    );
    // mixing Int and Float is an error (no implicit coercion)
    let err = run_err("1 + 2.0");
    assert!(
        err.contains("two Ints") || err.contains("two Floats"),
        "got: {err}"
    );
    // the checker rejects the mix too
    let (ok, err) = check("x = 1 + 2.0");
    assert!(!ok && err.contains("cannot +"), "got: {err}");
}

#[test]
fn checker_catches_contradictions() {
    let (ok, err) = check("x = \"hi\": Int");
    assert!(!ok && err.contains("annotated Int"), "got: {err}");

    let (ok, err) = check("z = \"a\" * 3");
    assert!(!ok && err.contains("must be Int or Float"), "got: {err}");

    let (ok, err) = check("b = 1 + \"x\"");
    assert!(!ok && err.contains("cannot +"), "got: {err}");
}

#[test]
fn checker_resolves_sum_constructors() {
    // a constructor types as its declared sum
    assert!(check("Shape = circle: Int | square: Int\ns: Shape = (circle = 5)").0);
    // assigning a different sum's constructor is rejected
    let (ok, err) = check("Shape = circle: Int | square: Int\nColor = red | blue\ns: Shape = red");
    assert!(!ok, "got: {err}");
    // a constructor declared in two distinct sums is flagged
    let (ok, err) = check("A = foo | bar\nB = foo | baz");
    assert!(!ok && err.contains("two distinct sums"), "got: {err}");
    // an unregistered constructor (cross-module) stays gradual
    assert!(check("xs = [num(1), add, num(2)]").0);
}

#[test]
fn checker_structural_sum_identity() {
    // A4 for SUMS — a declared sum resolves to its structure, so two sums with
    // the same variant structure are the same type. Nominal-by-name would reject
    // the cross-assignment; structural identity accepts it.
    assert!(check("A = ok: Int | err: Str\nB = ok: Int | err: Str\nx: A = (ok = 1)\ny: B = x").0);
    // Sum equality is order-independent (a set of variants).
    assert!(check("A = ok: Int | err: Str\nB = err: Str | ok: Int\nx: A = (ok = 1)\ny: B = x").0);
    // Distinct variant structure stays distinct.
    let (ok, _) =
        check("A = ok: Int | err: Str\nB = ok: Int | err: Int\nx: A = (ok = 1)\nbad: B = x");
    assert!(!ok);
    // NOTE: A4 for PRODUCT brands (`Point = (x: Int, y: Int)`) is not yet real —
    // product type-declarations aren't registered as declared types, so a
    // `Point` annotation is still gradual. Registering them requires deciding
    // how a PascalCase `Name = <type-expr>` binding evaluates its RHS (the D2 /
    // types-as-evaluated-values fork), deferred to that design step. Only sum
    // identity is claimed here.
}

#[test]
fn checker_labeled_type_no_collapse() {
    // D1 — a variant's payload does NOT collapse to a bare value: a `wrap: Int`
    // variant of a sum is a distinct type from Int, so assigning the sum value to
    // an Int binding is rejected. (Two variants: there is no one-variant literal
    // after the D2 kill, and the property is identical.)
    let (ok, err) = check("Wrap = wrap: Int | none\nbad: Int = (wrap = 5)");
    assert!(!ok && err.contains("declared Int"), "got: {err}");
    // but the wrapped value satisfies its own sum type.
    assert!(check("Wrap = wrap: Int | none\nx: Wrap = (wrap = 5)").0);
    // and a sum with distinct variant structure is a distinct type.
    let (ok, _) = check("A = foo: Int | none\nB = bar: Int | none\na: A = (foo = 1)\nbad: B = a");
    assert!(!ok);
}

#[test]
fn checker_product_structural_identity() {
    // Product-A4 — a declared product type resolves to its structure, so a
    // Point value satisfies a Pair annotation with identical fields (nominal-by-
    // name would reject). Registering product-type declarations, not just sums.
    assert!(
        check("Point = (x: Int, y: Int)\nPair = (x: Int, y: Int)\np: Point = (x = 1, y = 2)\nq: Pair = p").0
    );
    // distinct structure (extra field) is rejected against a declared product.
    let (ok, _) = check("Point = (x: Int, y: Int)\nbad: Point = (x = 1, y = 2, z = 3)");
    assert!(!ok);
}

#[test]
fn type_expression_evaluates_to_a_type_value() {
    // full-B stage 1: a product-type expression evaluates to a type-value
    // instead of crashing on "unbound variable x". (Was the keystone gap.)
    assert_eq!(run("Point = (x: Int, y: Int)\nPoint"), "(x: Int, y: Int)");
    // type-values compare by structure.
    assert_eq!(
        run(
            "a = (x: Int, y: Int)\nb = (x: Int, y: Int)\n(a == b) |> (true = _ -> 1, false = _ -> 0)"
        ),
        "1"
    );
    // projecting a member off a type-value yields that member's *type* — the
    // mirror of record projection one height up (`point.x` value, `Point.x` type).
    assert_eq!(run("Point = (x: Int, y: Int)\nPoint.x"), "Int");
    assert!(run_err("Point = (x: Int, y: Int)\nPoint.z").contains("no member z"));
    // a scalar ascription is NOT a type-value — it evaluates to its value.
    assert_eq!(run("n = 5: Int\nn"), "5");
    // a bare `Foo = bar: Int` (a Bind, not a record) still errors: `bar` is an
    // unbound value, not a type member (only unlabeled `:` fields inside a record
    // are type members). Guards the disambiguation.
    assert!(run_err("Foo = bar: Int\nFoo").contains("unbound"));
}

#[test]
fn checker_trait_is_declared_record_type() {
    let ord = "Ord = (lt: (A, A) -> Bool, eq: (A, A) -> Bool)\n";
    // a declared trait: an impl whose shape does not match is rejected (the
    // dictionary must structurally satisfy the declared trait, with A := Int).
    let wrong = format!("{ord}bad = (wrong = (x: Int) -> x: Int): Ord(Int)");
    let (ok, err) = check(&wrong);
    assert!(!ok && err.contains("does not satisfy trait"), "got: {err}");
    // a correct impl passes.
    let good = format!(
        "{ord}int_ord = (lt = (x: Int, y: Int) -> x < y: Bool, eq = (x: Int, y: Int) -> x == y: Bool): Ord(Int)"
    );
    assert!(check(&good).0, "correct impl should check");
    // an UNDECLARED trait stays gradual (cross-module / not-yet-declared) — no
    // error, consistent with an unregistered constructor.
    assert!(check("x = (lt = (a: Int, b: Int) -> a < b: Bool): Undeclared(Int)").0);
}

// Regressions for bugs an adversarial correctness review found that the
// happy-path tests missed — each was a real defect in the structural rewrite.
#[test]
fn checker_structural_soundness_regressions() {
    // sum compatibility is a true multiset bijection, not a one-directional
    // existential: a|a|b and a|b|b are equal-length and each variant matches
    // *some* other, but they are distinct multisets — must be rejected.
    let (ok, _) = check(
        "Foo = a: Int | a: Int | b: Int\nBar = a: Int | b: Int | b: Int\nx: Foo = a(1)\nbad: Bar = x",
    );
    assert!(!ok, "distinct sum multisets must not be compatible");
    // a labeled product is a distinct type from a positional one (D1, no label-
    // stripping): a positional value does not satisfy a labeled annotation.
    let (ok, _) = check("bad: (x: Int, y: Str) = (1, \"s\")");
    assert!(
        !ok,
        "positional value must not satisfy a labeled product type"
    );
    // but matching shapes on each side still check.
    assert!(check("ok: (x: Int, y: Str) = (x = 1, y = \"s\")").0);
    assert!(check("ok: (Int, Str) = (1, \"s\")").0);
    // projecting a field off a single-field record (normalized to a bare
    // Labeled, not a Product) still resolves the member type.
    assert!(check("p: (x: Int) = (x = 1)\nn = p.x: Int").0);
    // a match arm binds v to the variant's declared payload type, so a
    // wrong-typed use of the payload is caught (ok's payload is Int, not Str).
    let (ok, err) =
        check("Result = ok: Int | err: Str\nbad = (ok = 5) |> (ok = v -> v: Str, _ = _ -> 0)");
    assert!(
        !ok && err.contains("Str"),
        "match arm binder should carry the payload type: {err}"
    );
    // the correct payload type passes (both arms are Int, so the match is Int).
    assert!(
        check("Result = ok: Int | err: Str\ngood = (ok = 5) |> (ok = v -> v: Int, _ = _ -> 0)").0
    );
}

#[test]
fn checker_function_types() {
    // a single-param lambda has a known function type; arg is checked
    let (ok, err) = check("inc = (n: Int) -> n + 1: Int\ninc(\"hi\")");
    assert!(
        !ok && err.contains("does not match parameter"),
        "got: {err}"
    );
    // correct call passes
    assert!(check("inc = (n: Int) -> n + 1: Int\ninc(5)").0);
    // the return type flows to the binding annotation
    let (ok, _) = check("inc = (n: Int) -> n + 1: Int\nx: Str = inc(5)");
    assert!(!ok);
}

#[test]
fn checker_resolves_type_variables() {
    // a PascalCase type var in a signature resolves per call site: id(5) is Int
    let (ok, err) = check("id = (x: A) -> x: A\nbad = id(5): Str");
    assert!(
        !ok && err.contains("Int") && err.contains("Str"),
        "got: {err}"
    );
    // and the same identity resolves to Str for a Str argument
    assert!(check("id = (x: A) -> x: A\nok = id(\"hi\"): Str").0);
    // the resolved return flows to a binding annotation
    assert!(check("id = (x: A) -> x: A\nn: Int = id(5)").0);
    // casing is a hard law: a lowercase name in type position is a value, which
    // may not appear where a type goes — a strict error, not a silent type var.
    let (ok, err) = check("f = (n: foo) -> n: Int");
    assert!(!ok && err.contains("names a value"), "got: {err}");
}

#[test]
fn function_returning_function_annotates_its_return() {
    // a function that returns a function can ascribe a function-type return
    let src = "mk = (b: Int) -> {\n  s = [b](n: Int) -> b + n: Int\n  s\n}: (Int) -> Int\nmk(3)(4)";
    assert_eq!(run(src), "7");
    assert!(check(src).0);
}

#[test]
fn checker_generic_containers() {
    // List(A) annotation resolves its element type per call
    let (ok, err) = check("f = (xs: List(A)) -> xs: List(A)\nbad = f([1,2,3]): List(Str)");
    assert!(
        !ok && err.contains("List(Int)") && err.contains("List(Str)"),
        "got: {err}"
    );
    assert!(check("f = (xs: List(A)) -> xs: List(A)\nok = f([1,2,3]): List(Int)").0);
    // a function-type parameter annotation parses and runs
    assert!(check("apply = (f: (A) -> B, x: A) -> f(x): B\napply((n) -> n + 1, 5)").0);
}

#[test]
fn checker_trait_bounds() {
    // a `& A: Ord` constraint parses; with an impl in scope the bounded call
    // resolves the dictionary and runs (see traits_run for the full path)
    let prog = "int_ord = (lt = (x: Int, y: Int) -> x < y: Bool): Ord(Int)\n\
                min = (x: A, y: A) -> (x |> lt(y)) |> (true = _ -> x, false = _ -> y): A & A: Ord\nmin(3, 5)";
    assert_eq!(run(prog), "3");
    // a bound on a variable absent from the signature is flagged
    let (ok, err) = check("min = (x: A, y: A) -> x: A & B: Ord\nmin(3, 5)");
    assert!(!ok && err.contains("not in the signature"), "got: {err}");
    // a bound declaration alone (uncalled) type-checks
    assert!(check("foo = (x: A, y: B) -> x: A & A: Show, B: Show").0);
}

#[test]
fn traits_run() {
    // a bounded function actually executes: the impl's dictionary is resolved
    // by the argument's runtime type and threaded so `x.lt(y)` dispatches
    let ord = "int_ord = (\n  lt = (x: Int, y: Int) -> x < y: Bool,\n  \
               eq = (x: Int, y: Int) -> x == y: Bool\n): Ord(Int)\n\
               min = (x: A, y: A) -> (x |> lt(y)) |> (true = _ -> x, false = _ -> y): A & A: Ord\n";
    assert_eq!(run(&format!("{ord}min(3, 5)")), "3");
    assert_eq!(run(&format!("{ord}min(9, 4)")), "4");
    // a bounded call with no matching impl in scope is a clean runtime error
    let err = run_err(
        "min = (x: A, y: A) -> (x |> lt(y)) |> (true = _ -> x, false = _ -> y): A & A: Ord\nmin(3, 5)",
    );
    assert!(err.contains("no impl `Ord(Int)`"), "got: {err}");
}

#[test]
fn checker_impl_resolution_and_coherence() {
    // a bounded call needs a registered impl for the resolved type
    let with_impl = "int_ord = (lt = (x: Int, y: Int) -> x < y: Bool): Ord(Int)\n\
                     min = (x: A, y: A) -> x: A & A: Ord\nmin(3, 5)";
    assert!(check(with_impl).0);
    // missing impl is an error naming the trait, type, and constraint
    let (ok, err) = check("min = (x: A, y: A) -> x: A & A: Ord\nmin(3, 5)");
    assert!(!ok && err.contains("no impl `Ord(Int)`"), "got: {err}");
    // two impls for the same (trait, type) overlap — the coherence error
    let dup = "a_ord = (lt = (x: Int, y: Int) -> x < y: Bool): Ord(Int)\n\
               b_ord = (lt = (x: Int, y: Int) -> x < y: Bool): Ord(Int)\na_ord";
    let (ok, err) = check(dup);
    assert!(!ok && err.contains("overlapping impls"), "got: {err}");
}

#[test]
fn impls_are_top_level_only() {
    // a record ascribed to a trait type nested in a block is rejected — impls
    // must be top-level so the impl set is statically knowable
    let nested = "f = () -> {\n  bad = (lt = (x: Int, y: Int) -> x < y: Bool): Ord(Int)\n  bad\n}: Ord(Int)\nf(())";
    let (ok, err) = check(nested);
    assert!(
        !ok && err.contains("must be a top-level item"),
        "got: {err}"
    );
    // a *list* ascribed to List(Int) is not an impl — no spurious registration
    assert!(check("xs = [1, 2, 3]: List(Int)\nxs").0);
    // the runtime agrees with the checker: a block-level impl is NOT registered,
    // so a bounded call can't resolve it — both backends error identically (the
    // tree-walker used to register it, diverging from the VM).
    let nested_run = "f = () -> {\n  int_ord = (lt = (x: Int, y: Int) -> x < y: Bool): Ord(Int)\n  min(3, 5)\n}: Int\nmin = (x: A, y: A) -> (x |> lt(y)) |> (true = _ -> x, false = _ -> y): A & A: Ord\nf(())";
    let err = run_err(nested_run);
    assert!(err.contains("no impl `Ord(Int)`"), "got: {err}");
}

#[test]
fn checker_rejects_unsound_programs() {
    // calling a non-function
    let (ok, err) = check("n = 5: Int\nn(3)");
    assert!(!ok && err.contains("cannot call"), "got: {err}");
    // projecting a field a record doesn't have
    let (ok, err) = check("p = (x = 1, y = 2)\np.z");
    assert!(!ok && err.contains("no field `z`"), "got: {err}");
    // a valid projection still passes and yields the field's type
    assert!(!check("p = (x = 1, y = 2)\nbad = p.x: Str").0);
    // `.arm?` on a non-sum value
    let (ok, err) = check("bad = 5.ok?");
    assert!(!ok && err.contains("expects a sum"), "got: {err}");
}

#[test]
fn checker_is_gradual_within_expressions() {
    // typed-correct code passes
    assert!(check("x: Int = 5\ny = x + 1").0);
    // an unknown (cross-module) constructor used arithmetically stays gradual —
    // `Unknown` absorbs, so a branded value isn't rejected for being used as Int
    assert!(check("area = (r: Shape) -> 3 * shape_radius(r): Int").0);
    // an anonymous lambda's untyped params are exempt (only *bound* functions
    // must annotate), so a higher-order call still checks
    assert!(check("[1, 2, 3].map((x) -> x * 2)").0);
}

#[test]
fn errors_are_clean_and_readable() {
    // unbounded recursion is caught, not a stack-overflow crash
    let err = run_err("loop = (n) -> loop(n + 1)\nloop(0)");
    assert!(err.contains("call depth exceeded"), "got: {err}");

    // type errors name the offending values and the valid operand types
    let err = run_err("1 + \"hi\"");
    assert!(
        err.contains("two Ints") || err.contains("must be Int"),
        "got: {err}"
    );
    // pure arithmetic on a non-int still says Int
    let err = run_err("1 * \"hi\"");
    assert!(err.contains("must be Int"), "got: {err}");

    // parse errors use human token names, not enum debug
    let err = run_err("f(1, 2");
    assert!(err.contains("end of input"), "got: {err}");

    // unbound name
    let err = run_err("nope(3)");
    assert!(err.contains("unbound variable nope"), "got: {err}");
}

#[test]
fn arithmetic_precedence() {
    assert_eq!(run("1 + 2 * 3 ^ 2"), "19");
    assert_eq!(run("2 ^ 2 ^ 3"), "256"); // right-assoc
    assert_eq!(run("10 - 4 - 3"), "3"); // left-assoc
}

#[test]
fn curried_application() {
    assert_eq!(run("add = a -> b -> a + b\nadd 3 4"), "7");
    assert_eq!(run("add = a -> b -> a + b\nadd(3)(4)"), "7");
}

#[test]
fn record_projection() {
    assert_eq!(run("p = (x = 3, y = 4)\np.x ^ 2 + p.y ^ 2"), "25");
}

#[test]
fn dot_is_projection_only() {
    // `.` projects (record member / index / module child) — it never reverse-
    // applies and never matches. Piping a value into a function is `|>`.
    assert_eq!(run("inc = n -> n + 1\n10 |> inc |> inc"), "12");
    let err = run_err("inc = n -> n + 1\n10.inc");
    assert!(
        err.contains("not a call") || err.contains("use `|>`"),
        "got: {err}"
    );
    // projection still works: a record field by name.
    assert_eq!(run("(x = 3, y = 4).x"), "3");
    // a match is NOT `.()` — a handler record is a function `Sum -> C`, applied
    // with `|>` (or `handlers(sum)`). `sum.(handlers)` is a hard error directing
    // to `|>`, on both backends (see vm_error_parity).
    let err = run_err("(1 < 2).(true = _ -> 1, false = _ -> 0)");
    assert!(err.contains("match is `|>`"), "got: {err}");
    // the same match via `|>` works.
    assert_eq!(run("(1 < 2) |> (true = _ -> 1, false = _ -> 0)"), "1");
    // and via direct application (handler record IS a function).
    assert_eq!(run("(true = _ -> 1, false = _ -> 0)(1 < 2)"), "1");
}

#[test]
fn pipe_operator() {
    // `x |> f` is `f(x)`; `x |> f(args)` prepends x as the first argument.
    assert_eq!(run("inc = n -> n + 1\n5 |> inc"), "6");
    assert_eq!(run("inc = n -> n + 1\n(5 |> inc) == inc(5)"), "true");
    assert_eq!(run("[1, 2, 3] |> map((n) -> n * n)"), "[1, 4, 9]");
    // chains read left-to-right; the pipe is looser than arithmetic
    assert_eq!(
        run("[1, 2, 3, 4] |> filter((n) -> n % 2 == 0) |> map((n) -> n * 10)"),
        "[20, 40]"
    );
    assert_eq!(run("inc = n -> n + 1\n2 + 3 |> inc"), "6");
}

#[test]
fn sum_match() {
    let decl = "Shape = circle: Int | square: Int\narea = (circle = r -> 3 * r ^ 2, square = s -> s ^ 2)\n";
    assert_eq!(run(&format!("{decl}(circle = 5) |> area")), "75");
    assert_eq!(run(&format!("{decl}(square = 4) |> area")), "16");
}

#[test]
fn block_scope() {
    assert_eq!(run("{ tmp = 5 * 2; tmp + 1 }"), "11");
}

#[test]
fn closures_capture_by_value() {
    // a closure snapshots x at creation; a later rebinding does not leak in.
    assert_eq!(run("x = 1\nf = ig -> x\nx = 2\nf(0)"), "1");
}

#[test]
fn mutual_recursion() {
    // sibling bindings see each other (shared frame) while rebinding still
    // captures by value.
    let src = "\
is_odd = n -> (n == 0) |> (true = _ -> (false = ()), false = _ -> is_even(n - 1))
is_even = n -> (n == 0) |> (true = _ -> (true = ()), false = _ -> is_odd(n - 1))
is_even(10)";
    assert_eq!(run(src), "true");
}

#[test]
fn pathological_input_errors_not_crashes() {
    // deep nesting and circular structure must error cleanly, never overflow
    // the native stack or hang.
    let deep = format!("{}1{}", "[".repeat(5000), "]".repeat(5000));
    let err = run_err(&deep);
    assert!(err.contains("nested too deeply"), "got: {err}");
}

#[test]
fn records_compare_as_sets() {
    // labeled members match by label regardless of order
    assert_eq!(run("(x = 1, y = 2) == (y = 2, x = 1)"), "true");
    assert_eq!(run("(x = 1, y = 2) == (x = 1, y = 3)"), "false");
    // duplicate-label false positive is gone (bijective label match)
    assert_eq!(run("(x = 1, x = 1) == (x = 1, y = 1)"), "false");
}

#[test]
fn sum_type_equality() {
    assert_eq!(run("Bool = true | false\nBool == Bool"), "true");
    // order-independent
    assert_eq!(run("(true | false) == (false | true)"), "true");
    assert_eq!(run("(a | b) == (a | c)"), "false");
    // bijective, not subset: a duplicate can't double-match (both directions)
    assert_eq!(run("(a | a | b) == (a | b | c)"), "false");
    assert_eq!(run("(a | b | c) == (a | a | b)"), "false");
}

#[test]
fn equality_is_bijective() {
    // genuinely-different duplicate-label multisets are unequal
    assert_eq!(run("(a = 1, a = 1) == (a = 1, a = 2)"), "false");
}

#[test]
fn capture_group_restricts_closure() {
    // an explicit `[x]` group captures x by value
    assert_eq!(run("x = 10\nf = [x](n: Int) -> x + n: Int\nf(5)"), "15");
    // builtins remain reachable under a restricted capture
    assert_eq!(
        run("x = 7\nf = [x](n: Int) -> { print(x) }: Unit\nf(0)"),
        "7"
    );
    // capturing a name that is not in scope is an error
    let err = run_err("f = [ghost](n: Int) -> n: Int\nf(5)");
    assert!(
        err.contains("capture `ghost` is not in scope"),
        "got: {err}"
    );
    // a list literal in argument position is still a list, not a capture group
    assert_eq!(run("[1, 2, 3] |> map((n) -> n * 2)"), "[2, 4, 6]");
}

#[test]
fn capture_group_omitting_a_local_is_unbound() {
    // a `[]` group that omits a needed local makes it unbound — the group's
    // completeness is self-enforcing (omit it and the reference fails).
    let err = run_err(
        "outer = (k: Int) -> {\n  bad = [](n: Int) -> k + n: Int\n  bad(5)\n}: Int\nouter(10)",
    );
    assert!(err.contains("unbound variable k"), "got: {err}");
    // including the capture works
    assert_eq!(
        run(
            "outer = (k: Int) -> {\n  good = [k](n: Int) -> k + n: Int\n  good(5)\n}: Int\nouter(10)"
        ),
        "15"
    );
}

#[test]
fn capture_group_thunk_is_lazy() {
    // `[caps]() -> body` is a thunk: it captures by value and runs when forced,
    // even after the enclosing function has returned.
    let src = "make = (seed: Int) -> {\n  thunk = [seed]() -> seed * 2: Int\n  thunk\n}: Int\n\
               forced = make(21)\nforced(())";
    assert_eq!(run(src), "42");
}

#[test]
fn arm_prop_propagation() {
    // `.ok?` yields the ok payload
    assert_eq!(
        run("f = () -> {\n  x = (ok = 5).ok?\n  (ok = x + 1)\n}\nf(())"),
        "(ok = 6)"
    );
    // `.ok?` on an err propagates the whole value out of the enclosing function
    assert_eq!(
        run("f = () -> {\n  x = (err = \"e\").ok?\n  (ok = x)\n}\nf(())"),
        "(err = \"e\")"
    );
    // `.some?` propagates a none
    assert_eq!(
        run("f = () -> {\n  x = (none = ()).some?\n  (some = x)\n}\nf(())"),
        "none"
    );
    // a real error is not masked by propagation
    let err = run_err("f = () -> {\n  x = first([])\n  (ok = x)\n}\nf(())");
    assert!(err.contains("first of empty list"), "got: {err}");
    // `.arm?` composes inline as an expression
    assert_eq!(run("((ok = 10).ok?) + 5"), "15");
}

#[test]
fn arm_prop_reads_the_values_own_label() {
    // `.arm?` names the KEPT arm and reads the value's own label — no positional
    // tail, no sibling knowledge. Naming the present label unwraps it.
    assert_eq!(
        run("f = () -> {\n  x = (true = ()).true?\n  (ok = \"passed\")\n}\nf(())"),
        "(ok = \"passed\")"
    );
    // naming a different label than the value carries propagates the whole value.
    assert_eq!(
        run("f = () -> {\n  x = (false = ()).true?\n  (ok = \"passed\")\n}\nf(())"),
        "false"
    );
}

#[test]
fn branching_is_a_handler_record_applied() {
    // a Bool match IS the conditional — no `if` keyword; a handler record applied
    // to the sum via `|>` (a function `Sum -> C`, the exponent law).
    assert_eq!(
        run("r = (1 < 2) |> (true = _ -> \"yes\", false = _ -> \"no\")\nr"),
        "\"yes\""
    );
    // multi-way branching nests the match.
    assert_eq!(
        run(
            "f = (n: Int) -> (n == 0) |> (true = _ -> \"z\", false = _ -> (n < 0) |> (true = _ -> \"neg\", false = _ -> \"pos\")): Str\nf(-3)"
        ),
        "\"neg\""
    );
    let body = "c = (n: Int) -> (n == 4) |> (true = _ -> \"hit\", false = _ -> \"miss\"): Str\n";
    assert_eq!(run(&format!("{body}c(4)")), "\"hit\"");
    assert_eq!(run(&format!("{body}c(3)")), "\"miss\"");
    // matching a sum binds a variant's payload; a `_` arm covers the rest.
    assert_eq!(run("r = (some = 7) |> (some = v -> v, _ = _ -> 0)\nr"), "7");
    assert_eq!(
        run("r = (none = ()) |> (some = v -> v, _ = _ -> 0)\nr"),
        "0"
    );
}

#[test]
fn positional_projection_and_unit_arm() {
    // .0/.1 project unlabeled record members by index
    assert_eq!(run("pair = (10, 20)\npair.0"), "10");
    assert_eq!(run("pair = (10, 20)\npair.1"), "20");
    // a bare `Unit ->` arm matches the unit value
    assert_eq!(run(r#"(Unit -> "matched")(())"#), "\"matched\"");
}

#[test]
fn block_argument_is_a_lazy_thunk() {
    // a `{ }` block passed as an argument is deferred, forced by the callee
    assert_eq!(run("force = (t) -> t(())\nforce({ 7 + 8 })"), "15");
    // it is lazy: a block in the untaken branch never runs (no panic on the
    // error inside it, because it is never forced)
    let src = "pick = (c, a, b) -> c |> (true = _ -> a(()), false = _ -> b(()))\n\
               pick(1 < 2, { 10 }, { first([]) })";
    assert_eq!(run(src), "10");
    // a block as a binding RHS or function body stays eager (not a thunk)
    assert_eq!(run("x = { 2 * 3 }\nx"), "6");
}

#[test]
fn std_unless_over_lazy_block() {
    // `unless` is an ordinary std function forcing a lazy block argument
    // (`if` is now a keyword; `unless` shows control flow needs no special form)
    assert_eq!(run("unless(1 > 2, { 7 })"), "7");
    // the false case yields Unit, which prints as nothing at top level
    assert_eq!(run("unless(1 < 2, { 7 })"), "");
    // the untaken branch's block is never evaluated
    assert_eq!(run("unless(1 < 2, { first([]) })"), "");
}

#[test]
fn record_field_with_bare_lambda() {
    // `label = var -> body` is a record field holding a lambda value.
    assert_eq!(
        run("r = (inc = n -> n + 1, dbl = n -> n * 2)\nr.inc(10)"),
        "11"
    );
    // applying a single-handler record to a sum value dispatches by tag
    assert_eq!(
        run("Shape = circle: Int | square: Int\n(circle = 5) |> (circle = r -> r * 3)"),
        "15"
    );
}

#[test]
fn lambda_as_non_last_argument() {
    // an unparenthesized lambda as a non-last argument parses (lambda value,
    // not a match arm)
    assert_eq!(
        run("apply2 = (f, a, b) -> f(a, b)\napply2((x, y) -> x + y, 5, 6)"),
        "11"
    );
    assert_eq!(run("use = (f, n) -> f(n)\nuse(x -> x * 2, 21)"), "42");
    // a record of handlers applied to a sum value dispatches by tag
    assert_eq!(run("(1 < 2) |> (true = _ -> 10, false = _ -> 20)"), "10");
}

#[test]
fn nullary_lambda() {
    assert_eq!(run("f = () -> 42\nf(0)"), "42");
}

#[test]
fn print_unquotes_strings() {
    // print emits a raw string to stdout (no surrounding quotes)
    assert_eq!(run(r#"print("hello")"#), "hello");
    // a bare string *value* at top level still displays quoted, and a string
    // inside a structure stays quoted
    assert_eq!(run(r#""hi""#), "\"hi\"");
    assert_eq!(run(r#"["a", "b"]"#), "[\"a\", \"b\"]");
}

#[test]
fn negation_overflow_is_caught() {
    let err = run_err("x = 0 - 9223372036854775807\n0 - (x - 1)");
    assert!(err.contains("overflow"), "got: {err}");
}

#[test]
fn comparison_yields_bool_tags() {
    assert_eq!(run("(1 < 2) |> (true = _ -> 10, false = _ -> 20)"), "10");
    assert_eq!(run("(3 == 3) |> (true = _ -> 10, false = _ -> 20)"), "10");
    assert_eq!(run("(3 > 5) |> (true = _ -> 10, false = _ -> 20)"), "20");
}

#[test]
fn recursive_factorial() {
    let src = "fact = n -> (n < 1) |> (true = _ -> 1, false = _ -> n * fact (n - 1))\nfact 5";
    assert_eq!(run(src), "120");
}

#[test]
fn wildcard_handler_is_fallback() {
    // a `_` field handles any tag with no dedicated handler
    assert_eq!(run("(ok = 5) |> (err = _ -> 0, _ = v -> v)"), "5");
    assert_eq!(run("(err = \"e\") |> (ok = v -> v, _ = e -> 0)"), "0");
}

#[test]
fn sum_type_declaration() {
    assert_eq!(run("Bool = true | false\nBool"), "true | false");
    // a declared sum displays its variants faithfully, payloads included.
    assert_eq!(
        run("Shape = circle: Int | square: Int | triangle: Int\nShape"),
        "circle: Int | square: Int | triangle: Int"
    );
    // variants may be UNLABELED (a bare type, selected by type not label) —
    // symmetric with a product's unlabeled members. Mixed labeled/unlabeled ok.
    assert_eq!(run("N = Int | Str\nN"), "Int | Str");
    assert_eq!(run("M = Int | a: Int\nM"), "Int | a: Int");
}

#[test]
fn binding_is_case_uniform() {
    // A1 — `=` means "has value" regardless of the binder's case. A PascalCase
    // LHS no longer reinterprets the RHS as a sum declaration (the killed
    // `single_variant_decl`). `Bar = n` binds Bar to n's value, it does not drop
    // it and mint a one-variant sum named `n`.
    assert_eq!(run("n = 42\nBar = n\nBar"), "42");
    // A PascalCase LHS no longer mints a constructor from a bare lowercase RHS
    // name: `bar` is now just an unbound variable (the sum rewrite that used to
    // conjure it is gone). Uniform: a name resolves as a name, or errors.
    assert!(run_err("Foo = bar: Int\nFoo").contains("unbound"));
    // A bound RHS binds uniformly under a PascalCase name.
    assert_eq!(run("v = 5\nFoo = v: Int\nFoo"), "5");
    // Lowercase ascription is unchanged (never depended on case-keying).
    assert_eq!(run("thing = 7\ny = thing: Int\ny"), "7");
    assert_eq!(run("x = 5: Int\nx"), "5");
    // Sum-ness lives in the RHS `|`, not the LHS case: a multi-variant sum still
    // declares and binds its constructors.
    assert_eq!(
        run("Wrap = wrap: Int | none\n(wrap = 9) |> (wrap = v -> v, none = _ -> 0)"),
        "9"
    );
}

#[test]
fn dispatch_on_declared_sum() {
    let src = "Bool = true | false\nf = b -> b |> (true = _ -> 1, false = _ -> 0)\nf (5 > 2)";
    assert_eq!(run(src), "1");
}

#[test]
fn lists_and_builtins() {
    assert_eq!(run("[1, 2, 3] |> length"), "3");
    assert_eq!(run("first [9, 8, 7]"), "9");
    assert_eq!(run("rest [9, 8, 7]"), "[8, 7]");
    assert_eq!(run("prepend(0, [1, 2])"), "[0, 1, 2]");
    assert_eq!(run("[1, 2] + [3, 4]"), "[1, 2, 3, 4]");
    assert_eq!(run("empty []"), "true");
    assert_eq!(run("empty [1]"), "false");
}

#[test]
fn negation_and_modulo() {
    assert_eq!(run("-5 + 3"), "-2");
    assert_eq!(run("-2 ^ 2"), "-4"); // unary minus binds looser than `^`, as in math
    assert_eq!(run("17 % 5"), "2");
    // negation is numeric, not Int-only — floats negate and check
    assert_eq!(run("-3.14"), "-3.14");
    assert!(check("x = -2.5: Float").0);
}

#[test]
fn string_concat() {
    assert_eq!(run(r#""ab" + "cd""#), "\"abcd\"");
}

#[test]
fn structural_equality() {
    assert_eq!(run("[1, 2, 3] == [1, 2, 3]"), "true");
    assert_eq!(run("[1, 2] == [1, 2, 3]"), "false");
    assert_eq!(run(r#""x" == "x""#), "true");
    // a function has no observable structure — `==` on it is an explicit error,
    // not a reflexivity-breaking silent `false`.
    let err = run_err("f = (x) -> x\nf == f");
    assert!(err.contains("cannot compare functions"), "got: {err}");
}

#[test]
fn prelude_list_functions() {
    // collection-first / pipe style
    assert_eq!(run("range(1, 6)"), "[1, 2, 3, 4, 5]");
    assert_eq!(run("[1, 2, 3] |> map((x) -> x * 2)"), "[2, 4, 6]");
    assert_eq!(run("range(1, 7) |> filter((x) -> x % 2 == 0)"), "[2, 4, 6]");
    assert_eq!(run("[1, 2, 3, 4] |> fold(0, (acc, x) -> acc + x)"), "10");
    assert_eq!(run("[1, 2, 3] |> reverse"), "[3, 2, 1]");
    assert_eq!(run("range(1, 11) |> sum_list"), "55");
}

#[test]
fn prelude_bool_ops() {
    assert_eq!(run("not(1 > 2)"), "true");
    assert_eq!(run("and(1 < 2, 3 < 4)"), "true");
    assert_eq!(run("or(1 > 2, 3 > 4)"), "false");
    assert_eq!(run("gte(5, 5)"), "true");
    assert_eq!(run("neq(1, 2)"), "true");
}

#[test]
fn block_arm_inside_match() {
    // a `{ }` block as a match arm keeps its internal newline separators even
    // when the match is wrapped in `(...)`.
    let src = "f = n -> (n > 0) |> (\n  true = _ -> {\n    a = n * 2\n    a + 1\n  },\n  false = _ -> 0)\nf 5";
    assert_eq!(run(src), "11");
}

#[test]
fn native_string_builtins() {
    assert_eq!(run("chars(\"hello\") |> length"), "5");
    assert_eq!(run("join([\"a\", \"b\", \"c\"])"), "\"abc\"");
    assert_eq!(run("read(\"42\") + 8"), "50");
}

#[test]
fn std_str_and_list_extras() {
    assert_eq!(run_in_project("flip", "std.str.flip(\"abc\")"), "\"cba\"");
    assert_eq!(run_in_project("rep", "std.str.rep(\"=\", 3)"), "\"===\"");
    assert_eq!(
        run_in_project("prod", "std.list.product([1, 2, 3, 4])"),
        "24"
    );
    assert_eq!(
        run_in_project("count", "std.list.count([1, 2, 3, 4], std.math.even)"),
        "2"
    );
    // any/all build Bool via `(true = ())` / `(false = ())` — regression: they
    // once returned bare `true`/`false`, which became unbound after the sum-
    // dissolve deleted the constructor fallback (crashed on every call).
    assert_eq!(
        run_in_project("any", "std.list.any([1, 2, 3], (x) -> x > 2)"),
        "true"
    );
    assert_eq!(
        run_in_project("all", "std.list.all([2, 4, 6], (x) -> x % 2 == 0)"),
        "true"
    );
    assert_eq!(
        run_in_project("all_no", "std.list.all([1, 2], (x) -> x % 2 == 0)"),
        "false"
    );
}

// Regressions from the adversarial review of the sum-dissolve (.arm? / .()-kill /
// Ctor-Tagged removal / D8). Each was a real defect the happy-path tests missed.
#[test]
fn arm_prop_positional_index_is_rejected() {
    // `.arm?` names a variant label; a positional `.0?` is undefined and must be a
    // parse error, not a silent degrade to plain projection (which dropped the `?`).
    let err = run_err("f = v -> { p = v.0?\n p }\nf((err = 42))");
    assert!(
        err.contains("unexpected `?`") || err.contains('?'),
        "got: {err}"
    );
}

#[test]
fn type_member_call_is_error_on_both_backends() {
    // `Point.x(5)` projects the member's *type* then applies it — a non-function
    // call. Both backends must fail identically (the VM once errored earlier, at
    // projection, with a different message).
    let src = "Point = (x: Int, y: Int)\nPoint.x(5)";
    let (tree, vm) = (run_err(src), {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.al");
        std::fs::write(&path, src).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_alda"))
            .env("ALDA_VM", "1")
            .arg(&path)
            .output()
            .unwrap();
        String::from_utf8(out.stderr).unwrap()
    });
    assert!(tree.contains("cannot call"), "tree: {tree}");
    assert!(vm.contains("cannot call"), "vm: {vm}");
}

#[test]
fn checker_rejects_unknown_arm_and_type_record_call() {
    // `.arm?` naming a label that is no variant of a fully-known sum is dead code
    // — a static error, not a silent gradual pass.
    let (ok, err) = check(
        "Result = ok: Int | err: Str\nf = (x: Result) -> { n = x.blorp?\n n }: Result\nf((ok = 5))",
    );
    assert!(!ok && err.contains("blorp"), "got: {err}");
    // a valid arm still checks clean (no false positive from the above).
    assert!(
        check("Result = ok: Int | err: Str\nf = (x: Result) -> { n = x.ok?\n (ok = n) }: Result\nf((ok = 5))").0
    );
    // a type-record is not callable — the checker must reject the call, matching
    // the runtime, not swallow it via the gradual product-application arm.
    let (ok, err) = check("bad = (x: Str, y: Int)((ok = 5))");
    assert!(!ok && err.contains("not a function"), "got: {err}");
}

#[test]
fn folder_self_module_resolves_by_name() {
    // a folder `geo/` containing a same-named `geo/geo.al` resolves `geo` to
    // that self-module (al's `mod.al` analogue, named after the folder) — so
    // `geo(...)` is the module, not a Dir of files. A folder without it stays a
    // Dir (`multifolder_project` covers that).
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(
        root.join(".seed.al"),
        "name = \"demo\"\nprelude = []\nname, prelude",
    )
    .unwrap();
    std::fs::create_dir(root.join("geo")).unwrap();
    std::fs::write(
        root.join("geo/geo.al"),
        "square = (s: Int) -> s * s: Int\nsquare",
    )
    .unwrap();
    std::fs::write(root.join("main.al"), "geo(4)").unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_alda"))
        .arg(root.join("main.al"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "16");
}

#[test]
fn dumb_by_default_without_prelude() {
    // std must be opt-in: a snippet in a tempdir (no .seed.al) can't see std.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.al");
    std::fs::write(&path, "std.math.gcd(4)(6)").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_alda"))
        .arg(&path)
        .output()
        .unwrap();
    assert!(!output.status.success(), "std resolved without a prelude");
}

#[test]
fn src_layout_resolves_sources_under_src() {
    // A structured project keeps sources under `src/` (Rust-like) with the
    // manifest above it; the ambient namespace root is `src/`, so a sibling
    // module resolves without naming `src`. Pods/manifest stay at the root.
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join(".seed.al"), "name = \"demo\"\n(name = name)").unwrap();
    std::fs::create_dir_all(root.join("src/lib")).unwrap();
    std::fs::write(
        root.join("src/lib/math.al"),
        "triple = (n: Int) -> n * 3: Int\ntriple",
    )
    .unwrap();
    std::fs::write(root.join("src/main.al"), "lib.math(14)").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_alda"))
        .arg(root.join("src/main.al"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "src-layout project failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "42");
}

#[test]
fn multifolder_project() {
    // A project's own subdirectories resolve ambiently (not pod-gated): a file
    // in a `lib/` subfolder is reachable as `lib.name.member` from main, with
    // `.seed.al` marking the root. Built in a tempdir so it tests the resolver
    // without shipping a multi-file example.
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join(".seed.al"), "name = \"demo\"\n(name = name)").unwrap();
    std::fs::create_dir(root.join("lib")).unwrap();
    std::fs::write(
        root.join("lib/math.al"),
        "double = (n: Int) -> n * 2: Int\ndouble",
    )
    .unwrap();
    std::fs::write(root.join("main.al"), "lib.math(21)").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_alda"))
        .arg(root.join("main.al"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "multifolder project failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "42");
}

#[test]
fn tour_example_runs() {
    // the tour walks every core feature; assert its full output so a regression
    // in any one (records, match, generics, capture) surfaces here.
    let root = env!("CARGO_MANIFEST_DIR");
    let path = format!("{root}/examples/tour/src/main.al");
    let output = Command::new(env!("CARGO_BIN_EXE_alda"))
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "tour failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "(total = 10, dist = 25, evens = 220, area = 75, fact = 120, \
         sign = \"negative\", checked = 42, quartered = (ok = 5), smaller = 3, \
         circle = 3.0, words = [\"a\", \"b\", \"c\"], initials = \"hel\", \
         echoed = \"al\", add10 = 15, forced = 42)"
    );
}

#[test]
fn field_shorthand() {
    // a lone variable labels itself: `x, y` == `x = x, y = y`
    assert_eq!(run("x = 1\ny = 2\n(x, y)"), "(x = 1, y = 2)");
    // mixed with explicit fields
    assert_eq!(run("a = 5\n(a, b = 9)"), "(a = 5, b = 9)");
}

#[test]
fn module_is_a_record() {
    // a block returning a shorthand record is a module; the private helper is
    // simply absent from the exported record. Mutual reference works because
    // the block is a scope.
    let src = "\
m = {
  helper = (n: Int) -> n + 1
  double = (n: Int) -> helper(n) * 2
  quad   = (n: Int) -> double(double(n))
  double, quad
}
m.quad(3)";
    // double(3) = (3+1)*2 = 8; quad(3) = double(8) = (8+1)*2 = 18
    assert_eq!(run(src), "18");
}

#[test]
fn record_display() {
    assert_eq!(run("(x = 1, y = 2)"), "(x = 1, y = 2)");
    assert_eq!(run("1, 2"), "(1, 2)");
}

/// Run a snippet on the bytecode VM (ALDA_VM=1), returning trimmed stdout.
fn run_vm(src: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snippet.al");
    std::fs::write(&path, src).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_alda"))
        .env("ALDA_VM", "1")
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "vm exited non-zero: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

#[test]
fn vm_matches_tree_walker() {
    // The bytecode VM must produce byte-identical output to the tree-walker
    // across every construct. Each snippet runs on both backends; they agree.
    let snippets = [
        // arithmetic, precedence, records, projection
        "1 + 2 * 3 ^ 2",
        "p = (x = 3, y = 4)\np.x ^ 2 + p.y ^ 2",
        "pair = (10, 20)\npair.0 + pair.1",
        // closures, capture-by-value, rebind
        "x = 1\nf = (i) -> x\nx = 2\nf(0)",
        "{ a = 1\n  a = a + 1\n  a }",
        // mutual recursion + match-as-conditional
        "is_even = (n) -> (n == 0) |> (true = _ -> (true = ()), false = _ -> is_odd(n - 1))\n\
         is_odd = (n) -> (n == 0) |> (true = _ -> (false = ()), false = _ -> is_even(n - 1))\nis_even(10)",
        // total-elimination branching, nested; sum match binds a payload
        "(1 < 2) |> (true = _ -> \"y\", false = _ -> \"n\")",
        "f = (n: Int) -> (n == 0) |> (true = _ -> \"z\", false = _ -> (n < 0) |> (true = _ -> \"neg\", false = _ -> \"pos\")): Str\nf(-3)",
        "v = 9\nr = (some = 1) |> (some = v -> v, _ = _ -> 0)\n(r, v)",
        // two-way branch via nested total elimination (replaces the old ret-guard)
        "f = (n: Int) -> (n > 5) |> (true = _ -> \"big\", false = _ -> \"small\"): Str\nf(9)",
        // .arm? unwrap + propagate
        "f = () -> {\n  x = (ok = 5).ok?\n  (ok = x + 1)\n}\nf(())",
        "f = () -> {\n  x = (err = \"e\").ok?\n  (ok = x)\n}\nf(())",
        "((ok = 10).ok?) + 5",
        // a match arm is propagation-transparent: `.arm?` inside a handler
        // unwinds to the enclosing function (like an `if` branch), not absorbed.
        "f = (n: Int) -> {\n  x = (n > 0) |> (true = _ -> (err = \"bad\").ok?, false = _ -> (ok = 0))\n  (ok = 99)\n}\nf(5)",
        // capture groups + thunks
        "adder = (b: Int) -> {\n  s = [b](n: Int) -> b + n: Int\n  s\n}: (Int) -> Int\nadder(10)(5)",
        // lists, higher-order, pipe chains
        "[1, 2, 3, 4] |> filter((n) -> n % 2 == 0) |> map((n) -> n * n)",
        "range(1, 11) |> fold(0, (acc, x) -> acc + x)",
        // sums, construction, display; pipe into a handler record
        "Shape = circle: Int | square: Int\narea = (circle = r -> 3 * r, square = s -> s)\n(circle = 5) |> area",
        "(some = (some = 1))",
        // a type-record evaluates to a type-value on both backends (full-B);
        // projecting a member yields the member's type.
        "Point = (x: Int, y: Int)\nPoint",
        "Point = (x: Int, y: Int)\nPoint.x",
        // recursion runs *in* the VM (bodies compile, not delegate)
        "fib = (n: Int) -> (n < 2) |> (true = _ -> n, false = _ -> fib(n - 1) + fib(n - 2)): Int\nfib(15)",
        // a function body that itself pipes through higher-order std
        "sq = (xs: List) -> xs |> map((n) -> n * n): List\nsq([1, 2, 3]) |> sum_list",
        // float arithmetic
        "circle = (r: Float) -> 3.0 * r * r: Float\ncircle(2.5)",
        // a bounded call resolving + running through a trait dictionary
        "int_ord = (lt = (x: Int, y: Int) -> x < y: Bool): Ord(Int)\n\
         min = (x: A, y: A) -> (x |> lt(y)) |> (true = _ -> x, false = _ -> y): A & A: Ord\nmin(9, 4)",
        // record-of-handlers dispatch through the `_` fallback field
        "(ok = 5) |> (err = _ -> 0, _ = v -> v)",
        // `.some?` on a none propagates it out of the enclosing function
        "f = () -> {\n  x = (none = ()).some?\n  (some = x)\n}\nf(())",
        // a match arm binding (its payload binder + block-local bindings)
        // shadowing an outer name must not leak out of the arm (regression)
        "f = (n: Int) -> {\n  v = 777\n  (some = 99) |> (some = v -> { x = 42\n    x }, _ = _ -> 0)\n  v\n}: Int\nf(0)",
    ];
    for src in snippets {
        assert_eq!(run_vm(src), run(src), "VM/tree-walker mismatch for:\n{src}");
    }
}

#[test]
fn vm_error_parity() {
    // Errors must match between backends: same exit code (clean 1, not a crash).
    let failing = [
        "first([])",
        "1 + \"x\"",
        "nope(3)",
        "n = 5: Int\nn(3)",
        // `.()` match is gone — an error on both backends, not a silent divergence
        "(1 < 2).(true = _ -> 1, false = _ -> 0)",
        "loop = (n) -> loop(n + 1)\nloop(0)",
        // deep finite recursion past MAX_DEPTH must hit the guard cleanly on
        // BOTH backends (exit 1), never overflow the native stack (exit 134)
        "c = (n: Int) -> (n == 0) |> (true = _ -> 0, false = _ -> c(n - 1)): Int\nc(100001)",
    ];
    for src in failing {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("snippet.al");
        std::fs::write(&path, src).unwrap();
        let vm = Command::new(env!("CARGO_BIN_EXE_alda"))
            .env("ALDA_VM", "1")
            .arg(&path)
            .output()
            .unwrap();
        let tree = Command::new(env!("CARGO_BIN_EXE_alda"))
            .arg(&path)
            .output()
            .unwrap();
        assert_eq!(
            vm.status.code(),
            tree.status.code(),
            "exit-code mismatch for:\n{src}"
        );
        assert_eq!(
            vm.status.code(),
            Some(1),
            "expected clean exit 1 for:\n{src}"
        );
    }
}

#[test]
fn vm_artifact_cache() {
    // On the VM, a run compiles the program to a `tgt/<stem>-<hash>.alc`
    // artifact, reloads it on the next run, and rebuilds when the source
    // changes — `compile → artifact → run`, with content-hash freshness.
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join(".seed.al"), "name = \"demo\"\n(name = name)").unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    let main = root.join("src/main.al");
    let vm_run = |main: &std::path::Path| {
        let out = Command::new(env!("CARGO_BIN_EXE_alda"))
            .env("ALDA_VM", "1")
            .arg(main)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };

    // Cold run: produces the artifact.
    std::fs::write(&main, "add = (a: Int, b: Int) -> a + b: Int\nadd(20, 22)").unwrap();
    assert_eq!(vm_run(&main), "42");
    let tgt = root.join("tgt");
    let count = |dir: &std::path::Path| std::fs::read_dir(dir).unwrap().count();
    assert_eq!(count(&tgt), 1, "cold run should write one artifact");

    // Warm run: same source, artifact reused (still one file), same output.
    assert_eq!(vm_run(&main), "42");
    assert_eq!(count(&tgt), 1, "warm run should not write a new artifact");

    // Edit the source: a new hash → a new artifact, new result.
    std::fs::write(&main, "add = (a: Int, b: Int) -> a + b: Int\nadd(1, 2)").unwrap();
    assert_eq!(vm_run(&main), "3");
    assert_eq!(count(&tgt), 2, "an edit should produce a fresh artifact");

    // A corrupt artifact must not break a run — fall back to parsing.
    for entry in std::fs::read_dir(&tgt).unwrap() {
        std::fs::write(entry.unwrap().path(), b"garbage").unwrap();
    }
    assert_eq!(vm_run(&main), "3");
}

#[test]
fn vm_artifact_formats() {
    // The artifact is human-readable JSON by default; `ALDA_ARTIFACT=bin`
    // writes a compact binary instead. Either is loadable (the reader
    // auto-detects), so a binary artifact reloads under the default reader.
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join(".seed.al"), "name = \"demo\"\n(name = name)").unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    let main = root.join("src/main.al");
    std::fs::write(&main, "21 + 21").unwrap();
    let tgt = root.join("tgt");
    let alc = |tgt: &std::path::Path| {
        let entry = std::fs::read_dir(tgt).unwrap().next().unwrap().unwrap();
        std::fs::read(entry.path()).unwrap()
    };
    let run = |encoding: Option<&str>| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_alda"));
        cmd.env("ALDA_VM", "1");
        if let Some(value) = encoding {
            cmd.env("ALDA_ARTIFACT", value);
        }
        let out = cmd.arg(&main).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };

    // Default → readable JSON (valid UTF-8, opens as text, starts with `{`).
    assert_eq!(run(None), "42");
    let json = String::from_utf8(alc(&tgt)).expect("default artifact is UTF-8 text");
    assert!(
        json.trim_start().starts_with('{'),
        "default artifact is JSON"
    );
    assert!(
        json.contains("\"version\""),
        "JSON artifact is readable: {json}"
    );

    // Binary → not a JSON document (doesn't begin with `{`); still loads under
    // the default reader, since the loader auto-detects the encoding.
    std::fs::remove_dir_all(&tgt).unwrap();
    assert_eq!(run(Some("bin")), "42");
    assert_ne!(
        alc(&tgt).first(),
        Some(&b'{'),
        "binary artifact is not JSON"
    );
    assert_eq!(run(None), "42", "default reader loads a binary artifact");
}
