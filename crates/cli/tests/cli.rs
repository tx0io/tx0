use std::fs;
use std::path::Path;

use tx0::console::Console;
use tx0::{Context, Error, run};
use tx0_diagnostics::suppress::Date;
use tx0_testkit::TempDir;

struct Fixture {
    dir: TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = TempDir::new();
        fs::create_dir_all(dir.path().join("a/src")).unwrap();
        fs::create_dir_all(dir.path().join("b/src")).unwrap();
        Self { dir }
    }

    fn path(&self, rel: &str) -> std::path::PathBuf {
        self.dir.path().join(rel)
    }

    fn write(&self, rel: &str, content: &str) {
        fs::write(self.path(rel), content).unwrap();
    }

    fn run(&self, args: &[&str]) -> Result<String, Error> {
        let context = Context {
            cache: self.path("cache"),
            no_cache: false,
            cache_budget: None,
            timings: false,
            today: Date { year: 2026, month: 6, day: 1 },
            console: Console::default(),
        };
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let mut out = Vec::new();
        run(&args, &context, &mut out)?;
        Ok(String::from_utf8(out).unwrap())
    }

    fn arg(&self, rel: &str) -> String {
        self.path(rel).to_string_lossy().into_owned()
    }
}

#[test]
fn status_reports_changes_between_runs() {
    let fx = Fixture::new();
    fx.write("a/src/main.go", "package main");
    let first = fx.run(&["status", &fx.arg("a")]).unwrap();
    assert_eq!(first, "A src/main.go\n1 file, 1 added, 0 modified, 0 removed, 1 read\n");

    fx.write("a/src/util.go", "package main");
    fs::remove_file(fx.path("a/src/main.go")).unwrap();
    let second = fx.run(&["status", &fx.arg("a")]).unwrap();
    assert_eq!(second, "A src/util.go\nD src/main.go\n1 file, 1 added, 0 modified, 1 removed, 1 read\n");
}

#[test]
fn diff_lists_differing_files() {
    let fx = Fixture::new();
    for side in ["a", "b"] {
        fx.write(&format!("{side}/src/same.go"), "same");
    }
    fx.write("a/src/x.go", "1");
    fx.write("b/src/x.go", "2");
    fx.write("b/only.txt", "b");
    let out = fx.run(&["diff", &fx.arg("a"), &fx.arg("b")]).unwrap();
    assert_eq!(out, "only.txt\nsrc/x.go\n");
}

#[test]
fn tree_shows_directory_fingerprints() {
    let fx = Fixture::new();
    fx.write("a/src/x.go", "1");
    let out = fx.run(&["tree", &fx.arg("a"), "--depth", "2"]).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].ends_with("  ."));
    assert!(lines[1].ends_with("  src/"));
}

#[test]
fn malformed_command_lines_are_usage_errors() {
    let fx = Fixture::new();
    for args in [
        &["frobnicate"][..],
        &["diff", "only-one"],
        &["tree", ".", "--depth"],
        &["tree", "--depth", "x"],
        &["check", "--formt", "json"],
        &["fix", "--usafe"],
        &["status", "-v"],
    ] {
        assert!(matches!(fx.run(args), Err(Error::Usage(_))), "{args:?}");
    }
    assert!(fx.run(&["help"]).unwrap().starts_with("usage: tx0"));
}

#[test]
fn missing_paths_are_reported() {
    let fx = Fixture::new();
    let missing = fx.arg("does-not-exist");
    match fx.run(&["status", &missing]) {
        Err(Error::Io(path, _)) => assert_eq!(path, Path::new(&missing)),
        other => panic!("{other:?}"),
    }
}

