//! Assertions: `#assert`, `#unassert` and `#pred(answer)` in `#if`, the ones the profile
//! predefines, `-A` and `-undef`.

mod support;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;

use support::{gcc, normalize, preprocess_with};
use tx0_c_preprocess::{Config, Session, Severity};
use tx0_testkit::{TempDir, check};

const PREDICATES: &[&str] = &["p", "q"];
const ANSWERS: &[&str] = &["a", "b", "a b", "a+b", "a + b", "1"];

#[test]
fn assertions_follow_a_model_of_sets_of_answers() {
    let with_gcc = gcc::available();
    let dir = TempDir::new();
    let mut compared = 0;
    check("assertions", 300, |g| {
        let mut model: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut source = String::new();
        let mut expected = Vec::new();
        for k in 0..g.int_in(1..=12usize) {
            let pred = *g.pick(PREDICATES);
            let answer = *g.pick(ANSWERS);
            // Whitespace inside the parentheses does not count, between tokens it does.
            let written = if g.bool() { format!(" {answer} ") } else { answer.to_owned() };
            let key = answer.split_whitespace().collect::<Vec<_>>().join(" ");
            match g.below(5) {
                0 | 1 => {
                    let _ = writeln!(source, "#assert {pred}({written})");
                    let answers = model.entry(pred).or_default();
                    if !answers.contains(&key) {
                        answers.push(key);
                    }
                }
                2 => {
                    let _ = writeln!(source, "#unassert {pred}({written})");
                    model.entry(pred).or_default().retain(|a| *a != key);
                }
                3 => {
                    let _ = writeln!(source, "#unassert {pred}");
                    model.remove(pred);
                }
                _ => {
                    let any = g.bool();
                    if any {
                        let _ = writeln!(source, "#if #{pred}\nline{k}\n#endif");
                    } else {
                        let _ = writeln!(source, "#if #{pred}({written}) && 1\nline{k}\n#endif");
                    }
                    let answers = model.get(pred).cloned().unwrap_or_default();
                    if any && !answers.is_empty() || !any && answers.contains(&key) {
                        expected.push(format!("line{k}"));
                    }
                }
            }
        }
        let (session, unit) = preprocess_with("gnu17", &source, &[]);
        assert_eq!(unit.text(&session), expected.join(" "), "{source}");
        assert!(unit.diagnostics.iter().all(|d| d.severity == Severity::Warning));
        if with_gcc {
            let path = dir.path().join("a.c");
            fs::write(&path, &source).expect("write");
            if let Some(theirs) = gcc::preprocess(&[], &path, false, false) {
                compared += 1;
                assert_eq!(gcc::tokens(&theirs), gcc::tokens(unit.text(&session).as_bytes()), "{source}");
            }
        }
    });
    if with_gcc {
        println!("{compared} cases compared with gcc");
    }
}

fn run(args: &[&str], source: &str) -> String {
    let mut session = Session::new();
    session.add_file("/t/a.c", source);
    let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    let config = Config::from_args(support::profile(), &args, "/t".as_ref());
    let unit = session.preprocess(&config, "/t/a.c".as_ref());
    unit.text(&session)
}

const TARGET: &str = "#if #system(linux) && #system(unix) && #system(posix)\nsys\n#endif\n\
    #if #cpu(x86_64) && #machine(x86_64)\nsixty_four\n#endif\n#if #cpu(i386) && #machine(i386)\nthirty_two\n#endif\n\
    #if #cpu\ncpu\n#endif\n#ifdef __x86_64__\nmacro\n#endif\n#ifdef __STDC_VERSION__\nstdc\n#endif\n";

#[test]
fn the_profile_predefines_the_assertions_of_the_target() {
    assert_eq!(run(&[], TARGET), "sys sixty_four cpu macro stdc");
    assert_eq!(run(&["-m32"], TARGET), "sys thirty_two cpu stdc");
    assert_eq!(run(&["-undef"], TARGET), "stdc");
    assert_eq!(run(&["-A", "-cpu", "-Acpu=z80"], "#if #cpu(z80) && !#cpu(x86_64)\nz\n#endif\n"), "z");
    assert_eq!(run(&["-A", "-system=linux"], "#if #system(linux)\nyes\n#endif\n"), "");
}

#[test]
fn answers_and_predicates_are_not_replaced() {
    let source =
        "#define P q\n#define A a\n#assert q(a)\n#if #P(a) || #q(A)\nno\n#endif\n#if #q(a)\nyes\n#endif\n";
    assert_eq!(support::expand(source), "yes");
}

#[test]
fn malformed_assertions_are_errors() {
    for source in ["#assert empty()\n", "#assert 1(a)\n", "#assert p\n", "#assert p(a\n", "#if #\n#endif\n"] {
        let (_, unit) = preprocess_with("gnu17", source, &[]);
        assert!(unit.diagnostics.iter().any(|d| d.severity == Severity::Error), "{source}");
    }
    let (session, unit) = preprocess_with("gnu17", "#assert two(a) two(b)\n#if #two(b)\nb\n#endif\n", &[]);
    assert_eq!(unit.text(&session), "");
    assert!(unit.diagnostics.iter().any(|d| d.message.contains("extra tokens")));
}

#[test]
fn headers_that_use_assertions_are_read_again() {
    let header = "#if #h(on)\non\n#else\noff\n#endif\n";
    let source = "#include \"h.h\"\n#assert h(on)\n#include \"h.h\"\n#unassert h\n#include \"h.h\"\n";
    let (session, unit) = preprocess_with("gnu17", source, &[("h.h", header)]);
    assert_eq!(unit.text(&session), normalize("off on off"));
    assert_eq!(unit.stats.cache_hits, 0);
}
