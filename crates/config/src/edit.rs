//! Changes to the text of `tx0.toml` that keep everything else as it was written: comments,
//! blank lines, the order of keys and the formatting of the values that are not changed.
//!
//! The text is scanned into key-value lines and table headers with their byte ranges. A
//! change replaces the value of one key, removes its line, or inserts a line where a person
//! would put it: after the last key of its table, or in a new table at the end. Values are
//! written in TOML's inline form. Each change is read back with the strict TOML reader, and a
//! change whose result does not read, or does not read as the value asked for, is refused
//! rather than written.
//!
//! ```
//! use tx0_config::edit::{RuleScope, set_rule_level};
//! use tx0_config::Level;
//!
//! let text = "# Our settings\ntier = \"strict\" # for now\n";
//! let changed = set_rule_level(text, &RuleScope::Project, "tx0/go:self-assignment", Some(Level::Off)).unwrap();
//! assert_eq!(
//!     changed,
//!     "# Our settings\ntier = \"strict\" # for now\n\n[rules]\n\"tx0/go:self-assignment\" = \"off\"\n"
//! );
//! ```

use std::fmt::{self, Write as _};
use std::ops::Range;

use tx0_toml::{Table, Value};

use crate::{Level, ParamValue};

/// Why a change could not be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditError(pub String);

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EditError {}

fn error<T>(message: impl Into<String>) -> Result<T, EditError> {
    Err(EditError(message.into()))
}

/// Which table a key is in: a table by its path (empty for the top level), or the table of
/// one entry of an array of tables, such as the second `[[overrides]]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Table(Vec<String>),
    Entry(Vec<String>, usize),
}

impl Place {
    /// The top level of the document.
    #[must_use]
    pub fn top() -> Self {
        Self::Table(Vec::new())
    }

    /// A table by its dotted path, such as `gate.new`.
    #[must_use]
    pub fn table(path: &str) -> Self {
        Self::Table(path.split('.').filter(|s| !s.is_empty()).map(str::to_owned).collect())
    }
}

/// Where rule settings go: `[rules]`, or an `[[overrides]]` entry for some paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleScope {
    Project,
    Paths(Vec<String>),
}

/// A key-value line: the table it is in, its key, where its value is, and where the line
/// starts and ends (after its newline).
#[derive(Clone, Debug)]
struct Statement {
    owner: Owner,
    key: Vec<String>,
    start: usize,
    value: Range<usize>,
    end: usize,
}

/// The table a line belongs to, by the header above it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Owner {
    path: Vec<String>,
    /// The array of tables this table is in or is, and the index of its current entry.
    entry: Option<(Vec<String>, usize)>,
}

#[derive(Clone, Debug)]
struct Header {
    owner: Owner,
    array: bool,
    start: usize,
}

#[derive(Debug, Default)]
struct Scan {
    statements: Vec<Statement>,
    headers: Vec<Header>,
}

impl Scan {
    fn of(text: &str) -> Result<Self, EditError> {
        let bytes = text.as_bytes();
        let mut scan = Self::default();
        let mut owner = Owner { path: Vec::new(), entry: None };
        let mut arrays: Vec<(Vec<String>, usize)> = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            let start = at;
            let mut p = skip_space(bytes, at);
            match bytes.get(p) {
                None | Some(b'\n' | b'#') => {}
                Some(b'\r') if bytes.get(p + 1) == Some(&b'\n') => {}
                Some(b'[') => {
                    let array = bytes.get(p + 1) == Some(&b'[');
                    p += if array { 2 } else { 1 };
                    let (path, after) = key_path(text, p)?;
                    p = skip_space(bytes, after);
                    let close: &[u8] = if array { b"]]" } else { b"]" };
                    if !bytes[p..].starts_with(close) {
                        return error(format!("cannot read the table header at byte {start}"));
                    }
                    if array {
                        match arrays.iter_mut().find(|(a, _)| *a == path) {
                            Some((_, n)) => *n += 1,
                            None => arrays.push((path.clone(), 0)),
                        }
                    }
                    let entry = arrays
                        .iter()
                        .filter(|(a, _)| path.starts_with(a))
                        .max_by_key(|(a, _)| a.len())
                        .map(|(a, n)| (a.clone(), *n));
                    owner = Owner { path, entry };
                    scan.headers.push(Header { owner: owner.clone(), array, start });
                }
                Some(_) => {
                    let (key, after) = key_path(text, p)?;
                    p = skip_space(bytes, after);
                    if bytes.get(p) != Some(&b'=') {
                        return error(format!("expected `=` after a key at byte {p}"));
                    }
                    let begin = skip_space(bytes, p + 1);
                    let end = value_end(bytes, begin)?;
                    let line_end = line_end(bytes, end);
                    scan.statements.push(Statement {
                        owner: owner.clone(),
                        key,
                        start,
                        value: begin..end,
                        end: line_end,
                    });
                    at = line_end;
                    continue;
                }
            }
            at = line_end(bytes, p);
        }
        Ok(scan)
    }

    fn owner_of(place: &Place) -> impl Fn(&Owner) -> bool + '_ {
        move |owner: &Owner| match place {
            Place::Table(path) => owner.path == *path && owner.entry.is_none(),
            Place::Entry(path, n) => owner.path == *path && owner.entry == Some((path.clone(), *n)),
        }
    }

    fn find(&self, place: &Place, key: &str) -> Option<&Statement> {
        let is_owner = Self::owner_of(place);
        self.statements.iter().find(|s| is_owner(&s.owner) && s.key.len() == 1 && s.key[0] == key)
    }

    /// Whether `key` is defined in some other way: as a dotted key or by a table header.
    fn defined_elsewhere(&self, place: &Place, key: &str) -> bool {
        let (path, entry) = match place {
            Place::Table(path) => (path.clone(), None),
            Place::Entry(path, n) => (path.clone(), Some((path.clone(), *n))),
        };
        let mut full = path.clone();
        full.push(key.to_owned());
        self.headers
            .iter()
            .any(|h| h.owner.path.starts_with(&full) && (entry.is_none() || h.owner.entry == entry))
            || self.statements.iter().any(|s| {
                let mut joined = s.owner.path.clone();
                joined.extend(s.key.iter().cloned());
                s.key.len() > 1 && joined.starts_with(&full)
            })
    }
}

