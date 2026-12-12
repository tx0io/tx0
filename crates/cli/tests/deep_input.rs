//! Every rule on long operator chains and deep nesting: parsers build left-associative
//! chains in a loop, so a chain of n operands is a tree n levels deep. A rule or helper that
//! recurses once per level would overflow the stack, which aborts the process, and a rule
//! that compares every operand with every other takes time that grows with the square of
//! the chain, which on generated code is as bad as a hang.

use std::fmt::Write as _;
use std::thread;
use std::time::{Duration, Instant};

use tx0_config::{Effective, Level};
use tx0_rule::{LanguagePack, Rule, analyze};

/// Operands per chain. On a 2 MiB stack, the C rules overflowed from 20,000.
const TERMS: usize = 5_000;

/// Levels of nested parentheses: deep, but below the limit where each parser stops nesting
/// and makes an error node, so that the rules see the whole depth.
const NESTING: usize = 150;

/// The stack the rules run on here, far smaller than the one the checker gives its workers,
/// so a rule that recurses once per level fails here long before it fails a user.
const STACK: usize = 256 << 10;

/// Operands of the long chain when the growth of the time is measured. Only optimized
/// builds measure it, since in a debug build the copying of texts dominates. The short
/// chain has a sixteenth of them.
const TIMED_TERMS: usize = 20_000;

/// How much longer a chain sixteen times as long may take. Linear work takes sixteen times
/// as long and quadratic work 256 times. A tree that no longer fits the caches takes all
/// rules of a pack to about eleven times for four times the input, so to some forty times
/// here; the margin to quadratic growth stays wide on both sides.
const GROWTH: f64 = 80.0;

/// Below this, what the rules add to parsing is too short to compare.
const MEASURABLE: Duration = Duration::from_millis(50);

fn effective(rule: &dyn Rule) -> Effective {
    let info = rule.info();
    Effective {
        rule: info.id.clone(),
        level: if info.level == Level::Off { Level::Warning } else { info.level },
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    }
}

fn chain(operand: &str, operator: &str, terms: usize) -> String {
    let mut out = String::with_capacity(terms * (operand.len() + operator.len() + 2));
    for i in 0..terms {
        if i > 0 {
            out.push(' ');
            out.push_str(operator);
            out.push(' ');
        }
        out.push_str(operand);
    }
    out
}

fn postfix_chain(start: &str, step: &str, terms: usize) -> String {
    let mut out = String::from(start);
    for _ in 0..terms {
        out.push_str(step);
    }
    out
}

fn nested(open: &str, inner: &str, close: &str, terms: usize) -> String {
    format!("{}{inner}{}", open.repeat(terms), close.repeat(terms))
}

/// The inputs of one language with `terms` operands each, by name.
type Texts = fn(usize) -> Vec<(String, String)>;

/// Runs `rules` on `text` on a thread with a stack of `stack` bytes and gives the processor
/// time it took (elapsed time where the system has no clock per thread, which other work on
/// the machine inflates), or `None` if the thread did not come back.
fn timed(
    pack: &LanguagePack,
    rules: &[(&dyn Rule, &Effective)],
    path: &str,
    text: &str,
    stack: usize,
) -> Option<Duration> {
    thread::scope(|scope| {
        let worker = thread::Builder::new()
            .stack_size(stack)
            .spawn_scoped(scope, || {
                let (start, cpu) = (Instant::now(), tx0_sys::cpu::thread_time());
                let _ = analyze(pack, rules, path, text);
                match (cpu, tx0_sys::cpu::thread_time()) {
                    (Some(before), Some(after)) => after.saturating_sub(before),
                    _ => start.elapsed(),
                }
            })
            .expect("spawn a worker");
        worker.join().ok()
    })
}

/// The shortest of three runs, on a stack large enough for any depth.
fn best(pack: &LanguagePack, rules: &[(&dyn Rule, &Effective)], path: &str, text: &str) -> Duration {
    (0..3).filter_map(|_| timed(pack, rules, path, text, 64 << 20)).min().unwrap_or(Duration::ZERO)
}

