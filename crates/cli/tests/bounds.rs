//! The whole binary on input made to exhaust it: macros that double at every level, headers
//! that include themselves, nesting 100,000 levels deep in every language, files of 100 MB
//! on one line, functions with thousands of branches, patterns that backtrack, floods of
//! findings. Each run must end in time and below a memory cap, measured on the child
//! process: its resident set is polled while it runs on Linux, macOS and Windows, so that a
//! run that grows without bound is ended at the cap instead of taking the machine with it,
//! and its peak as the system reports it when it ends must stay below the cap too.

mod common;

use std::fmt::Write as _;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use common::Project;

/// The most memory one run may take: the budget of memory of one file, analysed on one
/// thread, and what the process holds besides; far below what an unbounded analysis
/// reaches.
const MEMORY: u64 = 2560 << 20;

/// The longest one run may take, with the unoptimized build of the tests on the slowest
/// machine of the CI.
const TIME: Duration = Duration::from_secs(300);

/// What a bounded run printed, and what it used.
struct Bounded {
    code: Option<i32>,
    stdout: String,
    stderr: String,
    peak: Option<u64>,
    wall: Duration,
}

/// Runs the binary with `args` in the project and fails if it takes more than [`MEMORY`]
/// or [`TIME`], or ends on a signal.
fn bounded(project: &Project, args: &[&str]) -> Bounded {
    // One run at a time, so that the caps of the runs do not add up on the machine.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let out = project.outside(&format!("out-{}", args.join("-").replace(['/', '\\', ' '], "_")));
    let err = out.with_extension("err");
    let mut command = project.command();
    command
        .args(args)
        .env("TX0_THREADS", "1")
        .stdin(Stdio::null())
        .stdout(std::fs::File::create(&out).unwrap())
        .stderr(std::fs::File::create(&err).unwrap());
    let start = Instant::now();
    let child = command.spawn().unwrap();
    let pid = child.id();
    let done = Arc::new(AtomicBool::new(false));
    let killed = Arc::new(std::sync::Mutex::new(None::<String>));
    let watchdog = {
        let (done, killed) = (Arc::clone(&done), Arc::clone(&killed));
        thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                let why = if start.elapsed() > TIME {
                    Some(format!("took longer than {TIME:?}"))
                } else {
                    tx0_sys::usage::resident(pid)
                        .filter(|&rss| rss > MEMORY)
                        .map(|rss| format!("reached {} MiB", rss >> 20))
                };
                if let Some(why) = why {
                    *killed.lock().unwrap() = Some(why);
                    kill(pid);
                    return;
                }
                thread::sleep(Duration::from_millis(20));
            }
        })
    };
    let usage = tx0_sys::usage::wait(child, start).unwrap();
    done.store(true, Ordering::Relaxed);
    watchdog.join().unwrap();
    let stderr = std::fs::read_to_string(&err).unwrap_or_default();
    if let Some(why) = killed.lock().unwrap().take() {
        panic!("tx0 {args:?} {why} and was ended; standard error:\n{}", tail(&stderr));
    }
    let bounded = Bounded {
        code: usage.status.code(),
        stdout: String::from_utf8_lossy(&std::fs::read(&out).unwrap_or_default()).into_owned(),
        stderr,
        peak: usage.peak_rss,
        wall: usage.wall,
    };
    assert!(
        matches!(bounded.code, Some(0 | 1)),
        "tx0 {args:?} ended with {:?}:\n{}",
        usage.status,
        tail(&bounded.stderr)
    );
    if let Some(peak) = bounded.peak {
        assert!(peak <= MEMORY, "tx0 {args:?} took {} MiB", peak >> 20);
    }
    eprintln!(
        "tx0 {args:?}: {:.1} s, {} MiB",
        bounded.wall.as_secs_f64(),
        bounded.peak.map_or(0, |p| p >> 20)
    );
    bounded
}