fn skip_space(bytes: &[u8], mut at: usize) -> usize {
    while matches!(bytes.get(at), Some(b' ' | b'\t')) {
        at += 1;
    }
    at
}

/// The position after the end of the line that `at` is on, including its newline.
fn line_end(bytes: &[u8], at: usize) -> usize {
    bytes[at.min(bytes.len())..].iter().position(|&b| b == b'\n').map_or(bytes.len(), |i| at + i + 1)
}

/// A dotted key starting at `at`, and where it ends.
fn key_path(text: &str, mut at: usize) -> Result<(Vec<String>, usize), EditError> {
    let bytes = text.as_bytes();
    let mut path = Vec::new();
    loop {
        at = skip_space(bytes, at);
        match bytes.get(at) {
            Some(b'"') => {
                let end = string_end(bytes, at, b'"')?;
                let parsed = tx0_toml::parse(&format!("k = {}", &text[at..end]))
                    .ok()
                    .and_then(|d| d.get_str("k").ok().map(str::to_owned));
                path.push(parsed.ok_or_else(|| EditError(format!("cannot read the key at byte {at}")))?);
                at = end;
            }
            Some(b'\'') => {
                let end = string_end(bytes, at, b'\'')?;
                path.push(text[at + 1..end - 1].to_owned());
                at = end;
            }
            _ => {
                let begin = at;
                while bytes.get(at).is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')) {
                    at += 1;
                }
                if at == begin {
                    return error(format!("cannot read the key at byte {begin}"));
                }
                path.push(text[begin..at].to_owned());
            }
        }
        let next = skip_space(bytes, at);
        if bytes.get(next) == Some(&b'.') {
            at = next + 1;
        } else {
            return Ok((path, at));
        }
    }
}

/// The end of a single-line string starting with `quote` at `at`.
fn string_end(bytes: &[u8], at: usize, quote: u8) -> Result<usize, EditError> {
    let mut p = at + 1;
    while let Some(&b) = bytes.get(p) {
        match b {
            b'\\' if quote == b'"' => p += 2,
            b'\n' => break,
            b if b == quote => return Ok(p + 1),
            _ => p += 1,
        }
    }
    error(format!("a string that starts at byte {at} does not end on its line"))
}

/// The end of the value starting at `at`: strings of every kind, arrays and inline tables
/// over several lines with comments in them, and other values up to a comment or the end of
/// the line.
fn value_end(bytes: &[u8], at: usize) -> Result<usize, EditError> {
    let rest = &bytes[at.min(bytes.len())..];
    for quote in [&b"\"\"\""[..], &b"'''"[..]] {
        if rest.starts_with(quote) {
            let mut p = at + 3;
            while p < bytes.len() {
                if quote[0] == b'"' && bytes[p] == b'\\' {
                    p += 2;
                    continue;
                }
                if bytes[p..].starts_with(quote) {
                    // Up to two more quotes belong to the string.
                    let mut end = p + 3;
                    while end < bytes.len() && bytes[end] == quote[0] && end < p + 5 {
                        end += 1;
                    }
                    return Ok(end);
                }
                p += 1;
            }
            return error(format!("a string that starts at byte {at} does not end"));
        }
    }
    match rest.first() {
        Some(&q @ (b'"' | b'\'')) => string_end(bytes, at, q),
        Some(b'[' | b'{') => {
            let mut depth = 0usize;
            let mut p = at;
            while p < bytes.len() {
                match bytes[p] {
                    b'[' | b'{' => depth += 1,
                    b']' | b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            return Ok(p + 1);
                        }
                    }
                    q @ (b'"' | b'\'') => {
                        p = if bytes[p..].starts_with(&[q, q, q]) {
                            value_end(bytes, p)?
                        } else {
                            string_end(bytes, p, q)?
                        };
                        continue;
                    }
                    b'#' => p = line_end(bytes, p) - 1,
                    _ => {}
                }
                p += 1;
            }
            error(format!("an array or table that starts at byte {at} does not end"))
        }
        _ => {
            let mut end = at;
            while end < bytes.len() && !matches!(bytes[end], b'#' | b'\n' | b'\r') {
                end += 1;
            }
            while end > at && matches!(bytes[end - 1], b' ' | b'\t') {
                end -= 1;
            }
            Ok(end)
        }
    }
}