#[cfg(target_os = "linux")]
#[test]
fn watch_reports_changes_as_they_happen() {
    let fx = Fixture::new();
    fx.write("a/src/main.go", "package main");
    let root = fx.path("a");
    let context = Context {
        cache: fx.path("cache"),
        no_cache: false,
        cache_budget: None,
        timings: false,
        today: Date { year: 2026, month: 6, day: 1 },
        console: Console::default(),
    };
    let handle = std::thread::spawn(move || {
        let mut out = Vec::new();
        tx0::watch(&root, &context, &mut out, Some(1)).unwrap();
        String::from_utf8(out).unwrap()
    });
    // Write until the watcher has seen it; the first writes may come before it is ready.
    let target = fx.path("a/src/util.go");
    for i in 0..100 {
        if handle.is_finished() {
            break;
        }
        fs::write(&target, format!("package main // {i}")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let out = handle.join().unwrap();
    // The first write may land before or after the initial scan: one file or two.
    assert!(
        out.starts_with("watching 1 file in 2 directories\n")
            || out.starts_with("watching 2 files in 2 directories\n"),
        "{out}"
    );
    assert!(out.contains("A src/util.go\n") || out.contains("M src/util.go\n"), "{out}");
    assert!(out.contains("index updated in"), "{out}");
}

/// Runs a command with the cache in `cache` under the fixture.
fn run_with_cache(fx: &Fixture, cache: &str, args: &[&str]) -> (Result<(), Error>, String) {
    let context = Context {
        cache: fx.path(cache),
        no_cache: false,
        cache_budget: None,
        timings: false,
        today: Date { year: 2026, month: 6, day: 1 },
        console: Console::default(),
    };
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let mut out = Vec::new();
    let result = run(&args, &context, &mut out);
    (result, String::from_utf8(out).unwrap())
}

#[test]
fn an_exported_cache_makes_a_copy_of_the_tree_elsewhere_warm() {
    let fx = Fixture::new();
    let go = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";
    fx.write("a/src/main.go", go);
    fx.write("a/src/util.go", "package main\n\nfunc util() {}\n");
    let (_, cold) = run_with_cache(&fx, "one", &["check", &fx.arg("a")]);
    assert!(cold.contains("2 files checked, 0 from the cache"), "{cold}");

    let archive = fx.arg("cache.tx0");
    let (result, out) = run_with_cache(&fx, "one", &["cache", "export", &archive]);
    result.unwrap();
    assert!(out.starts_with("exported "), "{out}");

    // Another checkout of the same files, at another path, with new file times and a cache
    // that holds only what was imported.
    fx.write("b/src/main.go", go);
    fx.write("b/src/util.go", "package main\n\nfunc util() {}\n");
    let (result, out) = run_with_cache(&fx, "two", &["cache", "import", &archive]);
    result.unwrap();
    assert!(out.contains(" new, 0 already in the cache"), "{out}");
    let (_, warm) = run_with_cache(&fx, "two", &["check", &fx.arg("b")]);
    assert!(warm.contains("2 files checked, 2 from the cache"), "{warm}");
    assert_eq!(warm, cold.replace("0 from the cache", "2 from the cache"));

    // Importing again adds nothing; a damaged archive adds nothing and is refused.
    let (result, out) = run_with_cache(&fx, "two", &["cache", "import", &archive]);
    result.unwrap();
    assert!(out.contains(": 0 new, "), "{out}");
    let mut bytes = fs::read(fx.path("cache.tx0")).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(fx.path("damaged.tx0"), &bytes).unwrap();
    let (result, _) = run_with_cache(&fx, "three", &["cache", "import", &fx.arg("damaged.tx0")]);
    assert!(matches!(result, Err(Error::Io(_, ref e)) if e.to_string().contains("damaged")), "{result:?}");
    let (_, again) = run_with_cache(&fx, "three", &["check", &fx.arg("b")]);
    assert!(again.contains("2 files checked, 0 from the cache"), "{again}");
}

#[test]
fn check_reports_findings_and_uses_the_cache() {
    let fx = Fixture::new();
    fx.write("a/src/main.go", "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n");
    let first = fx.run(&["check", &fx.arg("a")]);
    assert!(
        matches!(first, Err(Error::Gate(ref failed)) if failed == &["findings 1 > 0".to_owned()]),
        "{first:?}"
    );

    let context = Context {
        cache: fx.path("cache"),
        no_cache: false,
        cache_budget: None,
        timings: false,
        today: Date { year: 2026, month: 6, day: 1 },
        console: Console::default(),
    };
    let mut out = Vec::new();
    let _ = run(&["check".into(), fx.arg("a")], &context, &mut out);
    let out = String::from_utf8(out).unwrap();
    assert!(
        out.starts_with("warning[tx0/go:self-assignment]: `x` is assigned to itself\n --> src/main.go:5:2  "),
        "{out}"
    );
    assert!(out.contains("1 finding in 1 file; 1 file checked, 1 from the cache"), "{out}");

    let mut sarif = Vec::new();
    let _ = run(&["check".into(), fx.arg("a"), "--format".into(), "sarif".into()], &context, &mut sarif);
    assert!(String::from_utf8(sarif).unwrap().contains("\"ruleId\":\"tx0/go:self-assignment\""));

    fx.write("a/src/main.go", "package main\n\nfunc main() {}\n");
    assert!(fx.run(&["check", &fx.arg("a")]).is_ok());
}

/// Python rules that suggest a later syntax read the oldest Python of the project from the
/// nearest project file that names one, and a change of it checks the files again.
#[test]
fn python_rules_follow_the_oldest_python_of_the_project() {
    let fx = Fixture::new();
    let context = Context {
        cache: fx.path("cache"),
        no_cache: false,
        cache_budget: None,
        timings: false,
        today: Date { year: 2026, month: 6, day: 1 },
        console: Console::default(),
    };
    let found = |path: &str| -> bool {
        let args =
            ["check".into(), fx.arg("a"), "--tier".into(), "all".into(), "--format".into(), "json".into()];
        let mut out = Vec::new();
        let _ = run(&args, &context, &mut out);
        let out = String::from_utf8(out).unwrap();
        out.lines().any(|l| l.contains("tx0/python:zip-without-strict") && l.contains(path))
    };
    fs::create_dir_all(fx.path("a/src/sub")).unwrap();
    let code = "def pairs(a, b):\n    return list(zip(a, b))\n";
    fx.write("a/src/m.py", code);
    fx.write("a/src/sub/n.py", code);
    assert!(!found("m.py"), "no Python version known: taken as old");
    fx.write("a/pyproject.toml", "[project]\nname = \"a\"\nrequires-python = \">=3.9\"\n");
    assert!(!found("m.py"), "3.9 has no `zip(strict=)`");
    fx.write("a/pyproject.toml", "[project]\nname = \"a\"\nrequires-python = \">=3.10\"\n");
    assert!(found("m.py") && found("n.py"), "3.10 has it");
    fx.write("a/src/sub/pyproject.toml", "[tool.black]\nline-length = 100\n");
    assert!(found("n.py"), "a project file without a version passes on to the one above");
    fx.write("a/src/sub/setup.cfg", "[options]\npython_requires = >=3.8\n");
    assert!(!found("n.py") && found("m.py"), "setup.cfg beside it names one");
}

/// The rules about `database/sql` know the handles that another file of the package
/// declares, as a store whose methods are in one file and its `db *sql.DB` in another, and
/// a change of that declaration checks the files again.
#[test]
fn go_sql_rules_know_the_handles_of_the_package() {
    let fx = Fixture::new();
    let context = Context {
        cache: fx.path("cache"),
        no_cache: false,
        cache_budget: None,
        timings: false,
        today: Date { year: 2026, month: 6, day: 1 },
        console: Console::default(),
    };
    let found = || -> Vec<String> {
        let args =
            ["check".into(), fx.arg("a"), "--tier".into(), "all".into(), "--format".into(), "json".into()];
        let mut out = Vec::new();
        let _ = run(&args, &context, &mut out);
        let rules = ["go:sql-built-from-strings", "go:rows-not-closed", "go:rows-error-unchecked"];
        let mut found: Vec<String> = String::from_utf8(out)
            .unwrap()
            .lines()
            .filter(|l| l.contains("memo.go"))
            .flat_map(|l| rules.into_iter().filter(|r| l.contains(&format!("\"tx0/{r}\""))))
            .map(str::to_owned)
            .collect();
        found.sort();
        found
    };
    fx.write(
        "a/src/db.go",
        "package store\n\nimport \"database/sql\"\n\ntype DB struct {\n\tdb *sql.DB\n}\n",
    );
    fx.write(
        "a/src/memo.go",
        "package store\n\nimport \"fmt\"\n\n\
         func (d *DB) Find(c string) ([]string, error) {\n\
         \trows, err := d.db.Query(fmt.Sprintf(\"SELECT c FROM m WHERE a = '%s'\", c))\n\
         \tif err != nil {\n\t\treturn nil, err\n\t}\n\
         \tvar out []string\n\
         \tfor rows.Next() {\n\t\tvar s string\n\t\t_ = rows.Scan(&s)\n\t\tout = append(out, s)\n\t}\n\
         \treturn out, nil\n}\n",
    );
    assert_eq!(
        found(),
        ["go:rows-error-unchecked", "go:rows-not-closed", "go:sql-built-from-strings"],
        "a field `db *sql.DB` in another file of the package"
    );
    fx.write("a/src/db.go", "package store\n\ntype Index struct{}\n\ntype DB struct {\n\tdb *Index\n}\n");
    assert!(found().is_empty(), "a field of another type: {:?}", found());
}

/// JavaScript rules that suggest later syntax follow `engines.node` of the nearest
/// `package.json` that names it, unless Babel compiles the sources, as a configuration at
/// the root of a React-like repository shows.
#[test]
fn javascript_syntax_follows_engines_node_unless_babel_compiles_it() {
    let fx = Fixture::new();
    let context = Context {
        cache: fx.path("cache"),
        no_cache: false,
        cache_budget: None,
        timings: false,
        today: Date { year: 2026, month: 6, day: 1 },
        console: Console::default(),
    };
    let found = |root: &str| -> bool {
        let args =
            ["check".into(), fx.arg(root), "--tier".into(), "all".into(), "--format".into(), "json".into()];
        let mut out = Vec::new();
        let _ = run(&args, &context, &mut out);
        String::from_utf8(out).unwrap().lines().any(|l| l.contains("tx0/ts:optional-chain-candidate"))
    };
    let code = "function f(user) {\n  return user && user.profile;\n}\nmodule.exports = f;\n";
    for root in ["a", "b"] {
        fs::create_dir_all(fx.path(&format!("{root}/packages/r/src"))).unwrap();
        fx.write(&format!("{root}/packages/r/src/f.js"), code);
        fx.write(
            &format!("{root}/packages/r/package.json"),
            "{\"name\": \"r\", \"engines\": {\"node\": \">=0.10.0\"}}\n",
        );
        fx.write(
            &format!("{root}/package.json"),
            "{\"private\": true, \"devDependencies\": {\"@babel/core\": \"^7\"}}\n",
        );
    }
    fx.write(
        "a/babel.config.js",
        "module.exports = {\n  plugins: ['@babel/plugin-transform-flow-strip-types'],\n};\n",
    );
    assert!(found("a"), "Babel compiles the sources of a");
    assert!(!found("b"), "b runs its sources as written on Node 0.10");
}

/// A path with line separators in it stays on one line in JSON Lines and SARIF, for readers
/// that split at U+2028 and U+2029 as well as at newlines.
#[test]
fn machine_formats_escape_line_separators() {
    let fx = Fixture::new();
    fx.write("a/src/x\u{2028}y\u{2029}.go", "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n");
    let context = Context {
        cache: fx.path("cache"),
        no_cache: false,
        cache_budget: None,
        timings: false,
        today: Date { year: 2026, month: 6, day: 1 },
        console: Console::default(),
    };
    for format in ["json", "sarif"] {
        let mut out = Vec::new();
        let _ = run(&["check".into(), fx.arg("a"), "--format".into(), format.into()], &context, &mut out);
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains("tx0/go:self-assignment"), "{format}: {out}");
        assert!(!out.contains(['\u{2028}', '\u{2029}']), "{format}: {out}");
        if format == "json" {
            // SARIF percent-encodes the path in its URI; JSON Lines carries it as a string.
            assert!(out.contains(r"x\u2028y\u2029.go"), "{out}");
            assert_eq!(out.lines().count(), 1, "{out}");
        }
    }
}

/// Every command prints its usage for `--help` and `-h`, wherever the option stands, and
/// does nothing else.
#[test]
fn every_command_takes_help() {
    let fx = Fixture::new();
    let commands = tx0::USAGE.split_once("commands:\n").unwrap().1.split_once("\noptions:").unwrap().0;
    let mut names: Vec<&str> = commands
        .lines()
        .filter_map(|l| l.strip_prefix("  ").filter(|l| !l.starts_with(' ')))
        .filter_map(|l| l.split(' ').next())
        .collect();
    names.extend(["login", "logout", "whoami", "push"]);
    names.dedup();
    assert!(names.len() > 25, "{names:?}");
    for name in names {
        for args in [vec![name, "--help"], vec![name, "-h"], vec![name, "x", "--format", "json", "--help"]] {
            let out = fx.run(&args).unwrap_or_else(|e| panic!("{args:?}: {e}"));
            assert!(out.starts_with("usage: tx0"), "{args:?}: {out}");
            assert!(out.contains(name), "{args:?}: {out}");
        }
    }
    assert!(fx.run(&["check", "--help"]).unwrap().contains("--format F"));
    assert!(matches!(fx.run(&["nonsense", "--help"]), Err(Error::Usage(_))));
}

/// `--no-cache` writes no record of the run: with millions of findings it would take
/// gigabytes in the cache.
#[test]
fn no_cache_leaves_no_record_of_the_run() {
    let records = |fx: &Fixture| -> usize {
        let roots = fx.path("cache/roots");
        fs::read_dir(&roots)
            .map_or(0, |dirs| dirs.flatten().filter(|d| d.path().join("last").exists()).count())
    };
    for format in ["json", "human"] {
        let fx = Fixture::new();
        fx.write("a/src/main.go", "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n");
        let _ = fx.run(&["check", &fx.arg("a"), "--no-cache", "--format", format]);
        assert_eq!(records(&fx), 0, "{format}");
        let _ = fx.run(&["check", &fx.arg("a"), "--format", format]);
        assert_eq!(records(&fx), 1, "{format}");
    }
}

/// A file that is mostly syntax errors, such as a log with the extension of a script, is not
/// checked, and every format says so; a script with one broken line is checked as usual.
#[test]
fn files_that_are_mostly_syntax_errors_are_skipped_with_a_note() {
    use std::fmt::Write as _;
    let fx = Fixture::new();
    let mut log = String::new();
    for i in 0..40 {
        let _ = writeln!(
            log,
            "Info seq  [hh:mm:ss:mss] currentDirectory:: /home/src/{i} useCaseSensitiveFileNames:: false"
        );
    }
    fx.write("a/src/log.js", &log);
    fx.write("a/src/main.js", "function f(x) {\n  var y = x;\n  return y +;\n}\nvar z = 1;\nz = z;\n");
    // The human format writes the note on standard error.
    for format in ["json", "sarif"] {
        let context = Context {
            cache: fx.path("cache"),
            no_cache: false,
            cache_budget: None,
            timings: false,
            today: Date { year: 2026, month: 6, day: 1 },
            console: Console::default(),
        };
        let args: Vec<String> = ["check", &fx.arg("a"), "--format", format, "--tier", "all"]
            .iter()
            .map(|a| (*a).to_owned())
            .collect();
        let mut out = Vec::new();
        let _ = run(&args, &context, &mut out);
        let out = String::from_utf8(out).unwrap().replace('\\', "");
        assert!(out.contains("src/log.js could not be parsed as javascript ("), "{format}: {out}");
        assert!(out.contains("% of its lines have syntax errors), skipped"), "{format}: {out}");
        assert!(out.contains("main.js"), "{format}: {out}");
    }
}

#[test]
fn check_rejects_a_broken_configuration() {
    let fx = Fixture::new();
    fx.write("a/tx0.toml", "teir = \"strict\"\n");
    match fx.run(&["check", &fx.arg("a")]) {
        Err(Error::Config(_, problems)) => {
            assert!(problems[0].contains("did you mean `tier`?"), "{problems:?}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn mcp_serves_tools_to_agents() {
    let fx = Fixture::new();
    fx.write("a/src/main.go", "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n");
    let requests = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"check","arguments":{"paths":["src"]}}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"explain","arguments":{"rule":"tx0/go:self-assignment","path":"src/main.go"}}}"#,
        r#"{"jsonrpc":"2.0","id":5,"method":"nope"}"#,
        "not json",
    ];
    let input = requests.join("\n") + "\n";
    let context = Context {
        cache: fx.path("cache"),
        no_cache: false,
        cache_budget: None,
        timings: false,
        today: Date { year: 2026, month: 6, day: 1 },
        console: Console::default(),
    };
    let mut out = Vec::new();
    tx0::mcp::serve(&fx.path("a"), &context, input.as_bytes(), &mut out).unwrap();
    let replies: Vec<tx0_json::Value> =
        String::from_utf8(out).unwrap().lines().map(|l| tx0_json::parse(l).unwrap()).collect();
    assert_eq!(replies.len(), 6, "one reply per request, none for the notification");
    assert_eq!(
        replies[0].get("result").unwrap().get("protocolVersion").unwrap().as_str(),
        Some("2025-06-18")
    );
    let tools = replies[1].get("result").unwrap().get("tools").unwrap().as_array().unwrap();
    assert_eq!(tools.len(), 12);
    let text = |answer: &tx0_json::Value| {
        let items = answer.get("result").unwrap().get("content").unwrap().as_array().unwrap();
        items[0].get("text").unwrap().as_str().unwrap().to_owned()
    };
    let check = text(&replies[2]);
    assert!(check.contains(" 5:2 warning tx0/go:self-assignment "), "{check}");
    assert!(
        check.starts_with("tx0: 1 finding (1 warning) in 1 file; gate failed: findings 1 > 0\n"),
        "{check}"
    );
    let explain = text(&replies[3]);
    assert!(
        explain.starts_with("tx0/go:self-assignment\n")
            && explain.contains("\ntx0/go:self-assignment on src/main.go: warning\n"),
        "{explain}"
    );
    assert_eq!(replies[4].get("error").unwrap().get("code").unwrap().as_i64(), Some(-32_601));
    assert_eq!(replies[5].get("error").unwrap().get("code").unwrap().as_i64(), Some(-32_700));
}