fn kill(pid: u32) {
    #[cfg(unix)]
    let _ = std::process::Command::new("kill").args(["-KILL", &pid.to_string()]).status();
    #[cfg(windows)]
    let _ = std::process::Command::new("taskkill").args(["/F", "/T", "/PID", &pid.to_string()]).status();
}

fn tail(text: &str) -> &str {
    let at = text.len().saturating_sub(4000);
    &text[text.ceil_char_boundary(at)..]
}

fn check(project: &Project, format: &str) -> Bounded {
    bounded(project, &["check", "--tier", "all", "--format", format, "--max-findings", "20"])
}

#[test]
fn macro_bombs_and_include_trees() {
    let project = Project::new();
    project.write("compile_flags.txt", "-I.\n");
    let mut bomb = String::from("#define A0 x\n");
    for i in 1..=48 {
        let _ = writeln!(bomb, "#define A{i} A{p} A{p}", p = i - 1);
    }
    let _ = writeln!(bomb, "#define D(x) x x\n#define S(x) #x\n#define T(x) S(x) S(x)");
    project.write("bomb.h", &bomb);
    project.write("objects.c", "#include \"bomb.h\"\nint a = A48;\n");
    project.write(
        "arguments.c",
        format!("#include \"bomb.h\"\nint a = {}1{};\n", "D(".repeat(48), ")".repeat(48)),
    );
    project.write(
        "strings.c",
        format!("#include \"bomb.h\"\nconst char *s = {}a{};\n", "T(".repeat(40), ")".repeat(40)),
    );
    project.write(
        "nested.c",
        format!(
            "#include \"bomb.h\"\n#define F(x) x\nint a = {}1{};\n",
            "F(".repeat(100_000),
            ")".repeat(100_000)
        ),
    );
    project.write("self.h", "int x;\n#include \"self.h\"\n#include \"self.h\"\n");
    project.write("self.c", "#include \"self.h\"\n");
    project.write("wide.c", "#include \"l0.h\"\n");
    for level in 0..8 {
        let next =
            if level < 7 { format!("#include \"l{}.h\"\n", level + 1).repeat(16) } else { "int y;\n".into() };
        project.write(&format!("l{level}.h"), next);
    }
    project.write("cycle.c", "#include \"c1.h\"\n");
    project.write("c1.h", "#include \"c2.h\"\n");
    project.write("c2.h", "#include \"c1.h\"\n");
    project.write(
        "deep_if.c",
        format!("#include \"bomb.h\"\n#if {}1{}\n#endif\n", "(".repeat(100_000), ")".repeat(100_000)),
    );
    let run = check(&project, "json");
    assert!(run.stdout.lines().count() >= 1 || run.code == Some(0));
}

/// 100,000 levels of nesting in each language.
#[test]
fn deep_nesting_in_every_language() {
    let n = 100_000;
    let project = Project::new();
    let parens = |pre: &str, post: &str| format!("{pre}{}1{}{post}", "(".repeat(n), ")".repeat(n));
    project.write("a.c", parens("int f(void) { return ", "; }\n"));
    project.write("a.cpp", parens("int f() { return ", "; }\n"));
    project.write("A.java", parens("class A { int f() { return ", "; } }\n"));
    project.write("A.cs", parens("class A { int F() { return ", "; } }\n"));
    project.write("a.kt", parens("fun f() = ", "\n"));
    project.write("a.go", parens("package a\n\nfunc f() int { return ", " }\n"));
    project.write("a.py", parens("x = ", "\n"));
    project.write("a.ts", parens("export const x = ", ";\n"));
    project.write("a.js", format!("let x = {}1{};\n", "[".repeat(n), "]".repeat(n)));
    project.write("a.php", parens("<?php\n$x = ", ";\n"));
    project.write("a.rs", parens("fn f() -> i32 { ", " }\n"));
    project.write("a.sql", parens("SELECT ", ";\n"));
    project.write("a.json", format!("{}1{}", "[".repeat(n), "]".repeat(n)));
    project.write("a.yaml", format!("x: {}1{}\n", "[".repeat(n), "]".repeat(n)));
    project.write("a.html", format!("<!doctype html>{}x{}", "<div>".repeat(n), "</div>".repeat(n)));
    project.write("a.xml", format!("<?xml version=\"1.0\"?>{}x{}", "<a>".repeat(n), "</a>".repeat(n)));
    project.write("a.css", format!("{}color: red;{}", "a { ".repeat(n), "}".repeat(n)));
    project.write("main.tf", format!("locals {{\n  x = {}1{}\n}}\n", "[".repeat(n), "]".repeat(n)));
    project.write("Dockerfile", format!("FROM a\nRUN {}\n", "\"a\" ".repeat(n)));
    check(&project, "json");
}

