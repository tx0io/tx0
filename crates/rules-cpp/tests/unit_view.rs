//! The translation-unit view of C++ files: rules that look at code after macro expansion,
//! through `compile_flags.txt` or `compile_commands.json`, also with only the headers that
//! come with tx0.

use std::fs;
use std::path::{Path, PathBuf};

use tx0_config::{Effective, Level};
use tx0_rule::{Environment, Rule, analyze_with_view};

fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cpp-unit-view").join(name);
    let _ = fs::remove_dir_all(&root);
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("a parent")).expect("create the directory");
        fs::write(path, text).expect("write the file");
    }
    root
}

fn rule(name: &str) -> Box<dyn Rule> {
    tx0_cpp_rules::rules()
        .into_iter()
        .find(|r| r.info().id == format!("tx0/cpp:{name}"))
        .expect("rule exists")
}

/// The lines of the findings of a rule on a file of a tree, with the view an environment
/// gives it, if any.
fn lines_with(
    environment: Option<&dyn Environment>,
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
    let pack = tx0_cpp_rules::pack_with(Vec::new());
    let analysis = analyze_with_view(&pack, &[(rule.as_ref(), &effective)], path, &text, &[], view.as_ref());
    analysis.lines.iter().zip(&analysis.findings).map(|(l, f)| (l + 1, f.message.clone())).collect()
}

fn lines(root: &Path, path: &str, name: &str) -> Vec<(u32, String)> {
    lines_with(tx0_c_rules::cpp_environment(root).as_deref(), root, path, name)
}

const HEADER: &str = "\
#include <cstdlib>
#define RELEASE(p) delete (p)
#define VALUE(p) ((p)->value)
";

const SOURCE: &str = "\
#include \"util.hpp\"

struct node { int value; };

int last(node *n)
{
  RELEASE(n);
  return VALUE(n);
}
";

#[test]
fn macros_from_headers_are_expanded() {
    let root = tree(
        "expanded",
        &[
            ("compile_flags.txt", "-Iinclude\n-std=c++20\n"),
            ("include/util.hpp", HEADER),
            ("main.cpp", SOURCE),
        ],
    );
    let found = lines(&root, "main.cpp", "use-after-free");
    assert_eq!(found, vec![(8, "`n` is used after it was freed".to_owned())]);
}

#[test]
fn without_flags_the_file_is_read_as_written() {
    let root = tree("written", &[("include/util.hpp", HEADER), ("main.cpp", SOURCE)]);
    assert!(tx0_c_rules::cpp_environment(&root).is_none());
    assert!(lines(&root, "main.cpp", "use-after-free").is_empty());
}

#[test]
fn compile_commands_name_the_files_of_each_language() {
    let commands = r#"[
  {"directory": "DIR", "file": "main.cpp", "arguments": ["c++", "-Iinclude", "-c", "main.cpp"]},
  {"directory": "DIR", "file": "plain.c", "arguments": ["cc", "-Iinclude", "-c", "plain.c"]}
]"#;
    let root = tree("commands", &[("include/util.hpp", HEADER), ("main.cpp", SOURCE), ("other.cpp", SOURCE)]);
    // A JSON string escapes the backslashes of Windows paths.
    let dir = root.to_string_lossy().replace('\\', "\\\\");
    fs::write(root.join("compile_commands.json"), commands.replace("DIR", &dir)).expect("write");
    let environment = tx0_c_rules::cpp_environment(&root).expect("commands");
    assert!(environment.covers("main.cpp"));
    assert!(!environment.covers("other.cpp"));
    assert!(!environment.covers("plain.c"));
    assert!(!environment.covers("include/util.hpp"));
    assert_eq!(lines(&root, "main.cpp", "use-after-free").len(), 1);
    assert!(lines(&root, "other.cpp", "use-after-free").is_empty());
}

/// A machine without any headers: the C++ and C libraries' come with tx0, libc++ and
/// musl, and the standard library's templates and macros are seen.
#[test]
fn bundled_libraries_stand_in_for_missing_ones() {
    let source = "\
#include <vector>
#include <memory>
#include <string>
#include <cstdio>
#include \"util.hpp\"

struct node { int value; };

int last(node *n, std::vector<std::string> &names)
{
  names.push_back(\"x\");
  RELEASE(n);
  std::printf(\"%zu\\n\", names.size());
  return VALUE(n);
}
";
    let root = tree(
        "bundled",
        &[
            ("compile_flags.txt", "-Iinclude\n-std=c++20\n"),
            ("include/util.hpp", HEADER),
            ("main.cpp", source),
        ],
    );
    let machine = root.join("empty-machine");
    fs::create_dir_all(&machine).expect("create");
    let environment = tx0_c_rules::cpp_environment_on(&root, &machine).expect("flags");
    let found = lines_with(Some(environment.as_ref()), &root, "main.cpp", "use-after-free");
    assert_eq!(found, vec![(14, "`n` is used after it was freed".to_owned())]);
    let notes = environment.notes();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes[0].starts_with("C++: 1 of 1 files preprocessed"), "{notes:?}");
    assert!(notes[1].contains("libc++") && notes[1].contains("musl"), "{notes:?}");
}

/// A rule on the expanded tree judges code that a macro use kept from being judged as
/// written, and leaves alone what the body of a macro puts in place.
#[test]
fn rules_on_the_expanded_tree_report_written_code_only() {
    let header = "\
#include <cstring>
#define CHECKED(x) do { x; } while (0)
#define CLEAR(b, n) memset(b, n, 0)
";
    let source = "\
#include \"util.hpp\"

void wipe(char *buf, int n)
{
  CHECKED(memset(buf, n, 0));
  CLEAR(buf, n);
#ifdef NEVER
  memset(buf, n, 0);
#endif
}
";
    let root = tree(
        "on-expanded",
        &[("compile_flags.txt", "-Iinclude\n"), ("include/util.hpp", header), ("main.cpp", source)],
    );
    let found = lines(&root, "main.cpp", "memset-swapped");
    assert_eq!(found, vec![(5, "`memset` writes zero bytes here; `n` looks like the length".to_owned())]);
    let written = lines_with(None, &root, "main.cpp", "memset-swapped");
    assert!(!written.iter().any(|(line, _)| *line == 5), "{written:?}");
}