#[test]
fn lsp_reports_findings_for_unsaved_buffers() {
    let fx = Fixture::new();
    let root = fx.path("a");
    // `file:///C:/...` on Windows.
    let root_uri = {
        let text = root.display().to_string().replace('\\', "/");
        if text.starts_with('/') { format!("file://{text}") } else { format!("file:///{text}") }
    };
    let uri = format!("{root_uri}/src/main.go");
    let frame = |json: String| format!("Content-Length: {}\r\n\r\n{json}", json.len());
    let messages = [
        format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"rootUri":"{root_uri}","capabilities":{{}}}}}}"#
        ),
        r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#.to_owned(),
        format!(
            r#"{{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{{"textDocument":{{"uri":"{uri}","languageId":"go","version":1,"text":"package main\n\nfunc main() {{\n\tx := 1\n\tx = x\n\t_ = x\n}}\n"}}}}}}"#
        ),
        // A request about the first text, so that it is analysed although the change
        // follows at once.
        format!(
            r#"{{"jsonrpc":"2.0","id":3,"method":"textDocument/codeAction","params":{{"textDocument":{{"uri":"{uri}"}},"range":{{"start":{{"line":0,"character":0}},"end":{{"line":9,"character":0}}}},"context":{{"diagnostics":[]}}}}}}"#
        ),
        format!(
            r#"{{"jsonrpc":"2.0","method":"textDocument/didChange","params":{{"textDocument":{{"uri":"{uri}","version":2}},"contentChanges":[{{"text":"package main\n\nfunc main() {{}}\n"}}]}}}}"#
        ),
        r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#.to_owned(),
        r#"{"jsonrpc":"2.0","method":"exit"}"#.to_owned(),
    ];
    let input: String = messages.into_iter().map(frame).collect();
    let context = Context {
        cache: fx.path("cache"),
        no_cache: false,
        cache_budget: None,
        timings: false,
        today: Date { year: 2026, month: 6, day: 1 },
        console: Console::default(),
    };
    let mut out = Vec::new();
    tx0::lsp::serve(&root, &context, std::io::Cursor::new(input.into_bytes()), &mut out).unwrap();

    let mut reader = tx0_rpc::HeaderReader::new(&out[..]);
    let mut replies = Vec::new();
    while let Some(message) = reader.read().unwrap() {
        replies.push(tx0_json::parse(&message).unwrap());
    }
    assert_eq!(replies.len(), 5, "initialize, two diagnostics, the code action, shutdown: {replies:?}");
    let diagnostics =
        |i: usize| replies[i].get("params").unwrap().get("diagnostics").unwrap().as_array().unwrap().to_vec();
    let first = diagnostics(1);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].get("code").unwrap().as_str(), Some("tx0/go:self-assignment"));
    let start = first[0].get("range").unwrap().get("start").unwrap();
    assert_eq!(
        (start.get("line").unwrap().as_u64(), start.get("character").unwrap().as_u64()),
        (Some(4), Some(1))
    );
    assert_eq!(replies[2].get("id").unwrap().as_i64(), Some(3), "answered with the first analysis");
    assert!(diagnostics(3).is_empty(), "the change removed the problem");
    assert_eq!(replies[4].get("id").unwrap().as_i64(), Some(2), "shutdown is answered last");
}

