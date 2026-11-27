//! Generated macro definitions and uses. For every case, preprocessing ends, gives the
//! same tokens and locations twice, gives the same tokens whether the definitions come
//! from the cache of headers or not, and, where GCC accepts the case and is installed,
//! gives GCC's tokens.

mod support;

use std::fmt::Write as _;
use std::fs;

use support::gcc;
use tx0_c_preprocess::{Session, Unit};
use tx0_testkit::{Gen, TempDir, check};

const NAMES: &[&str] = &["A", "B", "C", "f", "g", "h"];
const PARAMS: &[&str] = &["x", "y", "z"];
const PLAIN: &[&str] = &["1", "2", "+", "*", "(", ")", ",", "a", "b", "-", "<", ".", "__COUNTER__"];

/// A macro body: tokens over the names, the parameters and some punctuation, with `#`
/// before parameters and `##` between tokens.
fn body(g: &mut Gen, params: &[&str], va: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let len = g.int_in(0..=7usize);
    for i in 0..len {
        let choice = g.below(10);
        let token = match choice {
            0..=2 => (*g.pick(NAMES)).to_owned(),
            3..=4 if !params.is_empty() => (*g.pick(params)).to_owned(),
            5 if !params.is_empty() => format!("#{}", g.pick(params)),
            6 if i > 0 && i + 1 < len && out.last().is_some_and(|t| t != "##") => "##".to_owned(),
            7 if va == Some("__VA_ARGS__") => {
                if g.bool() {
                    "__VA_ARGS__".to_owned()
                } else {
                    let inner = g.pick(&["x", ",", "a", "x ## a"]).to_owned();
                    format!("__VA_OPT__({inner})")
                }
            }
            7 if va.is_some() => va.unwrap_or_default().to_owned(),
            _ => (*g.pick(PLAIN)).to_owned(),
        };
        out.push(token);
    }
    out
}

/// Definitions, and lines that use them.
fn case(g: &mut Gen) -> (String, String) {
    let mut defs = String::new();
    for _ in 0..g.int_in(1..=5usize) {
        let name = g.pick(NAMES);
        if g.bool() {
            let _ = std::fmt::Write::write_fmt(
                &mut defs,
                format_args!("#define {name} {}\n", body(g, &[], None).join(" ")),
            );
            continue;
        }
        let count = g.int_in(0..=2usize);
        let params: Vec<&str> = PARAMS[..count].to_vec();
        let mut list: Vec<String> = params.iter().map(|p| (*p).to_owned()).collect();
        let va = match g.below(4) {
            0 => {
                list.push("...".to_owned());
                Some("__VA_ARGS__")
            }
            1 if count > 0 => {
                let named = list.pop().unwrap_or_default();
                list.push(format!("{named}..."));
                Some(params[count - 1])
            }
            _ => None,
        };
        let body = body(g, &params, va).join(" ");
        let _ = std::fmt::Write::write_fmt(
            &mut defs,
            format_args!("#define {name}({}) {body}\n", list.join(", ")),
        );
    }
    let mut uses = String::new();
    for _ in 0..g.int_in(1..=4usize) {
        let line: Vec<&str> = (0..g.int_in(1..=8usize))
            .map(|_| *g.pick(&["A", "B", "C", "f", "g", "h", "(", ")", "(", ")", ",", "1", "a"]))
            .collect();
        uses.push_str(&line.join(" "));
        uses.push('\n');
    }
    (defs, uses)
}

fn run(session: &mut Session, std: &str) -> Unit {
    session.preprocess(&support::config(std), "/g/main.c".as_ref())
}

fn chains(unit: &Unit) -> Vec<String> {
    unit.tokens
        .iter()
        .map(|t| format!("{:?} {:?}", unit.map.spelling(t.loc), unit.map.chain(t.loc)))
        .collect()
}