fn ratio(long: Duration, short: Duration) -> f64 {
    long.as_secs_f64() / short.as_secs_f64().max(1e-9)
}

/// Runs every rule of the pack that handles `path` on each text, on a thread with a small
/// stack, and fails if one of them does not come back. In an optimized build, also fails
/// if the time the rules add to parsing grows faster than linearly with the length of a
/// chain, and names the rules that do.
fn survives(pack: &LanguagePack, path: &str, texts: Texts) {
    // A pack without extensions reads every file no other pack reads.
    assert!(pack.handles(path) || pack.extensions.is_empty(), "{path}");
    let effective: Vec<Effective> = pack.rules.iter().map(|r| effective(r.as_ref())).collect();
    let rules: Vec<(&dyn Rule, &Effective)> =
        pack.rules.iter().map(AsRef::as_ref).zip(effective.iter()).collect();
    let mut problems = Vec::new();
    for (name, text) in texts(TERMS) {
        // A text the pack takes for generated or minified is never given to the rules, which
        // would make the rest of this test pass on nothing.
        if (pack.generated)(&text) || tx0_rule::vendored::minified(path, &text) {
            problems.push(format!("{path}: {name}: the file is left out as generated or minified"));
        }
        if timed(pack, &rules, path, &text, STACK).is_none() {
            problems.push(format!("{path}: {name}: a rule did not come back"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    if cfg!(debug_assertions) {
        return;
    }
    let short = texts(TIMED_TERMS / 16);
    for ((name, text), (_, short_text)) in texts(TIMED_TERMS).into_iter().zip(short) {
        // Parsing has its own budget in the tests of each parser; here only what the rules
        // add to it counts.
        let (parse_long, parse_short) = (best(pack, &[], path, &text), best(pack, &[], path, &short_text));
        let cost = |rules: &[(&dyn Rule, &Effective)]| {
            let long = best(pack, rules, path, &text).saturating_sub(parse_long);
            (long, best(pack, rules, path, &short_text).saturating_sub(parse_short))
        };
        // A busy machine makes single measurements too slow, never too fast, so a chain counts
        // as too slow only when three measurements in a row say so.
        let (mut long, mut quick) = cost(&rules);
        for _ in 0..2 {
            if long < MEASURABLE || ratio(long, quick) <= GROWTH {
                break;
            }
            (long, quick) = cost(&rules);
        }
        if long < MEASURABLE || ratio(long, quick) <= GROWTH {
            continue;
        }
        // Only rules that take a measurable time on the long chain are measured twice.
        let slow: Vec<String> = rules
            .iter()
            .filter(|&&one| {
                let alone = timed(pack, &[one], path, &text, 64 << 20).unwrap_or(Duration::ZERO);
                alone.saturating_sub(parse_long) >= MEASURABLE
            })
            .filter_map(|&one| {
                let (long, quick) = cost(&[one]);
                (long >= MEASURABLE && ratio(long, quick) > GROWTH).then(|| one.0.info().id.clone())
            })
            .collect();
        problems.push(format!(
            "{path}: {name}: {:.1} times as long for sixteen times the input, from {}",
            ratio(long, quick),
            if slow.is_empty() { "the rules together".to_owned() } else { slow.join(", ") }
        ));
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// A function of one `if` and `terms - 1` `else if` branches, as in generated dispatch code.
/// Each `else if` nests the next one, so the chain is a tree `terms` levels deep.
fn else_if_chain(head: &str, tail: &str, terms: usize) -> String {
    let mut out = format!("{head}  if (a == 0) {{ return 0; }}\n");
    for i in 1..terms {
        let _ = writeln!(out, "  else if (a == {i}) {{ return {i}; }}");
    }
    out.push_str(tail);
    out
}

/// [`else_if_chain`] with branches that are single statements, without braces, so that
/// every statement of the chain is a part of the first `if`.
fn unbraced_else_if_chain(head: &str, tail: &str, terms: usize) -> String {
    let mut out = format!("{head}  if (a == 0) return 0;\n");
    for i in 1..terms {
        let _ = writeln!(out, "  else if (a == {i}) return {i};");
    }
    out.push_str(tail);
    out
}

/// A chain of `terms` branches written by `branch`, which gets the branch's number, with
/// `head` before and `tail` after.
fn branches(head: &str, tail: &str, terms: usize, branch: impl Fn(usize) -> String) -> String {
    let mut out = String::from(head);
    for i in 0..terms {
        out.push_str(&branch(i));
    }
    out.push_str(tail);
    out
}

fn binary_chains(operators: &[&str], terms: usize, wrap: impl Fn(&str) -> String) -> Vec<(String, String)> {
    operators.iter().map(|op| (format!("`{op}` chain"), wrap(&chain("a", op, terms)))).collect()
}

#[test]
fn c_rules_survive_long_chains() {
    survives(&tx0_c_rules::pack(), "a.c", |n| {
        let wrap = |e: &str| format!("int f(int a, int *p) {{ return {e}; }}\n");
        let mut texts = binary_chains(&["+", "-", "*", "<<", "==", "<", "|", "&&", "||", ","], n, wrap);
        texts.push(("literal sum".into(), wrap(&chain("1", "+", n))));
        texts.push(("literal product".into(), wrap(&chain("2", "*", n))));
        texts.push(("string sum".into(), wrap(&chain("\"s\"", "", n))));
        texts.push(("calls".into(), wrap(&postfix_chain("a", "()", n))));
        texts.push(("indexes".into(), wrap(&postfix_chain("p", "[0]", n))));
        texts.push(("members".into(), wrap(&postfix_chain("a", ".b", n))));
        texts.push(("parentheses".into(), wrap(&nested("(", "a", ")", n.min(NESTING)))));
        texts.push(("else if chain".into(), else_if_chain("int f(int a) {\n", "  return -1;\n}\n", n)));
        texts.push((
            "unbraced else if chain".into(),
            unbraced_else_if_chain("int f(int a) {\n", "  return -1;\n}\n", n),
        ));
        texts
    });
}

#[test]
fn go_rules_survive_long_chains() {
    survives(&tx0_go_rules::pack(), "a.go", |n| {
        let wrap = |e: &str| format!("package p\n\nfunc f(a int) {{\n\t_ = {e}\n}}\n");
        let mut texts = binary_chains(&["+", "-", "*", "<<", "==", "<", "|", "&^", "&&", "||"], n, wrap);
        texts.push(("literal sum".into(), wrap(&chain("1", "+", n))));
        texts.push(("string sum".into(), wrap(&chain("\"s\"", "+", n))));
        texts.push(("calls".into(), wrap(&postfix_chain("a", "()", n))));
        texts.push(("indexes".into(), wrap(&postfix_chain("a", "[0]", n))));
        texts.push(("selectors".into(), wrap(&postfix_chain("a", ".b", n))));
        texts.push(("method calls".into(), wrap(&postfix_chain("a", ".b()", n))));
        texts.push(("parentheses".into(), wrap(&nested("(", "a", ")", n.min(NESTING)))));
        let go_branch = |i: usize| {
            if i == 0 {
                "\tif a == 0 {\n\t\treturn 0\n\t}".to_owned()
            } else {
                format!(" else if a == {i} {{\n\t\treturn {i}\n\t}}")
            }
        };
        texts.push((
            "else if chain".into(),
            branches("package p\n\nfunc g(a int) int {\n", "\n\treturn -1\n}\n", n, go_branch),
        ));
        texts
    });
}

#[test]
fn java_rules_survive_long_chains() {
    survives(&tx0_java_rules::pack(), "A.java", |n| {
        let wrap = |e: &str| format!("class A {{\n  Object f(int a) {{\n    return {e};\n  }}\n}}\n");
        let mut texts = binary_chains(&["+", "-", "*", "<<", "==", "<", "|", "&&", "||"], n, wrap);
        texts.push(("literal sum".into(), wrap(&chain("1", "+", n))));
        texts.push(("string sum".into(), wrap(&chain("\"s\"", "+", n))));
        texts.push(("method calls".into(), wrap(&postfix_chain("a", ".b()", n))));
        texts.push(("fields".into(), wrap(&postfix_chain("a", ".b", n))));
        texts.push(("indexes".into(), wrap(&postfix_chain("a", "[0]", n))));
        texts.push(("parentheses".into(), wrap(&nested("(", "a", ")", n.min(NESTING)))));
        let (head, tail) = ("class A {\n  int f(int a) {\n", "  return -1;\n  }\n}\n");
        texts.push(("else if chain".into(), else_if_chain(head, tail, n)));
        texts.push(("unbraced else if chain".into(), unbraced_else_if_chain(head, tail, n)));
        texts
    });
}

#[test]
fn python_rules_survive_long_chains() {
    survives(&tx0_python_rules::pack(), "a.py", |n| {
        let wrap = |e: &str| format!("def f(a):\n    return {e}\n");
        let mut texts =
            binary_chains(&["+", "-", "*", "**", "|", "and", "or", "==", "<", "is", "in", "not in"], n, wrap);
        texts.push(("literal sum".into(), wrap(&chain("1", "+", n))));
        texts.push(("string sum".into(), wrap(&chain("'s'", "+", n))));
        texts.push(("implicit string concatenation".into(), wrap(&chain("'s'", "", n))));
        texts.push(("calls".into(), wrap(&postfix_chain("a", "()", n))));
        texts.push(("attributes".into(), wrap(&postfix_chain("a", ".b", n))));
        texts.push(("method calls".into(), wrap(&postfix_chain("a", ".b()", n))));
        texts.push(("subscripts".into(), wrap(&postfix_chain("a", "[0]", n))));
        texts.push(("parentheses".into(), wrap(&nested("(", "a", ")", n.min(NESTING)))));
        let python_branch = |i: usize| {
            let keyword = if i == 0 { "if" } else { "elif" };
            format!("    {keyword} a == {i}:\n        return {i}\n")
        };
        texts.push(("elif chain".into(), branches("def g(a):\n", "    return -1\n", n, python_branch)));
        texts
    });
}

#[test]
fn javascript_and_typescript_rules_survive_long_chains() {
    // TSX has the rules and the expression grammar of TypeScript.
    for (pack, path) in tx0_ts_rules::packs().iter().zip(["a.js", "a.ts"]) {
        survives(pack, path, |n| {
            let wrap = |e: &str| format!("function f(a) {{\n  return {e};\n}}\n");
            // `<` is left out: the parser tries type arguments there, which takes more stack
            // than a debug build has here; the tests of the parser cover that shape.
            let operators = ["+", "-", "*", "**", "===", "|", "&&", "||", "??", ","];
            let mut texts = binary_chains(&operators, n, wrap);
            texts.push(("literal sum".into(), wrap(&chain("1", "+", n))));
            texts.push(("string sum".into(), wrap(&chain("'s'", "+", n))));
            // With a space between the steps: a line of 5,000 steps without one is minified
            // code to the pack, which leaves it out.
            texts.push(("calls".into(), wrap(&postfix_chain("a", " ()", n))));
            texts.push(("members".into(), wrap(&postfix_chain("a", " .b", n))));
            texts.push(("optional members".into(), wrap(&postfix_chain("a", " ?.b", n))));
            texts.push(("method calls".into(), wrap(&postfix_chain("a", " .b()", n))));
            texts.push(("indexes".into(), wrap(&postfix_chain("a", " [0]", n))));
            texts.push(("parentheses".into(), wrap(&nested("(", "a", ")", n.min(NESTING)))));
            texts.push(("else if chain".into(), else_if_chain("function f(a) {\n", "  return -1;\n}\n", n)));
            texts.push((
                "unbraced else if chain".into(),
                unbraced_else_if_chain("function f(a) {\n", "  return -1;\n}\n", n),
            ));
            texts
        });
    }
}

#[test]
fn kotlin_rules_survive_long_chains() {
    survives(&tx0_kotlin_rules::pack(), "a.kt", |n| {
        let wrap = |e: &str| format!("fun f(a: Int): Any {{\n    return {e}\n}}\n");
        let mut texts = binary_chains(&["+", "-", "*", "==", "<", "&&", "||", "?:", "or"], n, wrap);
        texts.push(("literal sum".into(), wrap(&chain("1", "+", n))));
        texts.push(("string sum".into(), wrap(&chain("\"s\"", "+", n))));
        texts.push(("calls".into(), wrap(&postfix_chain("a", "()", n))));
        texts.push(("members".into(), wrap(&postfix_chain("a", ".b", n))));
        texts.push(("safe members".into(), wrap(&postfix_chain("a", "?.b", n))));
        texts.push(("method calls".into(), wrap(&postfix_chain("a", ".b()", n))));
        texts.push(("indexes".into(), wrap(&postfix_chain("a", "[0]", n))));
        texts.push(("assertions".into(), wrap(&postfix_chain("a", "!!", n))));
        texts.push(("parentheses".into(), wrap(&nested("(", "a", ")", n.min(NESTING)))));
        let kotlin_branch = |i: usize| {
            if i == 0 {
                "    if (a == 0) return 0\n".to_owned()
            } else {
                format!("    else if (a == {i}) return {i}\n")
            }
        };
        texts.push((
            "else if chain".into(),
            branches("fun g(a: Int): Int {\n", "    return -1\n}\n", n, kotlin_branch),
        ));
        texts
    });
}

#[test]
fn rust_rules_survive_long_chains() {
    survives(&tx0_rust_rules::pack(), "a.rs", |n| {
        let wrap = |e: &str| format!("fn f(a: i32) -> i32 {{\n    {e}\n}}\n");
        let mut texts = binary_chains(&["+", "-", "*", "<<", "==", "|", "&&", "||"], n, wrap);
        texts.push(("literal sum".into(), wrap(&chain("1", "+", n))));
        // every operand a finding, each as deep in the tree as the chain is long
        texts.push(("length tests".into(), wrap(&chain("a.len() == 0", "||", n))));
        texts.push(("orderings".into(), wrap(&chain("a.cmp(&b) == Ordering::Less", "||", n))));
        texts.push(("calls".into(), wrap(&postfix_chain("a", "()", n))));
        texts.push(("fields".into(), wrap(&postfix_chain("a", ".b", n))));
        texts.push(("method calls".into(), wrap(&postfix_chain("a", ".b()", n))));
        texts.push(("indexes".into(), wrap(&postfix_chain("a", "[0]", n))));
        texts.push(("tries".into(), wrap(&postfix_chain("a", "?", n))));
        texts.push(("parentheses".into(), wrap(&nested("(", "a", ")", n.min(NESTING)))));
        let rust_branch = |i: usize| {
            let keyword = if i == 0 { "    if" } else { " else if" };
            format!("{keyword} a == {i} {{\n        {i}\n    }}")
        };
        texts.push((
            "else if chain".into(),
            branches("fn g(a: i32) -> i32 {\n", " else {\n        -1\n    }\n}\n", n, rust_branch),
        ));
        texts
    });
}

#[test]
fn php_rules_survive_long_chains() {
    survives(&tx0_php_rules::pack(), "a.php", |n| {
        let wrap = |e: &str| format!("<?php\nfunction f($a) {{\n    return {e};\n}}\n");
        let mut texts = binary_chains(&["+", "-", "*", ".", "==", "<", "&&", "||", "??"], n, |e| {
            wrap(&e.replace('a', "$a"))
        });
        texts.push(("calls".into(), wrap(&postfix_chain("$a", "()", n))));
        texts.push(("members".into(), wrap(&postfix_chain("$a", "->b", n))));
        texts.push(("method calls".into(), wrap(&postfix_chain("$a", "->b()", n))));
        texts.push(("indexes".into(), wrap(&postfix_chain("$a", "[0]", n))));
        texts.push(("parentheses".into(), wrap(&nested("(", "$a", ")", n.min(NESTING)))));
        let php_branch = |keyword: &'static str| {
            move |i: usize| {
                if i == 0 {
                    "    if ($a == 0) { return 0; }\n".to_owned()
                } else {
                    format!("    {keyword} ($a == {i}) {{ return {i}; }}\n")
                }
            }
        };
        let (head, tail) = ("<?php\nfunction g($a) {\n", "    return -1;\n}\n");
        texts.push(("elseif chain".into(), branches(head, tail, n, php_branch("elseif"))));
        texts.push(("else if chain".into(), branches(head, tail, n, php_branch("else if"))));
        let php_unbraced = |i: usize| {
            let keyword = if i == 0 { "if" } else { "elseif" };
            format!("    {keyword} ($a == {i}) return {i};\n")
        };
        texts.push(("unbraced elseif chain".into(), branches(head, tail, n, php_unbraced)));
        texts
    });
}

#[test]
fn csharp_rules_survive_long_chains() {
    survives(&tx0_csharp_rules::pack(), "A.cs", |n| {
        let wrap = |e: &str| format!("class A {{\n  object F(int a) {{\n    return {e};\n  }}\n}}\n");
        let mut texts = binary_chains(&["+", "-", "*", "<<", "==", "|", "&&", "||", "??"], n, wrap);
        texts.push(("string sum".into(), wrap(&chain("\"s\"", "+", n))));
        texts.push(("method calls".into(), wrap(&postfix_chain("a", ".B()", n))));
        texts.push(("members".into(), wrap(&postfix_chain("a", ".B", n))));
        texts.push(("indexes".into(), wrap(&postfix_chain("a", "[0]", n))));
        texts.push(("parentheses".into(), wrap(&nested("(", "a", ")", n.min(NESTING)))));
        let (head, tail) = ("class B {\n  int G(int a) {\n", "  return -1;\n  }\n}\n");
        texts.push(("else if chain".into(), else_if_chain(head, tail, n)));
        texts.push(("unbraced else if chain".into(), unbraced_else_if_chain(head, tail, n)));
        texts
    });
}

#[test]
fn cpp_rules_survive_long_chains() {
    survives(&tx0_cpp_rules::pack(), "a.cpp", |n| {
        let wrap = |e: &str| format!("int f(int a, int *p) {{ return {e}; }}\n");
        let mut texts = binary_chains(&["+", "-", "*", "<<", "==", "|", "&&", "||", ","], n, wrap);
        texts.push(("calls".into(), wrap(&postfix_chain("a", "()", n))));
        texts.push(("indexes".into(), wrap(&postfix_chain("p", "[0]", n))));
        texts.push(("members".into(), wrap(&postfix_chain("a", ".b", n))));
        texts.push(("parentheses".into(), wrap(&nested("(", "a", ")", n.min(NESTING)))));
        texts.push(("else if chain".into(), else_if_chain("int f(int a) {\n", "  return -1;\n}\n", n)));
        texts.push((
            "unbraced else if chain".into(),
            unbraced_else_if_chain("int f(int a) {\n", "  return -1;\n}\n", n),
        ));
        texts
    });
}

#[test]
fn sql_rules_survive_long_chains() {
    for pack in &tx0_sql_rules::packs() {
        let Some(extension) = pack.extensions.first() else { continue };
        let path = format!("a.{extension}");
        survives(pack, &path, |n| {
            let wrap = |e: &str| format!("SELECT {e} FROM t;\n");
            let mut texts = binary_chains(&["+", "-", "*", "=", "<", "AND", "OR", "||"], n, wrap);
            texts.push(("parentheses".into(), wrap(&nested("(", "a", ")", n.min(NESTING)))));
            // SQL has no else if; a CASE with one WHEN per branch is what generated code writes.
            let when = |i: usize| format!("\n  WHEN a = {i} THEN {i}");
            texts.push(("case chain".into(), branches("SELECT CASE", "\n  ELSE -1\nEND FROM t;\n", n, when)));
            let elsif = |i: usize| {
                let keyword = if i == 0 { "IF" } else { "ELSIF" };
                format!("  {keyword} a = {i} THEN\n    RETURN {i};\n")
            };
            let head = "CREATE FUNCTION g(a integer) RETURNS integer LANGUAGE plpgsql AS $$\nBEGIN\n";
            texts.push((
                "elsif chain".into(),
                branches(head, "  END IF;\n  RETURN -1;\nEND;\n$$;\n", n, elsif),
            ));
            texts
        });
    }
}

#[test]
fn shell_rules_survive_long_chains() {
    survives(&tx0_shell_rules::pack(), "a.sh", |n| {
        let mut texts = ["&&", "||", "|", ";"]
            .iter()
            .map(|op| {
                (
                    format!("`{op}` chain"),
                    format!("#!/bin/sh\ncd x\n{}\nrm -rf *\n", chain("rm -rf $a", op, n)),
                )
            })
            .collect::<Vec<_>>();
        texts.push(("substitutions".into(), format!("eval \"{}\"\n", "$(curl ".repeat(n))));
        texts.push(("commands".into(), "cd $a\nrm -r $b *\neval $c\nbash <(curl x)\n".repeat(n)));
        texts.push(("words".into(), format!("rm -rf {}\n", "\"$a\"$(b)${c:?}".repeat(n))));
        let shell_branch = |i: usize| {
            let keyword = if i == 0 { "if" } else { "elif" };
            format!("{keyword} [ \"$a\" = {i} ]; then\n  echo {i}\n")
        };
        texts.push(("elif chain".into(), branches("#!/bin/sh\n", "else\n  echo -1\nfi\n", n, shell_branch)));
        texts
    });
}

#[test]
fn secret_rules_survive_long_lines() {
    survives(&tx0_secrets_rules::pack_with(tx0_secrets_rules::rules()), "a.env", |n| {
        vec![
            ("long line".into(), format!("KEY={}\n", "a".repeat(n * 4))),
            (
                "many assignments".into(),
                (0..n).fold(String::new(), |mut s, i| {
                    let _ = writeln!(s, "TOKEN_{i}=x{i}");
                    s
                }),
            ),
        ]
    });
}

/// A long line of generated code with spaces between its tokens is checked, with the
/// findings in the rest of the file (devsim r25-EE: from about 850 terms of `a + '<i>'`,
/// the file was taken for a bundle and nothing in it was reported).
#[test]
fn a_long_generated_expression_does_not_hide_the_file() {
    let pack = &tx0_ts_rules::packs()[1];
    let effective: Vec<Effective> = pack.rules.iter().map(|r| effective(r.as_ref())).collect();
    let rules: Vec<(&dyn Rule, &Effective)> =
        pack.rules.iter().map(AsRef::as_ref).zip(effective.iter()).collect();
    let terms: Vec<String> = (0..1000).map(|i| format!("a + '{i}'")).collect();
    let text = format!(
        "export function s(a: string): string {{\n  return {};\n}}\nexport const m = Map();\n",
        terms.join(" + ")
    );
    let analysis = analyze(pack, &rules, "p.ts", &text);
    assert!(
        analysis.findings.iter().any(|f| f.rule == "tx0/ts:builtin-constructed-by-call"),
        "{:?}",
        analysis.findings.iter().map(|f| (&f.rule, &f.message)).collect::<Vec<_>>()
    );
}
