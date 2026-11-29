#![allow(clippy::cast_possible_truncation)]

use std::collections::BTreeMap;

use tx0_diagnostics::{
    Applicability, Edit, EditError, Finding, Fix, Label, LineIndex, Severity, Sources, Span, apply_edits,
    finding_ids, human, identity, json_lines, sarif, sort_findings,
};
use tx0_json::escape_into;
use tx0_testkit::{Rng, for_each_seed};

const SOURCE: &str = "package main\n\nfunc main() {\n\tconn.Close()\n\tx := \"größe\" + y\n}\n";

fn finding(rule: &str, start: u32, end: u32) -> Finding {
    Finding {
        rule: rule.into(),
        severity: Severity::Warning,
        path: "main.go".into(),
        span: Span::new(start, end),
        message: "the error returned by Close is ignored".into(),
        labels: Vec::new(),
        notes: vec!["a failed close can lose buffered writes".into()],
        fix: Some(Fix {
            description: "check the error".into(),
            applicability: Applicability::Safe,
            edits: vec![Edit { span: Span::new(start, start), replacement: "_ = ".into() }],
        }),
        identity: identity(rule, "main.main", "conn.Close()", 0),
    }
}

fn sources() -> Sources<'static> {
    BTreeMap::from([("main.go", SOURCE)])
}

#[test]
fn human_output() {
    let start = SOURCE.find("conn").unwrap() as u32;
    let mut f = finding("tx0/go:unchecked-error", start, start + 12);
    let y = SOURCE.find('y').unwrap() as u32;
    f.labels.push(Label { span: Span::new(y, y + 1), message: "declared here".into() });
    let expected = "\
warning[tx0/go:unchecked-error]: the error returned by Close is ignored
 --> main.go:4:2  3fa9c2e1
  |
4 |     conn.Close()
  |     ^^^^^^^^^^^^
5 |     x := \"größe\" + y
  |                    ^ declared here
  |
  = note: a failed close can lose buffered writes
  = fix (safe): check the error

";
    assert_eq!(human(&[f], &["3fa9c2e1".to_owned()], &sources()), expected);
}

#[test]
fn identity_ignores_whitespace_and_position() {
    let a = identity("r", "pkg.F", "foo( a,\n\tb )", 0);
    assert_eq!(a, identity("r", "pkg.F", "foo( a, b )", 0));
    assert_ne!(a, identity("r", "pkg.F", "foo( a, c )", 0));
    assert_ne!(a, identity("r", "pkg.G", "foo( a, b )", 0));
    assert_ne!(a, identity("r", "pkg.F", "foo( a, b )", 1));
}

#[test]
fn a_long_text_counts_by_its_ends_and_its_length() {
    let long = |middle: &str| format!("{}{middle}{}", "a ".repeat(2048), " b".repeat(2048));
    let a = identity("r", "pkg.F", &long("x"), 0);
    // The middle is not read, its length is.
    assert_eq!(a, identity("r", "pkg.F", &long("y"), 0));
    assert_ne!(a, identity("r", "pkg.F", &long("xy"), 0));
    assert_ne!(a, identity("r", "pkg.F", &format!("c{}", &long("x")[1..]), 0));
    // At 4 KiB the whole text still counts, whitespace collapsed.
    let whole = "w ".repeat(2048);
    assert_ne!(identity("r", "", &whole, 0), identity("r", "", &whole.replace("w w", "w v"), 0));
    assert_eq!(identity("r", "", &whole, 0), identity("r", "", &whole.replace(' ', "\t"), 0));
    // The windows end between characters, never inside one.
    let wide = format!("a{}", "ß".repeat(4096));
    assert_ne!(identity("r", "", &wide, 0), identity("r", "", &format!("{wide}ß"), 0));
}

#[test]
fn line_index_matches_a_naive_count() {
    let alphabet = ['a', '\n', 'ß', '😀', '\r', '\t', 'z'];
    for_each_seed(2_000, |seed| {
        let mut rng = Rng::new(seed);
        let text: String = (0..rng.below(40)).map(|_| *rng.pick(&alphabet)).collect();
        let index = LineIndex::new(&text);
        for (offset, _) in text.char_indices().chain([(text.len(), ' ')]) {
            let before = &text[..offset];
            let line = before.matches('\n').count() as u32;
            let line_start = before.rfind('\n').map_or(0, |i| i + 1);
            let p = index.position(&text, offset as u32);
            assert_eq!(p.line, line);
            assert_eq!(p.column_utf8 as usize, offset - line_start);
            assert_eq!(p.column_utf16 as usize, before[line_start..].encode_utf16().count());
        }
    });
}