#[test]
fn check_since_reports_only_new_code() {
    let fx = Fixture::new();
    let root = fx.path("a");
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git").args(args).current_dir(&root).output();
        assert!(status.is_ok_and(|o| o.status.success()), "git {args:?}");
    };
    if std::process::Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let old = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";
    fx.write("a/src/main.go", old);
    git(&["init", "-q"]);
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "add", "."]);
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "old"]);
    fx.write("a/src/main.go", &old.replace("\t_ = x\n", "\t_ = x\n\ty := 2\n\ty = y\n"));
    fx.write("a/src/new.go", "package main\n\nfunc g(a bool) bool { return a && a }\n");

    assert!(
        matches!(fx.run(&["check", &fx.arg("a")]), Err(Error::Gate(ref failed)) if failed == &["findings 3 > 0".to_owned()])
    );
    let context = Context {
        cache: fx.path("cache"),
        no_cache: false,
        cache_budget: None,
        timings: false,
        today: Date { year: 2026, month: 6, day: 1 },
        console: Console::default(),
    };
    let mut out = Vec::new();
    let result = run(&["check".into(), fx.arg("a"), "--since".into(), "HEAD".into()], &context, &mut out);
    assert!(
        matches!(result, Err(Error::Gate(ref failed)) if failed == &["findings 2 > 0".to_owned()]),
        "{result:?}"
    );
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("`y` is assigned to itself") && out.contains("src/new.go"), "{out}");
    assert!(!out.contains("`x` is assigned to itself"), "{out}");
}

