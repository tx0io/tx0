//! Writing documents in one canonical form.
//!
//! Every table writes its plain entries first, in their order, then its tables and arrays of
//! tables in their order, each under a header. A table that holds only tables gets no header
//! of its own, since the headers below it create it. Keys are bare where TOML allows it.
//! Strings use basic quotes and escape exactly the quote, the backslash and control
//! characters. Floats take the shortest form that reads back to the same number, and
//! date-times are written with `T` and `Z`. The output thus depends only on the value, and
//! [`parse`](crate::parse) gives back the value with its entries in that order.

use std::fmt::Write as _;

use crate::{Table, Value};

/// The document form of `table`. An empty table gives an empty document; any other ends with
/// a newline.
///
/// Values nested deeper than [`MAX_DEPTH`](crate::MAX_DEPTH) are written all the same, but
/// do not read back.
#[must_use]
pub fn write(table: &Table) -> String {
    let mut out = String::new();
    section(&mut out, &mut Vec::new(), table, Header::None);
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Header {
    /// The top level, which has no header.
    None,
    Table,
    ArrayElement,
}

/// The tables of `value` if it is written as an array of tables: a non-empty array of
/// nothing but tables.
fn array_of_tables(value: &Value) -> Option<impl Iterator<Item = &Table>> {
    match value {
        Value::Array(items) if !items.is_empty() && items.iter().all(|item| item.as_table().is_some()) => {
            Some(items.iter().filter_map(Value::as_table))
        }
        _ => None,
    }
}

/// Whether `value` is written under a header of its own rather than as `key = value`.
fn has_header(value: &Value) -> bool {
    matches!(value, Value::Table(_)) || array_of_tables(value).is_some()
}

fn section<'a>(out: &mut String, path: &mut Vec<&'a str>, table: &'a Table, header: Header) {
    let written = match header {
        Header::None => false,
        Header::Table => table.is_empty() || table.iter().any(|(_, item)| !has_header(item)),
        Header::ArrayElement => true,
    };
    if written {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(if header == Header::ArrayElement { "[[" } else { "[" });
        for (i, name) in path.iter().enumerate() {
            if i > 0 {
                out.push('.');
            }
            key(out, name);
        }
        out.push_str(if header == Header::ArrayElement { "]]\n" } else { "]\n" });
    }
    for (name, item) in table.iter().filter(|(_, item)| !has_header(item)) {
        key(out, name);
        out.push_str(" = ");
        value(out, item);
        out.push('\n');
    }
    for (name, item) in table.iter() {
        path.push(name);
        if let Value::Table(inner) = item {
            section(out, path, inner, Header::Table);
        } else if let Some(elements) = array_of_tables(item) {
            for element in elements {
                section(out, path, element, Header::ArrayElement);
            }
        }
        path.pop();
    }
}

/// The inline form of `item`.
pub(crate) fn value(out: &mut String, item: &Value) {
    match item {
        Value::String(s) => string(out, s),
        Value::Integer(n) => {
            let _ = write!(out, "{n}");
        }
        Value::Float(f) => float(out, *f),
        Value::Boolean(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Datetime(datetime) => {
            let _ = write!(out, "{datetime}");
        }
        Value::Array(items) => {
            out.push('[');
            for (i, element) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                value(out, element);
            }
            out.push(']');
        }
        Value::Table(table) if table.is_empty() => out.push_str("{}"),
        Value::Table(table) => {
            out.push_str("{ ");
            for (i, (name, element)) in table.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                key(out, name);
                out.push_str(" = ");
                value(out, element);
            }
            out.push_str(" }");
        }
    }
}

/// A finite float in Rust's shortest round-trip notation, which always has a decimal point
/// or an exponent and so is also a TOML float. Every NaN is written `nan`.
fn float(out: &mut String, f: f64) {
    if f.is_nan() {
        out.push_str("nan");
    } else if f.is_infinite() {
        out.push_str(if f > 0.0 { "inf" } else { "-inf" });
    } else {
        let _ = write!(out, "{f:?}");
    }
}

/// A key, bare if it can be.
pub(crate) fn key(out: &mut String, name: &str) {
    let bare = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if bare {
        out.push_str(name);
    } else {
        string(out, name);
    }
}

/// A basic string.
fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c < ' ' || c == '\u{7f}' => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