#[test]
fn positions_of_offsets_match_the_line_index() {
    let alphabet = ['a', '\n', 'ß', '😀', '\r', '\t', 'z'];
    for_each_seed(2_000, |seed| {
        let mut rng = Rng::new(seed);
        let text: String = (0..rng.below(40)).map(|_| *rng.pick(&alphabet)).collect();
        let index = LineIndex::new(&text);
        // Any offsets, also inside characters and past the end, in any order and repeated.
        let offsets: Vec<u32> = (0..rng.below(12)).map(|_| rng.below(text.len() as u64 + 3) as u32).collect();
        let found = tx0_diagnostics::positions_of(&text, &offsets);
        let mut expected: Vec<u32> = offsets.clone();
        expected.sort_unstable();
        expected.dedup();
        assert_eq!(found.iter().map(|(o, _)| *o).collect::<Vec<_>>(), expected);
        for (offset, position) in found {
            assert_eq!(position, index.position(&text, offset), "offset {offset} of {text:?}");
        }
    });
}

#[test]
fn edits_apply_as_if_at_once() {
    for_each_seed(3_000, |seed| {
        let mut rng = Rng::new(seed);
        let text: String = (0..rng.below(30)).map(|_| *rng.pick(&['a', 'b', 'ü', ' '])).collect();
        let boundaries: Vec<usize> = text.char_indices().map(|(i, _)| i).chain([text.len()]).collect();
        // Pick ascending, disjoint ranges, then shuffle them.
        let mut cuts: Vec<usize> = (0..rng.below(6) * 2).map(|_| *rng.pick(&boundaries)).collect();
        cuts.sort_unstable();
        cuts.dedup();
        let mut edits: Vec<Edit> = cuts
            .as_chunks::<2>()
            .0
            .iter()
            .filter(|[a, b]| a < b)
            .map(|[a, b]| Edit {
                span: Span::new(*a as u32, *b as u32),
                replacement: "X".repeat(rng.index(3)),
            })
            .collect();
        let mut expected = String::new();
        let mut at = 0;
        for edit in &edits {
            expected.push_str(&text[at..edit.span.start as usize]);
            expected.push_str(&edit.replacement);
            at = edit.span.end as usize;
        }
        expected.push_str(&text[at..]);
        for i in (1..edits.len()).rev() {
            edits.swap(i, rng.index(i + 1));
        }
        assert_eq!(apply_edits(&text, &edits).unwrap(), expected);
    });
}

#[test]
fn invalid_edits_are_rejected() {
    let edit = |s, e| Edit { span: Span::new(s, e), replacement: String::new() };
    assert!(matches!(apply_edits("abc", &[edit(1, 4)]), Err(EditError::OutOfBounds { .. })));
    assert!(matches!(apply_edits("ü", &[edit(1, 2)]), Err(EditError::NotOnCharBoundary(1))));
    assert!(matches!(apply_edits("abcd", &[edit(0, 2), edit(1, 3)]), Err(EditError::Overlap { .. })));
    assert!(matches!(apply_edits("abcd", &[edit(1, 1), edit(1, 1)]), Err(EditError::Overlap { .. })));
    assert_eq!(apply_edits("abcd", &[edit(0, 2), edit(2, 4)]).unwrap(), "");
}

#[test]
fn json_strings_round_trip() {
    for_each_seed(2_000, |seed| {
        let mut rng = Rng::new(seed);
        let mut text: String =
            (0..rng.below(20)).map(|_| char::from_u32(rng.below(0x300) as u32).unwrap_or('?')).collect();
        for special in ['"', '\\', '\u{1}', '😀'] {
            if rng.chance(1, 3) {
                text.push(special);
            }
        }
        let mut out = String::new();
        escape_into(&mut out, &text);
        assert_eq!(parse(&out), Value::Str(text));
    });
}

