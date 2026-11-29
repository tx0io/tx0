//! The translation-unit view: rules that look at code after macro expansion, through
//! `compile_flags.txt` or `compile_commands.json`, and the cache key of the view.

use std::fs;
use std::path::{Path, PathBuf};

use tx0_config::{Effective, Level};
use tx0_rule::{Rule, analyze_with_view};

fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("unit-view").join(name);
    let _ = fs::remove_dir_all(&root);
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("a parent")).expect("create the directory");
        fs::write(path, text).expect("write the file");
    }
    root
}

fn rule(name: &str) -> Box<dyn Rule> {
    tx0_c_rules::rules().into_iter().find(|r| r.info().id == format!("tx0/c:{name}")).expect("rule exists")
}

/// The lines of the findings of a rule on a file of a tree, with the view if there is one.
fn lines(root: &Path, path: &str, name: &str) -> Vec<(u32, String)> {
    lines_with(tx0_c_rules::environment(root).as_deref(), root, path, name)
}

fn lines_with(
    environment: Option<&dyn tx0_rule::Environment>,
    root: &Path,
    path: &str,
    name: &str,
) -> Vec<(u32, String)> {
    let text = fs::read_to_string(root.join(path)).expect("read the file");
    let view = environment.filter(|e| e.covers(path)).and_then(|e| e.view(path, &text));
    let rule = rule(name);
    let info = rule.info();
    let effective = Effective {
        rule: info.id.clone(),
        level: Level::Warning,
        params: Vec::new().into_iter().collect(),
        because: Vec::new(),
    };
    let pack = tx0_c_rules::pack_with(Vec::new());
    let analysis = analyze_with_view(&pack, &[(rule.as_ref(), &effective)], path, &text, &[], view.as_ref());
    analysis.lines.iter().zip(&analysis.findings).map(|(l, f)| (l + 1, f.message.clone())).collect()
}

const HEADER: &str = "\
#include <stdlib.h>
#define DROP(p) free(p)
#define VALUE(p) ((p)->value)
";

const SOURCE: &str = "\
#include \"util.h\"

struct node { int value; };

int last(struct node *n)
{
  DROP(n);
  return VALUE(n);
}
";

#[test]
fn macros_from_headers_are_expanded() {
    let root = tree(
        "expanded",
        &[("compile_flags.txt", "-Iinclude\n"), ("include/util.h", HEADER), ("main.c", SOURCE)],
    );
    let found = lines(&root, "main.c", "use-after-free");
    assert_eq!(found, vec![(8, "`n` is used after it was freed".to_owned())]);
}

#[test]
fn without_flags_the_file_is_read_as_written() {
    let root = tree("written", &[("include/util.h", HEADER), ("main.c", SOURCE)]);
    assert!(tx0_c_rules::environment(&root).is_none());
    assert!(lines(&root, "main.c", "use-after-free").is_empty());
}

/// A header that needs only the compiler's own headers, which are built in: this works
/// without a compiler or a C library on the machine.
const FREESTANDING: &str = "\
#include <stddef.h>
#include <stdbool.h>
#include <stdint.h>
#include <limits.h>
void free(void *p);
#define DROP(p) free(p)
#define VALUE(p) ((p)->value)
";

#[test]
fn compiler_headers_need_no_compiler() {
    let root = tree(
        "freestanding",
        &[
            ("compile_flags.txt", "-Iinclude\n-ffreestanding\n"),
            ("include/util.h", FREESTANDING),
            ("main.c", SOURCE),
        ],
    );
    let found = lines(&root, "main.c", "use-after-free");
    assert_eq!(found, vec![(8, "`n` is used after it was freed".to_owned())]);
}