/// A key as written in TOML: bare when it can be, quoted otherwise.
fn key_text(key: &str) -> String {
    if !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        key.to_owned()
    } else {
        Value::String(key.to_owned()).to_string()
    }
}

fn header_text(path: &[String], array: bool) -> String {
    let inner: Vec<String> = path.iter().map(|k| key_text(k)).collect();
    if array { format!("[[{}]]", inner.join(".")) } else { format!("[{}]", inner.join(".")) }
}

/// The text of a value in inline form, with spaces inside inline tables as people write them.
fn value_text(value: &Value) -> String {
    match value {
        Value::Table(table) if table.is_empty() => "{}".into(),
        Value::Table(table) => {
            let fields: Vec<String> =
                table.iter().map(|(k, v)| format!("{} = {}", key_text(k), value_text(v))).collect();
            format!("{{ {} }}", fields.join(", "))
        }
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(value_text).collect();
            format!("[{}]", items.join(", "))
        }
        other => other.to_string(),
    }
}

/// The value of a parameter as TOML.
#[must_use]
pub fn param_value(value: &ParamValue) -> Value {
    match value {
        ParamValue::Integer(n) => Value::Integer(*n),
        ParamValue::Bool(b) => Value::Boolean(*b),
        ParamValue::String(s) => Value::String(s.clone()),
        ParamValue::List(items) => Value::Array(items.iter().map(|s| Value::String(s.clone())).collect()),
    }
}

/// A list of strings as TOML.
#[must_use]
pub fn strings(items: &[String]) -> Value {
    Value::Array(items.iter().map(|s| Value::String(s.clone())).collect())
}

/// The newline the text uses.
fn newline(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// Sets `key` in `place` to `value`, or removes it with `None`. The table is created at
/// the end of the text when it does not exist.
///
/// # Errors
///
/// When the text cannot be scanned, the key is defined in a way that cannot be changed in
/// place (by a dotted key or a header of its own), or the result does not read back as asked.
pub fn set(text: &str, place: &Place, key: &str, value: Option<&Value>) -> Result<String, EditError> {
    let scan = Scan::of(text)?;
    let nl = newline(text);
    let out = match (scan.find(place, key), value) {
        (Some(statement), Some(value)) => {
            format!("{}{}{}", &text[..statement.value.start], value_text(value), &text[statement.value.end..])
        }
        (Some(statement), None) => format!("{}{}", &text[..statement.start], &text[statement.end..]),
        (None, None) => return Ok(text.to_owned()),
        (None, Some(value)) => {
            if scan.defined_elsewhere(place, key) {
                return error(format!(
                    "`{key}` is set in a form that cannot be changed here; change it in tx0.toml by hand"
                ));
            }
            insert(text, &scan, place, &format!("{} = {}{nl}", key_text(key), value_text(value)))?
        }
    };
    verify(&out, place, key, value)?;
    Ok(out)
}

/// Inserts `line` as the last key of `place`, creating its table when needed.
fn insert(text: &str, scan: &Scan, place: &Place, line: &str) -> Result<String, EditError> {
    let nl = newline(text);
    let is_owner = Scan::owner_of(place);
    let last = scan.statements.iter().filter(|s| is_owner(&s.owner)).map(|s| s.end).max();
    let header = scan.headers.iter().position(|h| {
        is_owner(&h.owner)
            && match place {
                Place::Table(_) => !h.array,
                Place::Entry(path, _) => h.array && h.owner.path == *path,
            }
    });
    let at = match (last, place) {
        (Some(end), _) => Some(end),
        // An empty top level: before the first table, after the comments that open the file.
        (None, Place::Table(path)) if path.is_empty() => {
            let first = scan.headers.first().map_or(text.len(), |h| h.start);
            let opening = leading_comments(text, first);
            return Ok(if first == text.len() && opening == text.len() {
                format!("{}{}{line}", text, if text.is_empty() || text.ends_with('\n') { "" } else { nl })
            } else if opening > 0 {
                format!("{}{nl}{line}{}", &text[..opening], separated(&text[opening..], nl))
            } else {
                format!("{line}{nl}{}", &text[opening..])
            });
        }
        (None, _) => header.map(|i| line_end(text.as_bytes(), scan.headers[i].start)),
    };
    if let Some(at) = at {
        // A key after the last line of a file without a final newline needs one first.
        let gap = if at == text.len() && !text.is_empty() && !text.ends_with('\n') { nl } else { "" };
        return Ok(format!("{}{gap}{line}{}", &text[..at], &text[at..]));
    }
    let Place::Table(path) = place else {
        return error("the entry of the array of tables does not exist");
    };
    let mut out = text.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(nl);
    }
    if !out.trim().is_empty() && !out.ends_with(&format!("{nl}{nl}")) {
        out.push_str(nl);
    }
    out.push_str(&header_text(path, false));
    out.push_str(nl);
    out.push_str(line);
    Ok(out)
}