#[test]
fn machine_outputs_are_valid_and_complete() {
    let start = SOURCE.find("conn").unwrap() as u32;
    let mut findings = vec![finding("b/x:y", start, start + 4), finding("a/x:y", start, start + 4)];
    sort_findings(&mut findings);
    assert_eq!(findings[0].rule, "a/x:y");

    let ids = finding_ids(&findings);
    for line in json_lines(&findings, &ids, None, &sources()).lines() {
        let Value::Obj(fields) = parse(line) else { panic!("object expected") };
        assert!(fields.contains_key("identity") && fields.contains_key("fix") && fields.contains_key("id"));
        assert_eq!(fields["identity_version"], Value::Num(1));
    }

    let doc = parse(&sarif(&findings, &ids, &sources(), "0.0.0", &[]));
    let Value::Obj(doc) = doc else { panic!() };
    assert_eq!(doc["version"], Value::Str("2.1.0".into()));
    let Value::Arr(runs) = &doc["runs"] else { panic!() };
    let Value::Obj(run) = &runs[0] else { panic!() };
    let Value::Arr(results) = &run["results"] else { panic!() };
    assert_eq!(results.len(), 2);
    let Value::Obj(result) = &results[0] else { panic!() };
    let region = &get(&get(&get(&result["locations"], 0), "physicalLocation"), "region");
    // Line 4, after one tab: column 2 in UTF-16 units.
    assert_eq!(get(region, "startLine"), Value::Num(4));
    assert_eq!(get(region, "startColumn"), Value::Num(2));
}

/// Line separators inside strings are escaped, so that a reader that splits the output into
/// lines (Python's `splitlines` splits at U+2028, U+2029 and U+0085 too) keeps each record
/// whole.
#[test]
fn machine_outputs_escape_line_separators() {
    let start = SOURCE.find("conn").unwrap() as u32;
    let mut f = finding("a/x:y", start, start + 4);
    f.message = "a\u{2028}b\u{2029}c\u{85}d".into();
    f.notes = vec!["note\u{2028}".into()];
    let findings = vec![f];
    let ids = finding_ids(&findings);
    let separators =
        |text: &str| text.chars().filter(|c| matches!(c, '\u{2028}' | '\u{2029}' | '\u{85}')).count();

    let lines = json_lines(&findings, &ids, None, &sources());
    assert_eq!(separators(&lines), 0, "{lines}");
    assert!(lines.contains(r"a\u2028b\u2029c\u0085d"), "{lines}");
    assert_eq!(lines.lines().count(), 1);
    let Value::Obj(fields) = parse(lines.trim_end()) else { panic!("object expected") };
    assert_eq!(fields["message"], Value::Str("a\u{2028}b\u{2029}c\u{85}d".into()));

    let doc = sarif(&findings, &ids, &sources(), "0.0.0", &[]);
    assert_eq!(separators(&doc), 0, "{doc}");
    assert!(doc.contains(r"a\u2028b\u2029c\u0085d"), "{doc}");
    parse(&doc);
}

#[test]
fn sarif_paths_are_uri_references() {
    let path = "src/odd dir #1/größe 100%.go";
    let mut f = finding("a/x:y", 0, 4);
    f.path = path.into();
    let sources = BTreeMap::from([(path, SOURCE)]);
    let doc = parse(&sarif(&[f], &["00000000".to_owned()], &sources, "0.0.0", &[]));
    let result = get(&get(&get(&doc, "runs"), 0), "results");
    let location = get(&get(&get(&result, 0), "locations"), 0);
    let uri = get(&get(&location, "physicalLocation"), "artifactLocation");
    assert_eq!(get(&uri, "uri"), Value::Str("src/odd%20dir%20%231/gr%C3%B6%C3%9Fe%20100%25.go".into()));
    let change = get(&get(&get(&get(&result, 0), "fixes"), 0), "artifactChanges");
    assert_eq!(get(&get(&get(&change, 0), "artifactLocation"), "uri"), get(&uri, "uri"));
}

/// A strict JSON parser, enough to check what the writers produce.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Null,
    Bool(bool),
    Num(u64),
    Str(String),
    Arr(Vec<Value>),
    Obj(BTreeMap<String, Value>),
}

fn get(value: &Value, key: impl Key) -> Value {
    key.get(value)
}

trait Key {
    fn get(self, value: &Value) -> Value;
}

impl Key for &str {
    fn get(self, value: &Value) -> Value {
        let Value::Obj(map) = value else { panic!("object expected") };
        map[self].clone()
    }
}