/// A machine without any headers: the C library's come with tx0, and the findings are the
/// same as with the headers of this machine.
#[test]
fn bundled_headers_stand_in_for_a_missing_c_library() {
    let root = tree(
        "bundled",
        &[("compile_flags.txt", "-Iinclude\n"), ("include/util.h", HEADER), ("main.c", SOURCE)],
    );
    let machine = root.join("empty-machine");
    fs::create_dir_all(&machine).expect("create");
    let environment = tx0_c_rules::environment_on(&root, &machine).expect("flags");
    let found = lines_with(Some(environment.as_ref()), &root, "main.c", "use-after-free");
    assert_eq!(found, vec![(8, "`n` is used after it was freed".to_owned())]);
    let environment = tx0_c_rules::environment_on(&root, &machine).expect("flags");
    assert!(environment.notes().is_empty());
    let text = fs::read_to_string(root.join("main.c")).expect("read");
    assert!(environment.view("main.c", &text).is_some());
    let notes = environment.notes();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes[0].starts_with("C: 1 of 1 files preprocessed"), "{notes:?}");
    assert!(notes[1].contains("musl"), "{notes:?}");
    let here = tx0_c_rules::environment(&root).expect("flags");
    here.view("main.c", &text);
    if Path::new("/usr/include/stdlib.h").is_file() {
        assert_eq!(here.notes().len(), 1);
    }
}

#[test]
fn a_missing_header_falls_back_to_the_file() {
    let root = tree("missing", &[("compile_flags.txt", "-Iinclude\n"), ("main.c", SOURCE)]);
    let environment = tx0_c_rules::environment(&root).expect("flags");
    let view = environment.view("main.c", SOURCE).expect("a view");
    assert!(!tx0_c_rules::unit::is_unit(&view));
    assert!(lines(&root, "main.c", "use-after-free").is_empty());
}

#[test]
fn compile_commands_name_the_files() {
    let commands =
        r#"[{"directory": "DIR", "file": "main.c", "arguments": ["cc", "-Iinclude", "-c", "main.c"]}]"#;
    let root = tree("commands", &[("include/util.h", HEADER), ("main.c", SOURCE), ("other.c", SOURCE)]);
    // A JSON string escapes the backslashes of Windows paths.
    let dir = root.to_string_lossy().replace('\\', "\\\\");
    fs::write(root.join("compile_commands.json"), commands.replace("DIR", &dir)).expect("write");
    let environment = tx0_c_rules::environment(&root).expect("commands");
    assert!(environment.covers("main.c"));
    assert!(!environment.covers("other.c"));
    assert!(!environment.covers("include/util.h"));
    assert_eq!(lines(&root, "main.c", "use-after-free").len(), 1);
    assert!(lines(&root, "other.c", "use-after-free").is_empty());
}

#[test]
fn the_fingerprint_follows_the_headers() {
    let root = tree(
        "fingerprint",
        &[("compile_flags.txt", "-Iinclude\n"), ("include/util.h", HEADER), ("main.c", SOURCE)],
    );
    let first =
        tx0_c_rules::environment(&root).expect("flags").view("main.c", SOURCE).expect("a view").fingerprint;
    let again =
        tx0_c_rules::environment(&root).expect("flags").view("main.c", SOURCE).expect("a view").fingerprint;
    assert_eq!(first, again);
    fs::write(root.join("include/util.h"), format!("{HEADER}#define MORE 1\n")).expect("write");
    let edited =
        tx0_c_rules::environment(&root).expect("flags").view("main.c", SOURCE).expect("a view").fingerprint;
    assert_ne!(first, edited);
    fs::write(root.join("compile_flags.txt"), "-Iinclude\n-DX=1\n").expect("write");
    let flags =
        tx0_c_rules::environment(&root).expect("flags").view("main.c", SOURCE).expect("a view").fingerprint;
    assert_ne!(edited, flags);
}

#[test]
fn side_effects_repeated_by_macros() {
    let header = "#define SQUARE(x) ((x) * (x))\n#define ONCE(x) ({ __typeof__(x) once_ = (x); once_; })\n#define SIZE(x) sizeof(x)\n";
    let source = "\
#include \"m.h\"
#define STEP(v) ((v) += 1)

int area(int side, int n)
{
  int a = SQUARE(side++);
  int b = ONCE(n++);
  int c = (int)SIZE(n++) + SQUARE(side + 1);
  STEP(a);
  STEP(a);
  return a + b + c;
}
";
    let root = tree(
        "repeated",
        &[("compile_flags.txt", "-Iinclude\n"), ("include/m.h", header), ("main.c", source)],
    );
    let found = lines(&root, "main.c", "macro-repeats-side-effect");
    assert_eq!(found, vec![(6, "`SQUARE` evaluates this `++` 2 times".to_owned())]);
}
