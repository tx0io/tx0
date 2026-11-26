//! Reading configuration out of a document.

use tx0_toml::{Datetime, ErrorKind, Position, parse};

const MANIFEST: &str = r#"
[package]
name = "tx0"
version = "0.1.0"
edition = 2024
authors = ["Ada", "Grace"]
published = 1979-05-27

[dependencies]
blake3 = "1.8"
"tx0-json" = { path = "crates/json", features = ["std"] }

[[bin]]
name = "tx0"
port = 70000

[target."cfg(unix)".dependencies]
libc = "0.2"
"#;

#[test]
fn typed_lookups() {
    let doc = parse(MANIFEST).unwrap();
    assert_eq!(doc.get_str("package.name").unwrap(), "tx0");
    assert_eq!(doc.get_integer("package.edition").unwrap(), 2024);
    assert_eq!(doc.get_str("package.authors[1]").unwrap(), "Grace");
    assert_eq!(doc.get_str(r#"dependencies."tx0-json".features[0]"#).unwrap(), "std");
    assert_eq!(doc.get_str("dependencies . 'tx0-json' . path").unwrap(), "crates/json");
    assert_eq!(
        doc.get("package.published").unwrap().as_datetime().unwrap(),
        "1979-05-27".parse::<Datetime>().unwrap()
    );
    assert_eq!(doc.get("package.edition").unwrap().as_int::<u16>().unwrap(), 2024);
    assert!(doc.optional("package.license").unwrap().is_none());
    assert!(doc.optional("package.name").unwrap().is_some());

    let authors: Vec<&str> =
        doc.get_array("package.authors").unwrap().map(|item| item.as_str().unwrap()).collect();
    assert_eq!(authors, ["Ada", "Grace"]);
    let dependencies: Vec<(&str, String)> =
        doc.get_table("dependencies").unwrap().map(|(key, item)| (key, item.path().to_owned())).collect();
    assert_eq!(
        dependencies,
        [("blake3", "dependencies.blake3".to_owned()), ("tx0-json", "dependencies.tx0-json".to_owned())]
    );
    let unix: Vec<String> = doc
        .get_table(r#"target."cfg(unix)".dependencies"#)
        .unwrap()
        .map(|(_, item)| item.path().to_owned())
        .collect();
    assert_eq!(unix, [r#"target."cfg(unix)".dependencies.libc"#]);

    let package = doc.get("package").unwrap();
    assert_eq!(package.get_str("version").unwrap(), "0.1.0");
    assert_eq!(package.position(), Position { line: 2, column: 1 });
    let first = doc.get_array("bin").unwrap().next().unwrap();
    assert_eq!(first.path(), "bin[0]");
    assert_eq!(first.get_str("name").unwrap(), "tx0");
}

#[test]
fn errors_say_what_and_where() {
    let doc = parse(MANIFEST).unwrap();
    let message = |result: Result<(), tx0_toml::Error>| result.unwrap_err().to_string();
    assert_eq!(
        message(doc.get_str("package.edition").map(drop)),
        "expected a string for `package.edition`, found an integer at line 5, column 11"
    );
    assert_eq!(
        message(doc.get_bool("dependencies.\"tx0-json\".features").map(drop)),
        "expected a boolean for `dependencies.tx0-json.features`, found an array at line 11, column 49"
    );
    assert_eq!(message(doc.get("workspace.members").map(drop)), "missing key `workspace`");
    assert_eq!(
        message(doc.get(r#"target."cfg(windows)""#).map(drop)),
        "missing key `\"cfg(windows)\"` in `target` at line 17, column 2"
    );
    assert_eq!(
        message(doc.get("package.license").map(drop)),
        "missing key `license` in `package` at line 2, column 1"
    );
    assert_eq!(
        message(doc.get("package.authors[2]").map(drop)),
        "`package.authors` has no element [2], only 2 at line 6, column 11"
    );
    assert_eq!(
        message(doc.get("package.name.first").map(drop)),
        "expected a table for `package.name`, found a string at line 3, column 8"
    );
    assert_eq!(
        message(doc.get("package[0]").map(drop)),
        "expected an array for `package`, found a table at line 2, column 1"
    );
    assert_eq!(
        message(doc.get("bin[0].port").and_then(|item| item.as_int::<u16>()).map(drop)),
        "expected an integer that fits in u16 for `bin[0].port`, found 70000 at line 15, column 8"
    );
    assert_eq!(
        message(doc.root().as_str().map(drop)),
        "expected a string for the document, found a table at line 1, column 1"
    );

    assert_eq!(doc.get("package.license").unwrap_err().kind(), ErrorKind::Missing);
    assert_eq!(doc.optional("package.name.first").unwrap_err().kind(), ErrorKind::WrongType);
    for path in ["package.", ".name", "package..name", "a[", "a[x]", "a b", "a[0"] {
        assert_eq!(doc.get(path).unwrap_err().kind(), ErrorKind::InvalidPath, "{path:?}");
    }
    assert_eq!(doc.get("").unwrap().path(), "");
}