impl Key for usize {
    fn get(self, value: &Value) -> Value {
        let Value::Arr(items) = value else { panic!("array expected") };
        items[self].clone()
    }
}

fn parse(text: &str) -> Value {
    let mut p = Parser { s: text.as_bytes(), i: 0 };
    let v = p.value();
    assert_eq!(p.i, text.len(), "trailing input in {text}");
    v
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn eat(&mut self, b: u8) {
        assert_eq!(self.s[self.i], b, "at {}", self.i);
        self.i += 1;
    }

    fn value(&mut self) -> Value {
        match self.s[self.i] {
            b'{' => {
                self.eat(b'{');
                let mut map = BTreeMap::new();
                while self.s[self.i] != b'}' {
                    if !map.is_empty() {
                        self.eat(b',');
                    }
                    let Value::Str(k) = self.value() else { panic!("key") };
                    self.eat(b':');
                    assert!(map.insert(k, self.value()).is_none(), "duplicate key");
                }
                self.eat(b'}');
                Value::Obj(map)
            }
            b'[' => {
                self.eat(b'[');
                let mut items = Vec::new();
                while self.s[self.i] != b']' {
                    if !items.is_empty() {
                        self.eat(b',');
                    }
                    items.push(self.value());
                }
                self.eat(b']');
                Value::Arr(items)
            }
            b'"' => Value::Str(self.string()),
            b'n' => self.word("null", Value::Null),
            b't' => self.word("true", Value::Bool(true)),
            b'f' => self.word("false", Value::Bool(false)),
            _ => {
                let start = self.i;
                while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
                    self.i += 1;
                }
                Value::Num(std::str::from_utf8(&self.s[start..self.i]).unwrap().parse().expect("number"))
            }
        }
    }

    fn word(&mut self, w: &str, v: Value) -> Value {
        assert_eq!(&self.s[self.i..self.i + w.len()], w.as_bytes());
        self.i += w.len();
        v
    }

    fn string(&mut self) -> String {
        self.eat(b'"');
        let mut out = Vec::new();
        loop {
            let b = self.s[self.i];
            self.i += 1;
            match b {
                b'"' => return String::from_utf8(out).unwrap(),
                b'\\' => {
                    let e = self.s[self.i];
                    self.i += 1;
                    let c = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let hex = std::str::from_utf8(&self.s[self.i..self.i + 4]).unwrap();
                            self.i += 4;
                            char::from_u32(u32::from_str_radix(hex, 16).unwrap()).unwrap()
                        }
                        _ => panic!("bad escape"),
                    };
                    out.extend_from_slice(c.to_string().as_bytes());
                }
                b if b < 0x20 => panic!("unescaped control character"),
                b => out.push(b),
            }
        }
    }
}

#[test]
fn notes_about_the_run_are_execution_notifications_of_its_invocation() {
    let findings = [finding("go:x", 0, 4)];
    let ids = finding_ids(&findings);
    let refs: Vec<&Finding> = findings.iter().collect();
    let id_refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut with_notes = String::new();
    let notes = ["could not read locked.go: denied, skipped".to_owned()];
    tx0_diagnostics::write_sarif_noting(&mut with_notes, &refs, &id_refs, &sources(), "0.0.0", &[], &notes)
        .unwrap();
    let doc = tx0_json::parse(&with_notes).unwrap();
    let run = &doc.get("runs").unwrap().as_array().unwrap()[0];
    let invocation = &run.get("invocations").unwrap().as_array().unwrap()[0];
    assert_eq!(invocation.get("executionSuccessful").and_then(tx0_json::Value::as_bool), Some(true));
    let notification = &invocation.get("toolExecutionNotifications").unwrap().as_array().unwrap()[0];
    assert_eq!(notification.get("level").and_then(tx0_json::Value::as_str), Some("warning"));
    let text = notification.get("message").and_then(|m| m.get("text")).and_then(tx0_json::Value::as_str);
    assert_eq!(text, Some(notes[0].as_str()));
    assert_eq!(run.get("results").unwrap().as_array().unwrap().len(), 1);
    // Without notes there is no invocation, as before.
    let plain = sarif(&findings, &ids, &sources(), "0.0.0", &[]);
    assert!(
        tx0_json::parse(&plain).unwrap().get("runs").unwrap().as_array().unwrap()[0]
            .get("invocations")
            .is_none()
    );
}
