//! C++ units with only the headers that come with tx0: libc++ on musl.

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use support::profile;
use tx0_c_preprocess::builtin::{BUILTIN_INCLUDE, LIBCXX_INCLUDE, MUSL_INCLUDE};
use tx0_c_preprocess::{CompileCommand, Config, Session, Severity};

/// A configuration from `args` whose only system directories are the bundled ones, in the
/// order of a C++ compiler: the C++ library, the compiler's headers, the C library.
fn config(args: &[&str], directory: &Path) -> Config {
    let mut profile = (*profile()).clone();
    profile.system_dirs = vec![LIBCXX_INCLUDE.into(), BUILTIN_INCLUDE.into(), MUSL_INCLUDE.into()];
    profile.quote_dirs.clear();
    let args: Vec<String> = args.iter().map(|&a| a.to_owned()).collect();
    Config::from_args(Arc::new(profile), &args, directory)
}

/// The errors of preprocessing `path` with `config`, as `file:line:column: message`.
fn errors(session: &mut Session, config: &Config, path: &Path) -> Vec<String> {
    let unit = session.preprocess(config, path);
    unit.diagnostics
        .iter()
        .filter(|d| d.severity >= Severity::Error)
        .map(|d| {
            let at = session.locate(d.loc).map_or_else(String::new, |(file, offset)| {
                let (line, column) = session.line_column(file, offset);
                format!("{}:{line}:{column}", session.file_path(file).display())
            });
            format!("{at}: {}", d.message)
        })
        .collect()
}

const STANDARD_HEADERS: &[&str] = &[
    "algorithm",
    "any",
    "array",
    "atomic",
    "bit",
    "bitset",
    "charconv",
    "chrono",
    "cmath",
    "compare",
    "complex",
    "concepts",
    "condition_variable",
    "coroutine",
    "cstddef",
    "cstdint",
    "cstdio",
    "cstdlib",
    "cstring",
    "deque",
    "exception",
    "expected",
    "filesystem",
    "format",
    "forward_list",
    "fstream",
    "functional",
    "future",
    "initializer_list",
    "iomanip",
    "iostream",
    "iterator",
    "limits",
    "list",
    "locale",
    "map",
    "mdspan",
    "memory",
    "memory_resource",
    "mutex",
    "new",
    "numbers",
    "numeric",
    "optional",
    "ostream",
    "print",
    "queue",
    "random",
    "ranges",
    "ratio",
    "regex",
    "scoped_allocator",
    "set",
    "shared_mutex",
    "source_location",
    "span",
    "sstream",
    "stack",
    "stdexcept",
    "stop_token",
    "string",
    "string_view",
    "system_error",
    "thread",
    "tuple",
    "type_traits",
    "typeinfo",
    "unordered_map",
    "unordered_set",
    "utility",
    "valarray",
    "variant",
    "vector",
    "version",
];

#[test]
fn the_standard_library_needs_nothing_from_the_machine() {
    let source: String = STANDARD_HEADERS.iter().flat_map(|h| ["#include <", h, ">\n"]).collect();
    for (std, version) in [("c++17", "201703L"), ("gnu++20", "202002L"), ("c++23", "202302L")] {
        let mut session = Session::new();
        session.add_file("/t/main.cc", format!("{source}long v = __cplusplus; int l = _LIBCPP_VERSION;\n"));
        let config = config(&["-x", "c++", &format!("-std={std}")], "/t".as_ref());
        assert!(config.is_cplusplus());
        assert_eq!(errors(&mut session, &config, "/t/main.cc".as_ref()), Vec::<String>::new(), "{std}");
        let unit = session.preprocess(&config, "/t/main.cc".as_ref());
        let text = unit.text(&session);
        assert!(
            text.ends_with(&format!("long v = {version} ; int l = 210100 ;")),
            "{std}: {}",
            &text[text.len() - 80..]
        );
    }
}

#[test]
fn the_language_comes_from_flags_and_file_names() {
    let directory = Path::new("/t");
    assert!(!config(&[], directory).is_cplusplus());
    assert!(config(&["-x", "c++"], directory).is_cplusplus());
    assert!(config(&["-xc++"], directory).is_cplusplus());
    assert!(config(&["-std=c++20"], directory).is_cplusplus());
    assert!(!config(&["-std=c++20", "-x", "c"], directory).is_cplusplus());
    let command = |file: &str| CompileCommand {
        directory: directory.to_path_buf(),
        file: PathBuf::from(file),
        arguments: vec!["cc".into(), "-c".into(), file.into()],
    };
    let mut profile = (*profile()).clone();
    profile.system_dirs.clear();
    let profile = Arc::new(profile);
    assert!(Config::from_command(Arc::clone(&profile), &command("a.cpp")).is_cplusplus());
    assert!(!Config::from_command(profile, &command("a.c")).is_cplusplus());
    // C sees none of C++'s answers.
    let mut session = Session::new();
    session
        .add_file("/t/a.c", "#if __has_builtin(__remove_reference) || defined(__cplusplus)\nyes\n#endif\n");
    session.add_file(
        "/t/a.cc",
        "#if __has_builtin(__remove_reference) && __has_cpp_attribute(__nodiscard__)\nyes\n#endif\n",
    );
    let unit = session.preprocess(&config(&[], directory), "/t/a.c".as_ref());
    assert_eq!(unit.text(&session), "");
    let unit = session.preprocess(&config(&["-x", "c++"], directory), "/t/a.cc".as_ref());
    assert_eq!(unit.text(&session), "yes");
}

/// The source files of a C++ project in `TX0_CXX_SLICE`, with `include/` of the project
/// as an include directory, preprocess without errors. Headers of the compiler's
/// intrinsics, such as `emmintrin.h`, are not bundled; a file that includes one fails as
/// it would without the compiler, and is counted apart.
///
/// ```text
/// TX0_CXX_SLICE=/path/to/fmt [TX0_CXX_INCLUDE=include TX0_CXX_SOURCES=src] cargo test -p tx0-c-preprocess --test cxx -- --ignored --nocapture
/// ```
#[test]
#[ignore = "needs a project in TX0_CXX_SLICE"]
fn a_project_preprocesses_with_only_the_bundled_headers() {
    let root = PathBuf::from(std::env::var("TX0_CXX_SLICE").expect("TX0_CXX_SLICE names a project"));
    let var = |name: &str, default: &str| std::env::var(name).unwrap_or_else(|_| default.to_owned());
    let include = root.join(var("TX0_CXX_INCLUDE", "include"));
    let config = config(&["-std=c++20", "-I", &include.to_string_lossy()], &root);
    let mut files = Vec::new();
    let mut dirs = vec![root.join(var("TX0_CXX_SOURCES", "src"))];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("read the directory").filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "cc" || e == "cpp") {
                files.push(path);
            }
        }
    }
    files.sort();
    let intrinsics = |e: &String| e.ends_with("intrin.h: No such file or directory");
    let (mut failed, mut without_intrinsics) = (0, 0);
    for file in &files {
        let mut session = Session::new();
        let found = errors(&mut session, &config, file);
        println!("{}: {} errors", file.display(), found.len());
        for error in found.iter().take(5) {
            println!("  {error}");
        }
        if found.iter().all(intrinsics) {
            without_intrinsics += usize::from(!found.is_empty());
        } else {
            failed += 1;
        }
    }
    println!(
        "{} files, {without_intrinsics} missing only intrinsics, {failed} with other errors",
        files.len()
    );
    assert_eq!(failed, 0);
}