/// `rest` with one blank line before it when it does not start with one.
fn separated(rest: &str, nl: &str) -> String {
    if rest.starts_with(nl) || rest.is_empty() { rest.to_owned() } else { format!("{nl}{rest}") }
}

/// The end of the comment lines that open the text, up to the first blank line or `limit`.
fn leading_comments(text: &str, limit: usize) -> usize {
    let mut at = 0;
    for line in text[..limit].split_inclusive('\n') {
        if line.trim_start().starts_with('#') {
            at += line.len();
        } else {
            break;
        }
    }
    at
}

/// Checks that the changed text reads, and reads `key` in `place` as `value`.
fn verify(text: &str, place: &Place, key: &str, value: Option<&Value>) -> Result<(), EditError> {
    let document = tx0_toml::parse(text)
        .map_err(|e| EditError(format!("the change would not read ({e}); change tx0.toml by hand")))?;
    let table = match place {
        Place::Table(path) => lookup(document.table(), path),
        Place::Entry(path, n) => match lookup(document.table(), &path[..]) {
            None => None,
            Some(_) => {
                lookup_array(document.table(), path).and_then(|items| items.get(*n)).and_then(Value::as_table)
            }
        },
    };
    let found = table.and_then(|t| t.get(key));
    if found == value {
        Ok(())
    } else {
        error(format!(
            "the change would not read as `{key}` = {}",
            value.map_or("nothing".into(), value_text)
        ))
    }
}

fn lookup<'a>(table: &'a Table, path: &[String]) -> Option<&'a Table> {
    let mut table = table;
    for key in path {
        table = match table.get(key)? {
            Value::Table(t) => t,
            Value::Array(items) => items.last()?.as_table()?,
            _ => return None,
        };
    }
    Some(table)
}

fn lookup_array<'a>(table: &'a Table, path: &[String]) -> Option<&'a [Value]> {
    let (last, parents) = path.split_last()?;
    lookup(table, parents)?.get(last)?.as_array()
}

/// The value of `key` in `place` as the text says it, if it is there.
fn current(text: &str, place: &Place, key: &str) -> Result<Option<Value>, EditError> {
    let scan = Scan::of(text)?;
    let Some(statement) = scan.find(place, key) else { return Ok(None) };
    let document = tx0_toml::parse(&format!("v = {}", &text[statement.value.clone()]))
        .map_err(|e| EditError(format!("cannot read the value of `{key}`: {e}")))?;
    Ok(document.table().get("v").cloned())
}

/// Where the settings of `rule` for `scope` are: the table that holds the rule's key, and
/// whether the rule has a table of its own there (`[rules."id"]`). For paths without an
/// `[[overrides]]` entry, `None`.
fn rule_place(text: &str, scope: &RuleScope, rule: &str) -> Result<Option<(Place, bool)>, EditError> {
    let scan = Scan::of(text)?;
    match scope {
        RuleScope::Project => {
            let own = scan
                .headers
                .iter()
                .any(|h| h.owner.path == ["rules".to_owned(), rule.to_owned()] && h.owner.entry.is_none());
            Ok(Some(if own {
                (Place::Table(vec!["rules".into(), rule.into()]), true)
            } else {
                (Place::table("rules"), false)
            }))
        }
        RuleScope::Paths(paths) => {
            let overrides = vec!["overrides".to_owned()];
            let count = scan.headers.iter().filter(|h| h.array && h.owner.path == overrides).count();
            for n in 0..count {
                let entry = Place::Entry(overrides.clone(), n);
                let same = current(text, &entry, "paths")?.is_some_and(|v| v == strings(paths));
                if !same {
                    continue;
                }
                let sub = Place::Entry(vec!["overrides".into(), "rules".into()], n);
                let has_sub = scan.headers.iter().any(|h| Scan::owner_of(&sub)(&h.owner));
                if has_sub {
                    return Ok(Some((sub, false)));
                }
                return Ok(Some((entry, false)));
            }
            Ok(None)
        }
    }
}

/// Sets the level of `rule` for `scope`, or removes the level with `None`. Parameters set
/// for the rule stay. A rule with only a level is written as `"id" = "level"`, one with
/// parameters as an inline table.
///
/// # Errors
///
/// As [`set`].
pub fn set_rule_level(
    text: &str,
    scope: &RuleScope,
    rule: &str,
    level: Option<Level>,
) -> Result<String, EditError> {
    change_rule(text, scope, rule, "level", level.map(|l| Value::String(l.as_str().to_owned())))
}

