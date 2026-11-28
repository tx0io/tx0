//! Tree dumps for the constructs of every dialect and for recovery from common errors.
//!
//! Each `snapshots/<dialect>_<name>.sql` has its expected dump in `snapshots/<dialect>_<name>.tree`.
//! The prefix names the dialect: `ansi`, `pg`, `mysql`, `sqlite`, `tsql` or `plsql`. Files
//! whose name contains `_error_` are expected to have errors, all others to have none.
//! After an intended change, `TX0_BLESS=1 cargo test --test snapshots` rewrites the dumps,
//! and the diff shows what changed.

mod support;

use std::fs;
use std::path::Path;

use tx0_sql::Dialect;

fn dialect_of(name: &str) -> Dialect {
    match name.split('_').next() {
        Some("pg") => Dialect::Postgres,
        Some("mysql") => Dialect::MySql,
        Some("sqlite") => Dialect::Sqlite,
        Some("tsql") => Dialect::TSql,
        Some("plsql") => Dialect::PlSql,
        _ => Dialect::Ansi,
    }
}

#[test]
fn snapshots() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let bless = std::env::var_os("TX0_BLESS").is_some();
    let mut inputs: Vec<_> = fs::read_dir(&dir)
        .expect("read the snapshot directory")
        .map(|entry| entry.expect("read a snapshot entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "sql"))
        .collect();
    inputs.sort();
    assert!(!inputs.is_empty(), "no snapshots in {}", dir.display());
    let mut stale = Vec::new();
    for input in &inputs {
        let text = fs::read(input).expect("read a snapshot input");
        let name = input.file_stem().unwrap().to_string_lossy().into_owned();
        let dialect = dialect_of(&name);
        let tree = support::check(&text, dialect);
        assert_eq!(
            name.contains("_error_"),
            !tree.errors().is_empty(),
            "{name}:\n{}",
            support::error_list(&tree)
        );
        let expected_path = input.with_extension("tree");
        let actual = tree.dump();
        if bless {
            fs::write(&expected_path, &actual).expect("write a snapshot");
        } else if fs::read_to_string(&expected_path).ok().as_deref() != Some(actual.as_str()) {
            stale.push(name);
        }
    }
    assert!(stale.is_empty(), "snapshots differ, rerun with TX0_BLESS=1 and review the diff: {stale:?}");
}
