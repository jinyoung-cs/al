#![allow(missing_docs, reason = "integration tests")]

use std::process::Command;

/// Run a snippet through the built `al` binary, return trimmed stdout.
fn run(src: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snippet.al");
    std::fs::write(&path, src).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_al"))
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
    assert_eq!(run("p = x = 3, y = 4\np.x ^ 2 + p.y ^ 2"), "25");
}

#[test]
fn reverse_apply_pipe() {
    assert_eq!(run("inc = n -> n + 1\n10.inc.inc"), "12");
}

#[test]
fn sum_match() {
    let src = "area = r: Circle -> 3 * r ^ 2, s: Square -> s ^ 2\n(Circle 5).area";
    assert_eq!(run(src), "75");
    let src = "area = r: Circle -> 3 * r ^ 2, s: Square -> s ^ 2\n(Square 4).area";
    assert_eq!(run(src), "16");
}

#[test]
fn block_scope() {
    assert_eq!(run("{ tmp = 5 * 2; tmp + 1 }"), "11");
}

#[test]
fn comparison_yields_bool_tags() {
    assert_eq!(run("(1 < 2).(t: True -> 10, f: False -> 20)"), "10");
    assert_eq!(run("(3 == 3).(t: True -> 10, f: False -> 20)"), "10");
    assert_eq!(run("(3 > 5).(t: True -> 10, f: False -> 20)"), "20");
}

#[test]
fn recursive_factorial() {
    let src = "fact = n -> (n < 1).(t: True -> 1, f: False -> n * fact (n - 1))\nfact 5";
    assert_eq!(run(src), "120");
}

#[test]
fn record_display() {
    assert_eq!(run("(x = 1, y = 2)"), "(x = 1, y = 2)");
    assert_eq!(run("1, 2"), "(1, 2)");
}