/// Sets a parameter of `rule` in `[rules]`, or removes it with `None`.
///
/// # Errors
///
/// As [`set`].
pub fn set_rule_param(
    text: &str,
    rule: &str,
    name: &str,
    value: Option<&ParamValue>,
) -> Result<String, EditError> {
    change_rule(text, &RuleScope::Project, rule, name, value.map(param_value))
}

fn change_rule(
    text: &str,
    scope: &RuleScope,
    rule: &str,
    field: &str,
    value: Option<Value>,
) -> Result<String, EditError> {
    let Some((place, own_table)) = rule_place(text, scope, rule)? else {
        let RuleScope::Paths(paths) = scope else { unreachable!("the project always has a place") };
        let Some(value) = value else { return Ok(text.to_owned()) };
        return add_override(text, paths, rule, field, value);
    };
    if own_table {
        return set(text, &place, field, value.as_ref());
    }
    // In an `[[overrides]]` entry, rules are an inline table under `rules`.
    if let Place::Entry(path, n) = &place
        && path.len() == 1
    {
        let mut rules = match current(text, &place, "rules")? {
            Some(Value::Table(t)) => t,
            None => Table::new(),
            Some(_) => return error("`rules` of the override is not a table"),
        };
        let setting = merged(rules.get(rule), field, value)?;
        let mut out = Table::new();
        let mut placed = false;
        for (k, v) in rules.iter() {
            if k == rule {
                placed = true;
                if let Some(s) = &setting {
                    out.insert(k, s.clone());
                }
            } else {
                out.insert(k, v.clone());
            }
        }
        if !placed && let Some(s) = setting {
            out.insert(rule, s);
        }
        rules = out;
        let entry = Place::Entry(path.clone(), *n);
        return if rules.is_empty() {
            set(text, &entry, "rules", None)
        } else {
            set(text, &entry, "rules", Some(&Value::Table(rules)))
        };
    }
    let setting = merged(current(text, &place, rule)?.as_ref(), field, value)?;
    set(text, &place, rule, setting.as_ref())
}

/// The setting of a rule after `field` changes: a string for a level alone, an inline
/// table otherwise, `None` when nothing is left.
fn merged(existing: Option<&Value>, field: &str, value: Option<Value>) -> Result<Option<Value>, EditError> {
    let mut table = match existing {
        None => Table::new(),
        Some(Value::String(level)) => {
            let mut t = Table::new();
            t.insert("level", level.clone());
            t
        }
        Some(Value::Table(t)) => t.clone(),
        Some(other) => {
            return error(format!("the rule's setting is {}, not a level or a table", other.type_name()));
        }
    };
    let mut out = Table::new();
    let mut placed = false;
    for (k, v) in table.iter() {
        if k == field {
            placed = true;
            if let Some(value) = &value {
                out.insert(k, value.clone());
            }
        } else {
            out.insert(k, v.clone());
        }
    }
    if !placed && let Some(value) = value {
        out.insert(field, value);
    }
    table = out;
    Ok(match table.len() {
        0 => None,
        1 if table.get("level").is_some() => table.get("level").cloned(),
        _ => Some(Value::Table(table)),
    })
}

/// Appends an `[[overrides]]` entry for `paths` that sets `field` of `rule`.
fn add_override(
    text: &str,
    paths: &[String],
    rule: &str,
    field: &str,
    value: Value,
) -> Result<String, EditError> {
    let nl = newline(text);
    let setting = merged(None, field, Some(value))?.unwrap_or_else(|| Value::Table(Table::new()));
    let mut out = text.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(nl);
    }
    if !out.trim().is_empty() {
        out.push_str(nl);
    }
    out.push_str("[[overrides]]");
    out.push_str(nl);
    let _ = write!(out, "paths = {}{nl}", value_text(&strings(paths)));
    let _ = write!(out, "rules = {{ {} = {} }}{nl}", key_text(rule), value_text(&setting));
    let document = tx0_toml::parse(&out).map_err(|e| EditError(format!("the change would not read: {e}")))?;
    let added = lookup_array(document.table(), &["overrides".to_owned()])
        .and_then(|items| items.last())
        .and_then(Value::as_table)
        .and_then(|t| t.get("rules"))
        .and_then(Value::as_table)
        .and_then(|t| t.get(rule));
    if added != Some(&setting) {
        return error("the new override would not read as written");
    }
    Ok(out)
}

/// What of a pack entry [`set_pack`] changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PackField {
    /// The tier of the packs, or `off`.
    Tier,
    /// The deepest rules of the packs that run.
    Depth,
}

impl PackField {
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Tier => "tier",
            Self::Depth => "depth",
        }
    }
}

