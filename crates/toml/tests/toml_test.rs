//! The TOML 1.0.0 cases of toml-test, vendored in `tests/toml-test`: every valid document
//! must read to the value its JSON file describes, also after writing it out and reading it
//! again, and every invalid document must be rejected.

use std::fs;
use std::path::{Path, PathBuf};

use tx0_json::Value as Json;
use tx0_toml::{Datetime, Value, parse, parse_bytes, write};

fn suite(kind: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/toml-test").join(kind)
}

/// The `.toml` files below `dir`, sorted.
fn documents(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "toml") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

fn name(path: &Path) -> String {
    path.strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/toml-test"))
        .unwrap()
        .display()
        .to_string()
}

/// Checks `actual` against the tagged JSON of toml-test, in which tables are objects, arrays
/// are arrays and every other value is `{"type": ..., "value": ...}` with a string value.
fn compare(expected: &Json, actual: &Value, at: &str) -> Result<(), String> {
    let mismatch = || Err(format!("at `{at}`: expected {}, found {actual:?}", expected.to_json()));
    if let Some((kind, text)) = tagged(expected) {
        return if same_scalar(kind, text, actual) { Ok(()) } else { mismatch() };
    }
    match (expected, actual) {
        (Json::Object(members), Value::Table(table)) => {
            if members.len() != table.len() {
                return mismatch();
            }
            for (key, member) in members {
                let Some(value) = table.get(key) else { return mismatch() };
                compare(member, value, &format!("{at}.{key}"))?;
            }
            Ok(())
        }
        (Json::Array(elements), Value::Array(items)) if elements.len() == items.len() => {
            for (i, (element, item)) in elements.iter().zip(items).enumerate() {
                compare(element, item, &format!("{at}[{i}]"))?;
            }
            Ok(())
        }
        _ => mismatch(),
    }
}

fn tagged(json: &Json) -> Option<(&str, &str)> {
    match json.as_object()? {
        [(k1, kind), (k2, text)] if k1 == "type" && k2 == "value" => Some((kind.as_str()?, text.as_str()?)),
        [(k1, text), (k2, kind)] if k1 == "value" && k2 == "type" => Some((kind.as_str()?, text.as_str()?)),
        _ => None,
    }
}

fn same_scalar(kind: &str, text: &str, actual: &Value) -> bool {
    match (kind, actual) {
        ("string", Value::String(s)) => s == text,
        ("integer", Value::Integer(n)) => text.parse() == Ok(*n),
        ("bool", Value::Boolean(b)) => text.parse() == Ok(*b),
        ("float", Value::Float(f)) => match text.trim_start_matches(['+', '-']) {
            "nan" => f.is_nan(),
            "inf" => f.is_infinite() && (*f < 0.0) == text.starts_with('-'),
            _ => text.parse() == Ok(*f),
        },
        ("datetime" | "datetime-local" | "date-local" | "time-local", Value::Datetime(datetime)) => {
            text.parse::<Datetime>().is_ok_and(|expected| expected == *datetime)
        }
        _ => false,
    }
}

#[test]
fn valid_documents_read_as_expected() {
    let cases = documents(&suite("valid"));
    assert!(cases.len() > 200, "the suite is missing");
    let mut failures = Vec::new();
    for path in &cases {
        let expected = tx0_json::parse(&fs::read_to_string(path.with_extension("json")).unwrap()).unwrap();
        let document = match parse_bytes(&fs::read(path).unwrap()) {
            Ok(document) => document,
            Err(error) => {
                failures.push(format!("{}: {error}", name(path)));
                continue;
            }
        };
        let read = Value::Table(document.table().clone());
        if let Err(why) = compare(&expected, &read, "") {
            failures.push(format!("{}: {why}", name(path)));
            continue;
        }
        let written = write(document.table());
        match parse(&written) {
            Ok(again) => {
                if let Err(why) = compare(&expected, &Value::Table(again.into_table()), "") {
                    failures.push(format!("{} after writing:\n{written}\n{why}", name(path)));
                }
            }
            Err(error) => failures.push(format!("{} after writing:\n{written}\n{error}", name(path))),
        }
    }
    assert!(failures.is_empty(), "{} of {} failed:\n{}", failures.len(), cases.len(), failures.join("\n"));
}

#[test]
fn invalid_documents_are_rejected() {
    let cases = documents(&suite("invalid"));
    assert!(cases.len() > 500, "the suite is missing");
    let accepted: Vec<String> = cases
        .iter()
        .filter(|path| parse_bytes(&fs::read(path).unwrap()).is_ok())
        .map(|path| name(path))
        .collect();
    assert!(accepted.is_empty(), "{} of {} accepted:\n{}", accepted.len(), cases.len(), accepted.join("\n"));
}