/// A file of 100 MB on one line is skipped with a note; one of 4 MB on one line, with a
/// finding every few bytes, is checked and reported in every format within the caps.
#[test]
fn files_on_one_line() {
    let project = Project::new();
    let mut huge = String::with_capacity(100 << 20);
    while huge.len() < 100 << 20 {
        huge.push_str("var a=1;");
    }
    project.write("huge.js", &huge);
    drop(huge);
    project.write("long.py", "a == a; ".repeat(500_000));
    for format in ["human", "agent", "json", "sarif"] {
        let run = check(&project, format);
        let said = format!("{}{}", run.stdout, run.stderr);
        assert!(said.contains("huge.js is larger than 32 MiB"), "{format}: {}", tail(&said));
        assert!(said.contains("long.py"), "{format}: {}", tail(&said));
    }
}

/// Functions with thousands of branches, calls that may return nothing and switch arms:
/// what makes the number of paths explode.
#[test]
fn functions_with_many_branches() {
    let project = Project::new();
    let mut python = String::from("import os\nimport re\n\n\n");
    for f in 0..200 {
        let _ = writeln!(python, "def f{f}(data, flag):");
        for i in 0..60 {
            let _ = writeln!(python, "    v{i} = os.environ.get('K{i}') or data.get('k{i}')");
        }
        python.push_str("    try:\n");
        for i in 0..40 {
            let _ = writeln!(
                python,
                "        m{i} = re.match('a', v{i})\n        if flag > {i}:\n            v{i} = m{i}.group(0)"
            );
        }
        python.push_str("    except Exception:\n        return None\n    return v0.strip()\n\n\n");
    }
    project.write("script.py", &python);
    let mut c = String::from("#include <stdlib.h>\nint f(int k) {\n  char *p = malloc(4);\n  switch (k) {\n");
    for i in 0..20_000 {
        let _ = writeln!(c, "  case {i}: if (k & {i}) {{ free(p); p = malloc({i}); }} break;");
    }
    c.push_str("  }\n  return p != 0;\n}\n");
    project.write("switch.c", &c);
    let mut java = String::from("class A {\n  String f(int k, String s) {\n    String t = null;\n");
    for i in 0..10_000 {
        let _ = writeln!(java, "    {}if (k == {i}) {{ t = s; }}", if i == 0 { "" } else { "else " });
    }
    java.push_str("    return t.trim();\n  }\n}\n");
    project.write("A.java", &java);
    let mut go = String::from("package a\n\nimport \"os\"\n\nfunc f() error {\n");
    for i in 0..5_000 {
        let _ = writeln!(
            go,
            "\tf{i}, err := os.Open(\"x\")\n\tif err != nil {{\n\t\treturn err\n\t}}\n\t_ = f{i}"
        );
    }
    go.push_str("\treturn nil\n}\n");
    project.write("a.go", &go);
    let mut ts = String::from("export function f(m: Map<string, string>) {\n");
    for i in 0..2_000 {
        let _ = writeln!(ts, "  const v{i} = m.get('k{i}');\n  if (v{i} === undefined) {{ return {i}; }}");
    }
    ts.push_str("  return 0;\n}\n");
    project.write("a.ts", &ts);
    let mut strings = String::from("class B {\n  boolean f() {\n    String s0 = \"ab\";\n");
    for i in 1..64 {
        let _ = writeln!(strings, "    String s{i} = s{p} + s{p};", p = i - 1);
    }
    strings.push_str("    return s63.isEmpty();\n  }\n}\n");
    project.write("B.java", &strings);
    check(&project, "json");
}

