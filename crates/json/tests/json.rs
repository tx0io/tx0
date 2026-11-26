#![allow(clippy::cast_possible_truncation)]

use std::fmt::Write as _;
use std::process::Command;

use tx0_json::{ErrorKind, MAX_DEPTH, Number, Value, parse};
use tx0_testkit::{Rng, TempDir, for_each_seed};

fn random_value(rng: &mut Rng, depth: usize) -> Value {
    let leaf = depth >= 4 || rng.chance(1, 2);
    match rng.below(if leaf { 4 } else { 6 }) {
        0 => Value::Null,
        1 => Value::Bool(rng.chance(1, 2)),
        2 => Value::Number(Number::from(rng.next_u64().cast_signed() >> rng.below(64))),
        3 => Value::String(
            (0..rng.below(8)).map(|_| *rng.pick(&['a', '"', '\\', '\n', '\u{1}', 'ß', '😀', '/'])).collect(),
        ),
        4 => Value::Array((0..rng.below(4)).map(|_| random_value(rng, depth + 1)).collect()),
        _ => Value::Object(
            (0..rng.below(4)).map(|i| (format!("k{i}"), random_value(rng, depth + 1))).collect(),
        ),
    }
}

#[test]
fn written_values_parse_back() {
    for_each_seed(5_000, |seed| {
        let value = random_value(&mut Rng::new(seed), 0);
        assert_eq!(parse(&value.to_json()).unwrap(), value);
    });
}

#[test]
fn strictness() {
    let rejected = [
        ("", ErrorKind::UnexpectedEnd),
        ("[1,]", ErrorKind::UnexpectedCharacter),
        ("{\"a\":1,}", ErrorKind::UnexpectedCharacter),
        ("01", ErrorKind::TrailingCharacters),
        ("1.", ErrorKind::InvalidNumber),
        ("-", ErrorKind::InvalidNumber),
        ("1e", ErrorKind::InvalidNumber),
        ("NaN", ErrorKind::UnexpectedCharacter),
        ("\"\\ud800\"", ErrorKind::LoneSurrogate),
        ("\"\\udc00\"", ErrorKind::LoneSurrogate),
        ("\"\\x\"", ErrorKind::InvalidEscape),
        ("\"a\u{1}b\"", ErrorKind::ControlCharacter),
        ("{\"a\":1,\"a\":2}", ErrorKind::DuplicateKey),
        ("// c\n1", ErrorKind::UnexpectedCharacter),
        ("1 2", ErrorKind::TrailingCharacters),
        ("\u{a0}1", ErrorKind::UnexpectedCharacter),
    ];
    for (text, kind) in rejected {
        assert_eq!(parse(text).map_err(|e| e.kind), Err(kind), "{text:?}");
    }
    assert_eq!(parse(" \"\\ud83d\\ude00\\/\" ").unwrap(), Value::String("😀/".into()));
    assert_eq!(parse("-0.5e+3").unwrap().as_u64(), None);
    assert_eq!(parse("18446744073709551615").unwrap().as_u64(), Some(u64::MAX));
    assert_eq!(parse("18446744073709551616").unwrap().as_u64(), None);
}

#[test]
fn depth_is_bounded() {
    let ok = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
    assert!(parse(&ok).is_ok());
    let deep = format!("{}{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
    assert_eq!(parse(&deep).unwrap_err().kind, ErrorKind::TooDeep);
    let hostile = "[".repeat(1_000_000);
    assert_eq!(parse(&hostile).unwrap_err().kind, ErrorKind::TooDeep);
}

#[test]
fn damaged_input_never_panics_and_accepted_input_is_stable() {
    for_each_seed(20_000, |seed| {
        let mut rng = Rng::new(seed);
        let text = random_value(&mut rng, 0).to_json();
        let mut bytes = text.into_bytes();
        for _ in 0..=rng.below(3) {
            if bytes.is_empty() {
                break;
            }
            let i = rng.index(bytes.len());
            bytes[i] = *rng.pick(b"{}[]\":,\\0123456789-+.eEtrufalsn \x01u");
        }
        let Ok(text) = String::from_utf8(bytes) else { return };
        if let Ok(value) = parse(&text) {
            assert_eq!(parse(&value.to_json()).unwrap(), value);
        }
    });
}

/// Python's json module, made strict about duplicates and constants, must agree on what is
/// valid. Skipped without python3.
#[test]
fn agrees_with_python_on_validity() {
    let Ok(probe) = Command::new("python3").arg("-c").arg("print(1)").output() else { return };
    if !probe.status.success() {
        return;
    }
    let mut rng = Rng::new(7);
    let mut cases = Vec::new();
    for _ in 0..3_000 {
        let base = random_value(&mut rng, 0).to_json();
        let mut bytes = base.into_bytes();
        if !bytes.is_empty() && rng.chance(2, 3) {
            let i = rng.index(bytes.len());
            bytes[i] = *rng.pick(b"{}[]\":,0123456789-.e ");
        }
        if let Ok(text) = String::from_utf8(bytes) {
            // Python accepts lone surrogates; those are covered by the strictness test.
            if !text.contains("\\u") {
                cases.push(text);
            }
        }
    }
    let dir = TempDir::new();
    let input = dir.path().join("cases.json");
    let mut encoded = String::from("[");
    for (i, case) in cases.iter().enumerate() {
        if i > 0 {
            encoded.push(',');
        }
        tx0_json::escape_into(&mut encoded, case);
    }
    encoded.push(']');
    std::fs::write(&input, encoded).unwrap();
    let script = r#"
import json, sys
def strict(pairs):
    keys = [k for k, _ in pairs]
    if len(keys) != len(set(keys)): raise ValueError("dup")
    return dict(pairs)
def reject(_): raise ValueError("constant")
out = []
for case in json.load(open(sys.argv[1])):
    try:
        json.loads(case, object_pairs_hook=strict, parse_constant=reject)
        out.append("1")
    except Exception:
        out.append("0")
print("".join(out))
"#;
    let output = Command::new("python3").arg("-c").arg(script).arg(&input).output().unwrap();
    let verdicts = String::from_utf8(output.stdout).unwrap();
    let mut disagreements = String::new();
    for (case, verdict) in cases.iter().zip(verdicts.trim().chars()) {
        let ours = parse(case).is_ok();
        // Python allows any depth below its recursion limit; we stop at MAX_DEPTH.
        if ours != (verdict == '1') {
            let _ = writeln!(disagreements, "{case:?}: python {verdict}, tx0 {ours}");
        }
    }
    assert!(disagreements.is_empty(), "{disagreements}");
}
