//! Prints the tree and errors of one file, for working on the grammar. Ignored by default:
//!
//! ```text
//! TX0_SQL_DUMP=a.sql cargo test --test dump -- --ignored --nocapture
//! ```
//!
//! The dialect is found from the file unless `TX0_SQL_DIALECT` names one. With
//! `TX0_SQL_ERRORS_ONLY` set, only the errors are printed.

#[test]
#[ignore = "needs TX0_SQL_DUMP"]
fn dump() {
    let path = std::env::var("TX0_SQL_DUMP").expect("TX0_SQL_DUMP names a file");
    let text = std::fs::read(&path).expect("read the file");
    let dialect = std::env::var("TX0_SQL_DIALECT")
        .ok()
        .and_then(|name| tx0_sql::Dialect::from_name(&name))
        .unwrap_or_else(|| tx0_sql::Dialect::detect(&path, &text));
    let tree = tx0_sql::parse(&text, dialect);
    if std::env::var_os("TX0_SQL_ERRORS_ONLY").is_none() {
        print!("{}", tree.dump());
    }
    println!("dialect {dialect:?}");
    for error in tree.errors() {
        #[allow(clippy::naive_bytecount, reason = "a test without dependencies")]
        let line = text[..error.range.start as usize].iter().filter(|&&b| b == b'\n').count() + 1;
        let start = error.range.start as usize;
        let snippet =
            String::from_utf8_lossy(&text[start..(start + 40).min(text.len())]).replace('\n', "\\n");
        println!("{line}: {} at {snippet:?}", error.message);
    }
}
