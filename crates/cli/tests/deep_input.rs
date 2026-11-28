//! Every rule on long operator chains and deep nesting: parsers build left-associative
//! chains in a loop, so a chain of n operands is a tree n levels deep. A rule or helper that
//! recurses once per level would overflow the stack, which aborts the process.

use std::thread;

use tx0_config::{Effective, Level};
use tx0_rule::{LanguagePack, Rule, analyze};

/// Operands per chain. On a 2 MiB stack, the C rules overflowed from 20,000.
const TERMS: usize = 5_000;

/// The stack the rules run on here, far smaller than the one the checker gives its workers,
/// so a rule that recurses once per level fails here long before it fails a user.
const STACK: usize = 256 << 10;

fn effective(rule: &dyn Rule) -> Effective {
    let info = rule.info();
    Effective {
        rule: info.id.clone(),
        level: if info.level == Level::Off { Level::Warning } else { info.level },
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    }
}

fn chain(operand: &str, operator: &str) -> String {
    let mut out = String::with_capacity(TERMS * (operand.len() + operator.len() + 2));
    for i in 0..TERMS {
        if i > 0 {
            out.push(' ');
            out.push_str(operator);
            out.push(' ');
        }
        out.push_str(operand);
    }
    out
}

/// Runs every rule of the pack that handles `path` on each text, on a thread with a small
/// stack, and fails if one of them does not come back.
fn survives(pack: &LanguagePack, path: &str, texts: Vec<(String, String)>) {
    assert!(pack.handles(path), "{path}");
    let effective: Vec<Effective> = pack.rules.iter().map(|r| effective(r.as_ref())).collect();
    let rules: Vec<(&dyn Rule, &Effective)> =
        pack.rules.iter().map(AsRef::as_ref).zip(effective.iter()).collect();
    for (name, text) in texts {
        thread::scope(|scope| {
            let worker = thread::Builder::new()
                .stack_size(STACK)
                .spawn_scoped(scope, || {
                    let _ = analyze(pack, &rules, path, &text);
                })
                .expect("spawn a worker");
            assert!(worker.join().is_ok(), "{path}: {name}");
        });
    }
}

fn binary_chains(operators: &[&str], wrap: impl Fn(&str) -> String) -> Vec<(String, String)> {
    operators.iter().map(|op| (format!("`{op}` chain"), wrap(&chain("a", op)))).collect()
}

fn postfix_chain(start: &str, step: &str) -> String {
    let mut out = String::from(start);
    for _ in 0..TERMS {
        out.push_str(step);
    }
    out
}

#[test]
fn c_rules_survive_long_chains() {
    let wrap = |e: &str| format!("int f(int a, int *p) {{ return {e}; }}\n");
    let mut texts = binary_chains(&["+", "-", "*", "<<", "==", "|", "&&", "||", ","], wrap);
    texts.push(("literal sum".into(), wrap(&chain("1", "+"))));
    texts.push(("literal product".into(), wrap(&chain("2", "*"))));
    texts.push(("calls".into(), wrap(&postfix_chain("a", "()"))));
    texts.push(("indexes".into(), wrap(&postfix_chain("p", "[0]"))));
    texts.push(("members".into(), wrap(&postfix_chain("a", ".b"))));
    survives(&tx0_c_rules::pack(), "a.c", texts);
}

#[test]
fn go_rules_survive_long_chains() {
    let wrap = |e: &str| format!("package p\n\nfunc f(a int) {{\n\t_ = {e}\n}}\n");
    let mut texts = binary_chains(&["+", "-", "*", "<<", "==", "|", "&^", "&&", "||"], wrap);
    texts.push(("literal sum".into(), wrap(&chain("1", "+"))));
    texts.push(("string sum".into(), wrap(&chain("\"s\"", "+"))));
    texts.push(("calls".into(), wrap(&postfix_chain("a", "()"))));
    texts.push(("indexes".into(), wrap(&postfix_chain("a", "[0]"))));
    texts.push(("selectors".into(), wrap(&postfix_chain("a", ".b"))));
    texts.push(("method calls".into(), wrap(&postfix_chain("a", ".b()"))));
    survives(&tx0_go_rules::pack(), "a.go", texts);
}