#[test]
fn generated_macros_expand_deterministically_and_as_gcc_does() {
    let with_gcc = gcc::available();
    let dir = TempDir::new();
    let mut compared = 0;
    check("generated_macros", 100, |g| {
        let (defs, uses) = g.draw(case);
        let main = format!("#include \"defs.h\"\n{uses}#include \"defs.h\"\n{uses}");
        let fresh = || {
            let mut session = Session::new();
            session.add_file("/g/defs.h", &defs);
            session.add_file("/g/main.c", &main);
            session
        };
        let mut first = fresh();
        let a = run(&mut first, "gnu17");
        let mut second = fresh();
        let b = run(&mut second, "gnu17");
        assert_eq!(a.text(&first), b.text(&second), "not deterministic");
        assert_eq!(chains(&a), chains(&b), "locations not deterministic");
        // The second unit of a session replays the header from the cache.
        let c = run(&mut first, "gnu17");
        assert_eq!(c.text(&first), a.text(&first), "the cache changed the output");
        let mut plain = fresh();
        plain.set_caching(false);
        let d = run(&mut plain, "gnu17");
        assert_eq!(d.text(&plain), a.text(&first), "the cache changed the output");
        // Lexing the rendering gives the tokens back.
        let rendered = a.render(&first);
        assert_eq!(gcc::tokens(&rendered.text), gcc::tokens(a.text(&first).as_bytes()), "rendering");
        if with_gcc && a.diagnostics.is_empty() {
            let path = dir.path().join("case.c");
            fs::write(dir.path().join("defs.h"), &defs).expect("write");
            fs::write(&path, &main).expect("write");
            if let Some(theirs) = gcc::preprocess(&["-std=gnu17".to_owned()], &path, false, false) {
                compared += 1;
                assert_eq!(
                    gcc::tokens(&rendered.text),
                    gcc::tokens(&theirs),
                    "differs from gcc:\n{defs}{uses}"
                );
            }
        }
    });
    if with_gcc {
        println!("{compared} cases compared with gcc");
    }
}

/// Macros that expand to nothing or around their argument, as in GCC's test of spacing in
/// stringizing after empty expansions.
const SPACING: &str = "#define s(x) #x\n#define v(x) s(x)\n#define EOA\n#define EFA()\n\
    #define EOB EFA()EFA()\n#define ARG(x) x\n#define SBa(x) EOA x\n#define SAa(x) x EOA\n\
    #define SFA() EOA EOA\n#define F(x) [x]\n#define G(x) x|\n";

/// An argument over those macros, with whitespace here and there.
fn spacing_arg(g: &mut Gen, depth: u32) -> String {
    let mut out = String::new();
    for _ in 0..g.int_in(1..=4usize) {
        if g.bool() {
            out.push(' ');
        }
        let choice = g.below(if depth < 2 { 10 } else { 6 });
        match choice {
            0 | 1 => out.push('|'),
            2 => out.push_str("EOA"),
            3 => out.push_str("EFA()"),
            4 => out.push_str("EOB"),
            5 => out.push_str("SFA()"),
            _ => {
                out.push_str(g.pick(&["ARG(", "SBa(", "SAa(", "F(", "G("]));
                out.push_str(&spacing_arg(g, depth + 1));
                out.push(')');
            }
        }
    }
    if g.bool() {
        out.push(' ');
    }
    out
}

#[test]
fn stringizing_after_empty_expansions_spaces_as_gcc_does() {
    let with_gcc = gcc::available();
    let dir = TempDir::new();
    let mut compared = 0;
    check("stringizing_spacing", 300, |g| {
        let lines: Vec<String> = g.draw(|g| g.vec(1..=4, |g| spacing_arg(g, 0)));
        let mut source = String::from(SPACING);
        for line in &lines {
            let _ = writeln!(source, "v({line}) s({line})");
        }
        let mut session = Session::new();
        session.add_file("/g/main.c", &source);
        let unit = run(&mut session, "gnu17");
        let rendered = unit.render(&session);
        if with_gcc {
            let path = dir.path().join("spacing.c");
            fs::write(&path, &source).expect("write");
            if let Some(theirs) = gcc::preprocess(&["-std=gnu17".to_owned()], &path, false, false) {
                compared += 1;
                assert_eq!(gcc::tokens(&rendered.text), gcc::tokens(&theirs), "differs from gcc:\n{source}");
            }
        }
    });
    if with_gcc {
        println!("{compared} cases compared with gcc");
    }
}
