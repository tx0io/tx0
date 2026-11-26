use std::fs;
use std::path::Path;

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
            timings: false,
            today: Date { year: 2026, month: 6, day: 1 },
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
    assert_eq!(first, "A src/main.go\n1 files, 1 added, 0 modified, 0 removed, 1 read\n");

    fx.write("a/src/util.go", "package main");
    fs::remove_file(fx.path("a/src/main.go")).unwrap();
    let second = fx.run(&["status", &fx.arg("a")]).unwrap();
    assert_eq!(second, "A src/util.go\nD src/main.go\n1 files, 1 added, 0 modified, 1 removed, 1 read\n");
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
    for args in
        [&["frobnicate"][..], &["diff", "only-one"], &["tree", ".", "--depth"], &["tree", "--depth", "x"]]
    {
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
    let context =
        Context { cache: fx.path("cache"), timings: false, today: Date { year: 2026, month: 6, day: 1 } };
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
    // The first write may land before or after the initial scan.
    assert!(out.starts_with("watching ") && out.contains(" files in 2 directories\n"), "{out}");
    assert!(out.contains("A src/util.go\n") || out.contains("M src/util.go\n"), "{out}");
    assert!(out.contains("index updated in"), "{out}");
}

#[test]
fn check_reports_findings_and_uses_the_cache() {
    let fx = Fixture::new();
    fx.write("a/src/main.go", "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n");
    let first = fx.run(&["check", &fx.arg("a")]);
    assert!(matches!(first, Err(Error::Findings(1))), "{first:?}");

    let context =
        Context { cache: fx.path("cache"), timings: false, today: Date { year: 2026, month: 6, day: 1 } };
    let mut out = Vec::new();
    let _ = run(&["check".into(), fx.arg("a")], &context, &mut out);
    let out = String::from_utf8(out).unwrap();
    assert!(
        out.starts_with("warning[tx0/go:self-assignment]: `x` is assigned to itself\n --> src/main.go:5:2\n"),
        "{out}"
    );
    assert!(out.contains("1 findings in 1 files; 1 files checked, 1 from the cache"), "{out}");

    let mut sarif = Vec::new();
    let _ = run(&["check".into(), fx.arg("a"), "--format".into(), "sarif".into()], &context, &mut sarif);
    assert!(String::from_utf8(sarif).unwrap().contains("\"ruleId\":\"tx0/go:self-assignment\""));

    fx.write("a/src/main.go", "package main\n\nfunc main() {}\n");
    assert!(fx.run(&["check", &fx.arg("a")]).is_ok());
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