/// Sets the tier or the depth of the packs `pattern` names in `[packs]`, or removes it with
/// `None`; the other field stays. An entry with only a tier is written as `"pattern" =
/// "tier"`, one with a depth as an inline table. An entry written with the theme alone,
/// `security = "all"`, is the entry of `security/*`.
///
/// # Errors
///
/// As [`set`], and when the entry is neither a string nor a table.
pub fn set_pack(
    text: &str,
    pattern: &str,
    field: PackField,
    value: Option<&str>,
) -> Result<String, EditError> {
    let place = Place::table("packs");
    let key = match pattern.strip_suffix("/*") {
        Some(theme)
            if current(text, &place, pattern)?.is_none() && current(text, &place, theme)?.is_some() =>
        {
            theme.to_owned()
        }
        _ => pattern.to_owned(),
    };
    let mut table = match current(text, &place, &key)? {
        None => Table::new(),
        Some(Value::String(tier)) => {
            let mut t = Table::new();
            t.insert("tier", tier);
            t
        }
        Some(Value::Table(t)) => t,
        Some(other) => {
            return error(format!("the entry of `{key}` is {}, not a tier or a table", other.type_name()));
        }
    };
    let mut out = Table::new();
    for name in ["tier", "depth"] {
        let kept = if name == field.key() { value.map(Value::from) } else { table.get(name).cloned() };
        if let Some(v) = kept {
            out.insert(name, v);
        }
    }
    for (k, v) in table.iter() {
        if k != "tier" && k != "depth" {
            out.insert(k, v.clone());
        }
    }
    table = out;
    let entry = match table.len() {
        0 => None,
        1 if table.get("tier").is_some() => table.get("tier").cloned(),
        _ => Some(Value::Table(table)),
    };
    set(text, &place, &key, entry.as_ref())
}

