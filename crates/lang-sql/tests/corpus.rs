//! Real code from outside the repository. Ignored by default; run it with a directory of
//! SQL files:
//!
//! ```text
//! TX0_SQL_CORPUS=~/sql cargo test --release --test corpus -- --ignored --nocapture
//! ```
//!
//! Every file must give a valid tree that prints back to it. The dialect of each file is
//! found as the language pack finds it. The test prints, per dialect, how many files and
//! statements there are, how many statements the grammar keeps as generic, and the files
//! with syntax errors. With `TX0_SQL_COUNTS` naming a file, it also writes the number of
//! statements and routines of every file there, for comparison with other parsers.

mod support;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use tx0_sql::Dialect;
use tx0_sql::kind::*;
use tx0_syntax::{SyntaxKind, SyntaxNode};

const EXTENSIONS: &[&str] =
    &["sql", "pls", "pkb", "pks", "plsql", "tsql", "pck", "prc", "fnc", "trg", "tps", "tpb", "pgsql", "psql"];

fn sql_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        // SQL Server Management Studio templates hold `<name, type, value>` placeholders
        // instead of SQL, so they are not part of the measurement.
        if path.file_name().is_some_and(|n| n == ".git" || n == "ssms-templates") {
            continue;
        }
        if path.is_dir() {
            sql_files(&path, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        {
            out.push(path);
        }
    }
}

#[derive(Default)]
struct Stats {
    files: usize,
    bytes: usize,
    statements: usize,
    generic: usize,
    routines: usize,
    error_nodes: usize,
    files_with_errors: usize,
    errors: usize,
}

const ROUTINES: [SyntaxKind; 6] = [
    CREATE_FUNCTION_STMT,
    CREATE_PROCEDURE_STMT,
    CREATE_TRIGGER_STMT,
    CREATE_PACKAGE_STMT,
    CREATE_PACKAGE_BODY_STMT,
    SUBPROGRAM,
];

fn is_statement(node: SyntaxNode<'_>) -> bool {
    node.kind() != SyntaxKind::ERROR && node.kind() != LABEL
}

#[test]
#[ignore = "needs TX0_SQL_CORPUS"]
fn corpus() {
    let root = std::env::var_os("TX0_SQL_CORPUS").expect("TX0_SQL_CORPUS names a directory");
    let mut files = Vec::new();
    sql_files(Path::new(&root), &mut files);
    let mut stats: BTreeMap<&'static str, Stats> = BTreeMap::new();
    let mut counts = String::new();
    let mut failures = Vec::new();
    let mut parse_time = std::time::Duration::ZERO;
    let mut generic_words: BTreeMap<String, usize> = BTreeMap::new();
    for path in &files {
        let Ok(text) = fs::read(path) else { continue };
        let name = path.to_string_lossy();
        let dialect = Dialect::detect(&name, &text);
        let start = Instant::now();
        let tree = tx0_sql::parse(&text, dialect);
        parse_time += start.elapsed();
        if let Err(error) = tree.validate() {
            panic!("{name}: invalid tree: {error}");
        }
        assert!(tree.print() == text, "{name}: the tree does not print back to the input");
        let s = stats.entry(dialect.name()).or_default();
        s.files += 1;
        s.bytes += text.len();
        let root = tree.root();
        let statements = root.children().filter(|n| is_statement(*n)).count();
        let mut generic = 0;
        let mut routines = 0;
        let mut error_nodes = 0;
        for node in root.descendants() {
            match node.kind() {
                k if k == GENERIC_STMT => {
                    generic += 1;
                    let words: Vec<String> = node
                        .tokens()
                        .take(2)
                        .map(|t| String::from_utf8_lossy(t.text()).to_ascii_lowercase())
                        .collect();
                    *generic_words.entry(format!("{} {}", dialect.name(), words.join(" "))).or_default() += 1;
                }
                k if k == SyntaxKind::ERROR => error_nodes += 1,
                k if ROUTINES.contains(&k) => routines += 1,
                _ => {}
            }
        }
        s.statements += statements;
        s.generic += generic;
        s.routines += routines;
        s.error_nodes += error_nodes;
        s.errors += tree.errors().len();
        if let Some(error) = tree.errors().first() {
            s.files_with_errors += 1;
            #[allow(clippy::naive_bytecount, reason = "a test without dependencies")]
            let line = text[..error.range.start as usize].iter().filter(|&&b| b == b'\n').count() + 1;
            failures.push(format!(
                "{name}:{line}: [{}] {} ({} errors)",
                dialect.name(),
                error.message,
                tree.errors().len()
            ));
        }
        let _ = writeln!(counts, "{name}\t{}\t{statements}\t{routines}", dialect.name());
    }
    for failure in &failures {
        println!("{failure}");
    }
    let mut total = Stats::default();
    println!(
        "\n{:<12} {:>6} {:>9} {:>9} {:>8} {:>8} {:>9} {:>7} {:>8}",
        "dialect", "files", "MB", "stmts", "generic", "routines", "err-files", "errors", "errnodes"
    );
    for (dialect, s) in &stats {
        #[allow(clippy::cast_precision_loss)]
        let mb = s.bytes as f64 / 1e6;
        println!(
            "{dialect:<12} {:>6} {mb:>9.2} {:>9} {:>8} {:>8} {:>9} {:>7} {:>8}",
            s.files, s.statements, s.generic, s.routines, s.files_with_errors, s.errors, s.error_nodes
        );
        total.files += s.files;
        total.bytes += s.bytes;
        total.statements += s.statements;
        total.generic += s.generic;
        total.files_with_errors += s.files_with_errors;
        total.error_nodes += s.error_nodes;
    }
    #[allow(clippy::cast_precision_loss)]
    let rate = total.bytes as f64 / 1e6 / parse_time.as_secs_f64();
    println!(
        "total: {} files, {} statements, {} generic, {} files with errors, {} error nodes, {rate:.0} MB/s",
        total.files, total.statements, total.generic, total.files_with_errors, total.error_nodes
    );
    if std::env::var_os("TX0_SQL_GENERIC").is_some() {
        let mut sorted: Vec<_> = generic_words.into_iter().collect();
        sorted.sort_by_key(|entry| std::cmp::Reverse(entry.1));
        for (words, count) in sorted.iter().take(80) {
            println!("generic {count:>6} {words}");
        }
    }
    if let Some(out) = std::env::var_os("TX0_SQL_COUNTS") {
        fs::write(out, counts).expect("write the counts");
    }
}