#[test]
fn init_writes_a_valid_configuration_once() {
    let fx = Fixture::new();
    let out = fx.run(&["init", &fx.arg("a")]).unwrap();
    assert!(out.starts_with("wrote "), "{out}");
    let text = fs::read_to_string(fx.path("a/tx0.toml")).unwrap();
    assert!(tx0_config::Config::parse(&text).is_ok());
    assert!(fx.run(&["init", &fx.arg("a")]).unwrap().contains("exists; nothing written"));
    assert!(fx.run(&["check", &fx.arg("a")]).is_ok());
}

#[test]
fn fix_applies_safe_fixes_and_leaves_valid_code() {
    let fx = Fixture::new();
    fx.write("a/tx0.toml", "tier = \"all\"\n\n[rules]\n\"tx0/go:missing-license-header\" = \"off\"\n\"tx0/go:switch-without-default\" = \"off\"\n\"tx0/go:else-if-without-else\" = \"off\"\n");
    let before = "package p\n\nfunc f(x int, ok bool) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\tif ok == true {\n\t\treturn 1\n\t}\n\treturn x\n}\n";
    fx.write("a/p.go", before);
    fx.write("a/a.js", "var a = 1;\nf(a);\n");
    let out = fx.run(&["fix", &fx.arg("a")]).unwrap();
    assert!(out.contains("applied in 1 file"), "{out}");
    let after = fs::read_to_string(fx.path("a/p.go")).unwrap();
    assert!(!after.contains("break") && after.contains("if ok {"), "{after}");
    assert!(
        fs::read_to_string(fx.path("a/a.js")).unwrap().contains("var a"),
        "unsafe fixes wait for --unsafe"
    );
    assert_eq!(fx.run(&["fix", &fx.arg("a")]).unwrap(), "0 fixes applied in 0 files\n");
    assert!(fx.run(&["fix", &fx.arg("a"), "--unsafe"]).unwrap().contains("applied in 1 file"));
    assert!(!fs::read_to_string(fx.path("a/a.js")).unwrap().contains("var a"));
}