/// A unified diff of two versions of a short text, with `context` lines around changes.
#[must_use]
pub fn diff(before: &str, after: &str, context: usize) -> Vec<(char, String)> {
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    // Longest common subsequence over lines; configuration files are short.
    let (n, m) = (old.len(), new.len());
    let mut table = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] =
                if old[i] == new[j] { table[i + 1][j + 1] + 1 } else { table[i + 1][j].max(table[i][j + 1]) };
        }
    }
    let mut all = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && old[i] == new[j] {
            all.push((' ', old[i].to_owned()));
            i += 1;
            j += 1;
        } else if i < n && (j == m || table[i + 1][j] >= table[i][j + 1]) {
            all.push(('-', old[i].to_owned()));
            i += 1;
        } else {
            all.push(('+', new[j].to_owned()));
            j += 1;
        }
    }
    let changed: Vec<usize> =
        all.iter().enumerate().filter(|(_, (c, _))| *c != ' ').map(|(i, _)| i).collect();
    let keep = |i: usize| changed.iter().any(|&c| c.abs_diff(i) <= context);
    let mut out = Vec::new();
    let mut skipped = false;
    for (index, line) in all.into_iter().enumerate() {
        if keep(index) {
            if skipped && !out.is_empty() {
                out.push(('~', String::new()));
            }
            skipped = false;
            out.push(line);
        } else {
            skipped = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{PackField, Place, RuleScope, diff, set, set_pack, set_rule_level, set_rule_param, strings};
    use crate::{Config, Level, ParamValue, Tier};
    use tx0_toml::Value;

    const COMMENTED: &str = "\
# Settings for the shop.
# Keep this file short.

tier = \"recommended\"   # raise to strict after the release
exclude = [
    \"vendor/**\", # third party
    \"gen/**\",
]

[rules]
# The team agreed on these.
\"tx0/go:self-assignment\" = \"warning\"
\"tx0/go:function-length\" = { level = \"warning\", max = 80 } # long handlers

[[overrides]]
paths = [\"**/*_test.go\"]
rules = { \"tx0/go:unchecked-error\" = \"off\" }

[gate]
errors = 0 # never
";

    fn config(text: &str) -> Config {
        Config::parse(text).unwrap_or_else(|e| panic!("{e:?}\n{text}"))
    }

    #[test]
    fn changing_a_value_keeps_comments_and_formatting() {
        let out = set(COMMENTED, &Place::top(), "tier", Some(&Value::from("strict"))).unwrap();
        assert_eq!(out, COMMENTED.replace("tier = \"recommended\"", "tier = \"strict\""));
        assert_eq!(config(&out).tier, Tier::Strict);

        let list = strings(&["vendor/**".into(), "third_party/**".into()]);
        let out = set(COMMENTED, &Place::top(), "exclude", Some(&list)).unwrap();
        assert!(out.contains("exclude = [\"vendor/**\", \"third_party/**\"]\n\n[rules]"), "{out}");
        assert!(out.contains("# raise to strict after the release"));
        assert_eq!(config(&out).exclude, ["vendor/**", "third_party/**"]);

        let out = set(COMMENTED, &Place::table("gate"), "errors", Some(&Value::Integer(3))).unwrap();
        assert!(out.ends_with("errors = 3 # never\n"), "{out}");
    }

    #[test]
    fn adding_and_removing_keys() {
        let out = set(COMMENTED, &Place::top(), "baseline", Some(&Value::from("b.json"))).unwrap();
        assert!(out.contains("    \"gen/**\",\n]\nbaseline = \"b.json\"\n\n[rules]"), "{out}");
        let out = set(&out, &Place::top(), "baseline", None).unwrap();
        assert_eq!(out, COMMENTED);

        let out = set(COMMENTED, &Place::table("gate"), "warnings", Some(&Value::Integer(10))).unwrap();
        assert!(out.ends_with("[gate]\nerrors = 0 # never\nwarnings = 10\n"), "{out}");

        let out = set(COMMENTED, &Place::table("duplicates"), "min_lines", Some(&Value::Integer(8))).unwrap();
        assert!(out.ends_with("errors = 0 # never\n\n[duplicates]\nmin_lines = 8\n"), "{out}");
        assert_eq!(config(&out).duplicates.min_lines, 8);

        let out = set(COMMENTED, &Place::table("gate.new"), "coverage", Some(&Value::Integer(80))).unwrap();
        assert!(out.ends_with("[gate.new]\ncoverage = 80\n"), "{out}");
        assert!(config(&out).gate.new.coverage.is_some());
    }

    #[test]
    fn the_top_level_of_files_without_one() {
        let out = set("", &Place::top(), "tier", Some(&Value::from("strict"))).unwrap();
        assert_eq!(out, "tier = \"strict\"\n");
        let out = set("# hi\n\n[rules]\n", &Place::top(), "tier", Some(&Value::from("all"))).unwrap();
        assert_eq!(out, "# hi\n\ntier = \"all\"\n\n[rules]\n");
        let out = set("[rules]\n", &Place::top(), "tier", Some(&Value::from("all"))).unwrap();
        assert_eq!(out, "tier = \"all\"\n\n[rules]\n");
        let out = set("tier = \"all\"", &Place::top(), "baseline", Some(&Value::from("b"))).unwrap();
        assert_eq!(out, "tier = \"all\"\nbaseline = \"b\"\n");
    }

    #[test]
    fn rule_levels_in_every_form() {
        let project = RuleScope::Project;
        // A plain level is replaced.
        let out = set_rule_level(COMMENTED, &project, "tx0/go:self-assignment", Some(Level::Off)).unwrap();
        assert!(out.contains("\"tx0/go:self-assignment\" = \"off\"\n"), "{out}");
        // An inline table keeps its parameters and the comment after it.
        let out = set_rule_level(COMMENTED, &project, "tx0/go:function-length", Some(Level::Note)).unwrap();
        assert!(
            out.contains("\"tx0/go:function-length\" = { level = \"note\", max = 80 } # long handlers"),
            "{out}"
        );
        // A new rule goes after the last one.
        let out = set_rule_level(COMMENTED, &project, "tx0/go:empty-block", Some(Level::Error)).unwrap();
        assert!(
            out.contains("# long handlers\n\"tx0/go:empty-block\" = \"error\"\n\n[[overrides]]"),
            "{out}"
        );
        // Removing the level of a rule with only a level removes its line.
        let out = set_rule_level(COMMENTED, &project, "tx0/go:self-assignment", None).unwrap();
        assert!(!out.contains("self-assignment"), "{out}");
        assert!(out.contains("# The team agreed on these.\n\"tx0/go:function-length\""), "{out}");
        // A parameter added to a rule with a plain level makes it a table.
        let out = set_rule_param(COMMENTED, "tx0/go:self-assignment", "max", Some(&ParamValue::Integer(3)))
            .unwrap();
        assert!(out.contains("\"tx0/go:self-assignment\" = { level = \"warning\", max = 3 }"), "{out}");
        let out = set_rule_param(&out, "tx0/go:self-assignment", "max", None).unwrap();
        assert_eq!(out, COMMENTED);
        // A rule with a table of its own.
        let text = "[rules.\"tx0/go:x\"]\nlevel = \"warning\" # why\nmax = 3\n";
        let out = set_rule_level(text, &project, "tx0/go:x", Some(Level::Off)).unwrap();
        assert_eq!(out, "[rules.\"tx0/go:x\"]\nlevel = \"off\" # why\nmax = 3\n");
    }

    #[test]
    fn rule_levels_for_paths() {
        let tests = RuleScope::Paths(vec!["**/*_test.go".into()]);
        let out = set_rule_level(COMMENTED, &tests, "tx0/go:self-assignment", Some(Level::Off)).unwrap();
        assert!(
            out.contains(
                "rules = { \"tx0/go:unchecked-error\" = \"off\", \"tx0/go:self-assignment\" = \"off\" }\n"
            ),
            "{out}"
        );
        let parsed = config(&out);
        assert_eq!(parsed.overrides.len(), 1);
        assert_eq!(parsed.overrides[0].rules.len(), 2);

        let api = RuleScope::Paths(vec!["api/**".into()]);
        let out = set_rule_level(COMMENTED, &api, "tx0/go:self-assignment", Some(Level::Note)).unwrap();
        assert!(
            out.ends_with(
                "errors = 0 # never\n\n[[overrides]]\npaths = [\"api/**\"]\nrules = { \"tx0/go:self-assignment\" = \"note\" }\n"
            ),
            "{out}"
        );
        let parsed = config(&out);
        assert_eq!(parsed.overrides.len(), 2);
        assert_eq!(parsed.gate.errors, Some(0), "the gate is still the gate");
        // Taking it back removes the rules of the entry, not the comments around it.
        let out = set_rule_level(&out, &api, "tx0/go:self-assignment", None).unwrap();
        assert!(out.ends_with("[[overrides]]\npaths = [\"api/**\"]\n"), "{out}");
    }

    #[test]
    fn values_that_cannot_be_changed_in_place_are_refused() {
        let text = "rules.\"tx0/go:x\" = \"off\"\n";
        let error = set(text, &Place::table("rules"), "tx0/go:y", Some(&Value::from("off"))).unwrap_err();
        assert!(error.0.contains("by hand"), "{error}");
        assert!(set("tier = \"x\n", &Place::top(), "tier", Some(&Value::from("all"))).is_err());
    }

    #[test]
    fn crlf_and_strings_of_every_kind() {
        let text = "tier = \"all\"\r\n[rules]\r\n\"tx0/go:x\" = 'warning'\r\n";
        let out = set_rule_level(text, &RuleScope::Project, "tx0/go:y", Some(Level::Off)).unwrap();
        assert_eq!(
            out,
            "tier = \"all\"\r\n[rules]\r\n\"tx0/go:x\" = 'warning'\r\n\"tx0/go:y\" = \"off\"\r\n"
        );
        let text = "a = \"\"\"\nx = 1\n\"\"\"\nb = '''#'''\nc = [ # [\n 1,\n]\n";
        let out = set(text, &Place::top(), "c", Some(&Value::Array(vec![Value::Integer(2)]))).unwrap();
        assert_eq!(out, "a = \"\"\"\nx = 1\n\"\"\"\nb = '''#'''\nc = [2]\n");
    }

    #[test]
    fn edits_round_trip_on_generated_files() {
        tx0_testkit::check("set then remove gives the text back", 300, |g| {
            let comment = g.string_of(0..=12, "ab #=[]\"'");
            let base =
                format!("# {comment}\ntier = \"default\" # {comment}\n\n[rules]\n\"tx0/go:a\" = \"note\"\n");
            let key = ["baseline", "zz"][g.index(2)];
            let value = Value::String(g.string_of(0..=8, "ab\"\\ #"));
            let added = set(&base, &Place::top(), key, Some(&value)).unwrap();
            assert_eq!(tx0_toml::parse(&added).unwrap().table().get(key), Some(&value));
            assert_eq!(set(&added, &Place::top(), key, None).unwrap(), base);
        });
    }

    #[test]
    fn pack_entries_in_both_forms() {
        let text = "tier = \"recommended\"\n";
        let all = set_pack(text, "security/*", PackField::Tier, Some("all")).unwrap();
        assert_eq!(all, "tier = \"recommended\"\n\n[packs]\n\"security/*\" = \"all\"\n");
        let deep = set_pack(&all, "security/*", PackField::Depth, Some("deep")).unwrap();
        assert!(deep.ends_with("\"security/*\" = { tier = \"all\", depth = \"deep\" }\n"), "{deep}");
        let depth_only = set_pack(&deep, "security/*", PackField::Tier, None).unwrap();
        assert!(depth_only.ends_with("\"security/*\" = { depth = \"deep\" }\n"), "{depth_only}");
        let emptied = set_pack(&depth_only, "security/*", PackField::Depth, None).unwrap();
        assert_eq!(emptied, "tier = \"recommended\"\n\n[packs]\n");
        // The theme alone is the entry of its packs, and comments stay.
        let themed = "[packs]\nsecurity = \"all\" # for the audit\n\"style/naming\" = \"off\"\n";
        let stricter = set_pack(themed, "security/*", PackField::Tier, Some("strict")).unwrap();
        assert_eq!(stricter, "[packs]\nsecurity = \"strict\" # for the audit\n\"style/naming\" = \"off\"\n");
        let capped =
            set_pack(&stricter, "reliability/null-safety", PackField::Depth, Some("project")).unwrap();
        let config = config(&capped);
        let entry = config.packs.iter().find(|p| p.pattern == "reliability/null-safety").unwrap();
        assert_eq!(entry.depth, Some(crate::Depth::Project));
        assert_eq!(entry.selection, None);
        assert_eq!(config.packs[0].pattern, "security/*");
        assert_eq!(config.packs[0].selection, Some(crate::Selection::Tier(Tier::Strict)));
    }

    #[test]
    fn diffs_of_short_texts() {
        let lines = diff("a\nb\nc\nd\ne\nf\n", "a\nb\nC\nd\ne\nf\n", 1);
        let shown: Vec<String> = lines.iter().map(|(c, l)| format!("{c}{l}")).collect();
        assert_eq!(shown, [" b", "-c", "+C", " d"]);
    }
}