#[test]
fn java_rules_survive_long_chains() {
    let wrap = |e: &str| format!("class A {{\n  Object f(int a) {{\n    return {e};\n  }}\n}}\n");
    let mut texts = binary_chains(
        // `&&` and `||` are left out while dereference-of-null takes quadratic time on them.
        &["+", "-", "*", "<<", "==", "|"],
        wrap,
    );
    texts.push(("literal sum".into(), wrap(&chain("1", "+"))));
    texts.push(("string sum".into(), wrap(&chain("\"s\"", "+"))));
    texts.push(("method calls".into(), wrap(&postfix_chain("a", ".b()"))));
    texts.push(("fields".into(), wrap(&postfix_chain("a", ".b"))));
    texts.push(("indexes".into(), wrap(&postfix_chain("a", "[0]"))));
    survives(&tx0_java_rules::pack(), "A.java", texts);
}

#[test]
fn python_rules_survive_long_chains() {
    let wrap = |e: &str| format!("def f(a):\n    return {e}\n");
    let mut texts = binary_chains(
        // Comparison chains are left out while identical-operands takes quadratic time on them.
        &["+", "-", "*", "**", "|", "and", "or", "=="],
        wrap,
    );
    texts.push(("literal sum".into(), wrap(&chain("1", "+"))));
    texts.push(("string sum".into(), wrap(&chain("'s'", "+"))));
    texts.push(("calls".into(), wrap(&postfix_chain("a", "()"))));
    texts.push(("attributes".into(), wrap(&postfix_chain("a", ".b"))));
    texts.push(("method calls".into(), wrap(&postfix_chain("a", ".b()"))));
    texts.push(("subscripts".into(), wrap(&postfix_chain("a", "[0]"))));
    survives(&tx0_python_rules::pack(), "a.py", texts);
}

#[test]
fn javascript_and_typescript_rules_survive_long_chains() {
    let wrap = |e: &str| format!("function f(a) {{\n  return {e};\n}}\n");
    let operators = ["+", "-", "*", "**", "===", "|", "&&", "||", "??", ","];
    // TSX has the rules and the expression grammar of TypeScript.
    for (pack, path) in tx0_ts_rules::packs().iter().zip(["a.js", "a.ts"]) {
        let mut texts = binary_chains(&operators, wrap);
        texts.push(("literal sum".into(), wrap(&chain("1", "+"))));
        // String sums are left out while glued-quoted-strings takes quadratic time on them.
        texts.push(("calls".into(), wrap(&postfix_chain("a", "()"))));
        texts.push(("members".into(), wrap(&postfix_chain("a", ".b"))));
        texts.push(("optional members".into(), wrap(&postfix_chain("a", "?.b"))));
        texts.push(("method calls".into(), wrap(&postfix_chain("a", ".b()"))));
        texts.push(("indexes".into(), wrap(&postfix_chain("a", "[0]"))));
        survives(pack, path, texts);
    }
}

#[test]
fn kotlin_rules_survive_long_chains() {
    let wrap = |e: &str| format!("fun f(a: Int): Any {{\n    return {e}\n}}\n");
    let mut texts = binary_chains(&["+", "-", "*", "==", "&&", "||", "?:", "or"], wrap);
    texts.push(("literal sum".into(), wrap(&chain("1", "+"))));
    texts.push(("string sum".into(), wrap(&chain("\"s\"", "+"))));
    texts.push(("calls".into(), wrap(&postfix_chain("a", "()"))));
    texts.push(("members".into(), wrap(&postfix_chain("a", ".b"))));
    texts.push(("safe members".into(), wrap(&postfix_chain("a", "?.b"))));
    texts.push(("method calls".into(), wrap(&postfix_chain("a", ".b()"))));
    texts.push(("indexes".into(), wrap(&postfix_chain("a", "[0]"))));
    texts.push(("assertions".into(), wrap(&postfix_chain("a", "!!"))));
    survives(&tx0_kotlin_rules::pack(), "a.kt", texts);
}

#[test]
fn rust_rules_survive_long_chains() {
    let wrap = |e: &str| format!("fn f(a: i32) -> i32 {{\n    {e}\n}}\n");
    let mut texts = binary_chains(&["+", "-", "*", "<<", "==", "|", "&&", "||"], wrap);
    texts.push(("literal sum".into(), wrap(&chain("1", "+"))));
    texts.push(("calls".into(), wrap(&postfix_chain("a", "()"))));
    texts.push(("fields".into(), wrap(&postfix_chain("a", ".b"))));
    texts.push(("method calls".into(), wrap(&postfix_chain("a", ".b()"))));
    texts.push(("indexes".into(), wrap(&postfix_chain("a", "[0]"))));
    texts.push(("tries".into(), wrap(&postfix_chain("a", "?"))));
    survives(&tx0_rust_rules::pack(), "a.rs", texts);
}