/// Patterns made to backtrack, in ignore files and in the code that is checked.
#[test]
fn patterns_that_backtrack() {
    let project = Project::new();
    project.write(".gitignore", format!("{}x\n{}\n", "**/".repeat(50_000), "*a".repeat(50_000)));
    project.write(
        "R.java",
        format!(
            "import java.util.regex.Pattern;\nclass R {{\n  Pattern p = Pattern.compile(\"{}a{}\");\n  Pattern q = Pattern.compile(\"((?:){{1000}}){{1000}}(a+)+$\");\n}}\n",
            "[".repeat(50_000),
            "]".repeat(50_000)
        ),
    );
    project.write(
        "r.py",
        format!(
            "import re\nP = re.compile(r\"{}a{}\")\nQ = re.compile(r\"(a|aa)*(b+)+$\")\n",
            "(".repeat(10_000),
            ")".repeat(10_000)
        ),
    );
    project.write("r.ts", "export const p = /(a+)+(b+)+(c+)+(d+)+(e+)+$/;\n".repeat(2_000));
    check(&project, "json");
}

/// A million findings in one file are counted past the limit and said, not all kept.
#[test]
fn floods_of_findings() {
    let project = Project::new();
    let mut go = String::from("package a\n\nfunc f(x int) {\n");
    for _ in 0..200_000 {
        go.push_str("\tx = x\n");
    }
    go.push_str("}\n");
    project.write("a.go", &go);
    project.write("b.py", "x == x\n".repeat(300_000));
    let run = bounded(&project, &["check", "--tier", "all", "--format", "json"]);
    let lines = run.stdout.lines().count();
    assert!(lines < 100_000, "{lines} lines");
    assert!(run.stdout.contains("more are not reported"), "{}", tail(&run.stdout));
}

/// Long lines that made a lexer or parser search the rest of the line, or the rest of the
/// file, again for each of their pieces: the square of the length, in effect a hang.
#[test]
fn lines_that_were_searched_again_for_each_piece() {
    let n = 400_000;
    let project = Project::new();
    project.write("A.cs", format!("class A {{ char[] c = {{ {} }}; }}\n", "'ab', ".repeat(n)));
    project.write("Dockerfile", format!("FROM a\nRUN {}\n", "\"a\" '".repeat(n)));
    project.write("main.tf", format!("locals {{\n  x = \"{}\"\n}}\n", "<<a ".repeat(n)));
    project.write("a.scss", format!("a {{ b: {}; }}\n", "x:// ".repeat(n)));
    project.write(
        "a.xml",
        format!("<?xml version=\"1.0\"?><!DOCTYPE a [ {}{} ]><a/>\n", "' ".repeat(n), "<!-- ".repeat(n)),
    );
    project.write("a.php", format!("<?php\n$x = {}{};\n", "(".repeat(n), "]".repeat(n)));
    project.write("a.c", format!("#if A\n{}#endif\nint x;\n", "#elif B\n".repeat(n / 4)));
    project.write("b.css", format!("{}{{}}\n", "a ) ".repeat(n)));
    let mut keys = String::new();
    for i in 0..n / 4 {
        let _ = write!(keys, "\"k{i}\": {i}, ");
    }
    project.write(
        "a.html",
        format!("<!doctype html><script type=\"application/json\">{{ {keys}\"end\": 0 }}</script>\n"),
    );
    check(&project, "json");
}