#[test]
fn rules_run_only_on_files_of_their_language() {
    let fx = Fixture::new();
    let listing = fx.run(&["rules", &fx.arg("a"), "--path", "src/main.py"]).unwrap();
    let running: Vec<&str> =
        listing.lines().filter(|l| l.contains("  runs ")).map(|l| l.split(' ').next().unwrap()).collect();
    assert!(running.contains(&"tx0/python:identical-operands"), "{listing}");
    // The rules that look at every text file run too.
    assert!(
        running.iter().all(|id| id.starts_with("tx0/python:") || id.starts_with("tx0/secrets:")),
        "{running:?}"
    );
}

/// A script without an extension is checked by the shell pack when its first line runs sh,
/// bash or dash; other files without an extension, and scripts of other shells, are not.
#[test]
fn scripts_without_an_extension_are_checked_by_their_first_line() {
    let fx = Fixture::new();
    let body = "set -u\nrm -rf $DIR/\n";
    for (name, first) in [
        ("sh", "#!/bin/sh"),
        ("bash", "#!/usr/bin/env bash"),
        ("dash", "#! /bin/dash"),
        ("args", "#!/bin/bash -e"),
        ("zsh", "#!/bin/zsh"),
        ("python", "#!/usr/bin/env python3"),
        ("none", "# no first line"),
    ] {
        fx.write(&format!("a/src/{name}"), &format!("{first}\n{body}"));
    }
    fs::create_dir_all(fx.path("a/node_modules/x")).unwrap();
    fx.write("a/node_modules/x/run", &format!("#!/bin/sh\n{body}"));
    let names = ["sh", "bash", "dash", "args", "zsh", "python", "none", "run"];
    let context = fx_context(&fx);
    let found = || -> Vec<&str> {
        let args =
            ["check".into(), fx.arg("a"), "--tier".into(), "all".into(), "--format".into(), "json".into()];
        let mut out = Vec::new();
        let _ = run(&args, &context, &mut out);
        let out = String::from_utf8(out).unwrap();
        let lines: Vec<&str> =
            out.lines().filter(|l| l.contains("tx0/shell:unquoted-variable-in-rm")).collect();
        let mut found: Vec<&str> =
            names.into_iter().filter(|n| lines.iter().any(|l| l.contains(&format!("/{n}\"")))).collect();
        found.sort_unstable();
        found
    };
    let expected = ["args", "bash", "dash", "sh"];
    assert_eq!(found(), expected);
    assert_eq!(found(), expected, "the same from the cache");
}

fn fx_context(fx: &Fixture) -> Context {
    Context {
        cache: fx.path("cache"),
        no_cache: false,
        cache_budget: None,
        timings: false,
        today: Date { year: 2026, month: 6, day: 1 },
        console: Console::default(),
    }
}
