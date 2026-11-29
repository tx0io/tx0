//! Reading what the audit needs from Rust source: where a rule is defined and what its
//! documentation says, and which examples and fixes the tests of a pack check.
//!
//! This is a scanner for the few shapes the packs use, not a Rust parser. It understands
//! string literals, raw or not, and comments, so that a quote or a call inside them does
//! not mislead it.

use std::fs;
use std::path::{Path, PathBuf};

/// Where a rule is defined.
#[derive(Debug, Default)]
pub(crate) struct Definition {
    /// The file, relative to the repository.
    pub(crate) file: String,
    /// The documentation of the rule's type, without the `///` markers.
    pub(crate) doc: String,
    /// Whether the file builds a fix, and which applicabilities it names.
    pub(crate) fixes: bool,
    pub(crate) applicabilities: Vec<&'static str>,
}

/// A call of an example helper in a test.
#[derive(Debug)]
pub(crate) struct Call {
    /// The helper, such as `example` or `project_example`.
    pub(crate) helper: String,
    /// The test file, relative to the repository.
    pub(crate) file: String,
    /// The texts of the example: one file, or the files of a project example as
    /// `(path, text)`. Empty if the example is computed rather than written out.
    pub(crate) files: Vec<(String, String)>,
}

/// The `.rs` files below `dir`, sorted.
pub(crate) fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut pending = vec![dir.to_owned()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for path in entries.filter_map(Result::ok).map(|e| e.path()) {
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// The value of the string literal that starts at `at`, and the offset after it. Knows
/// plain literals with escapes and raw literals with any number of `#`.
pub(crate) fn string_literal(src: &str, at: usize) -> Option<(String, usize)> {
    let bytes = src.as_bytes();
    let mut i = at;
    if bytes.get(i) == Some(&b'r') {
        i += 1;
        let hashes = bytes[i..].iter().take_while(|&&b| b == b'#').count();
        i += hashes;
        if bytes.get(i) != Some(&b'"') {
            return None;
        }
        let close = format!("\"{}", "#".repeat(hashes));
        let end = src[i + 1..].find(&close)? + i + 1;
        return Some((src[i + 1..end].to_owned(), end + close.len()));
    }
    if bytes.get(i) != Some(&b'"') {
        return None;
    }
    i += 1;
    let mut out = String::new();
    while i < bytes.len() {
        let c = src[i..].chars().next()?;
        match c {
            '"' => return Some((out, i + 1)),
            '\\' => {
                let next = src[i + 1..].chars().next()?;
                i += 1 + next.len_utf8();
                match next {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    '0' => out.push('\0'),
                    '\\' | '"' | '\'' => out.push(next),
                    '\n' => {
                        // A line continuation: the break and the indentation after it vanish.
                        i += src[i..].len() - src[i..].trim_start().len();
                    }
                    'x' => {
                        let value = u32::from_str_radix(src.get(i..i + 2)?, 16).ok()?;
                        out.push(char::from_u32(value)?);
                        i += 2;
                    }
                    'u' => {
                        let close = src[i..].find('}')?;
                        let value = u32::from_str_radix(&src[i + 1..i + close], 16).ok()?;
                        out.push(char::from_u32(value)?);
                        i += close + 1;
                    }
                    _ => return None,
                }
            }
            _ => {
                out.push(c);
                i += c.len_utf8();
            }
        }
    }
    None
}

/// `src` with every comment and the content of every string literal blanked out by
/// spaces, so that offsets stay the same and searches see only code.
pub(crate) fn code_only(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = bytes.to_vec();
    let mut i = 0;
    let blank = |out: &mut Vec<u8>, from: usize, to: usize| {
        for b in &mut out[from..to] {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    };
    while i < bytes.len() {
        let rest = &bytes[i..];
        let starts_literal = (rest[0] == b'"'
            || (rest[0] == b'r' && matches!(rest.get(1), Some(b'"' | b'#'))))
            && (i == 0 || !is_ident(bytes[i - 1]));
        if rest.starts_with(b"//") {
            let end = src[i..].find('\n').map_or(bytes.len(), |n| i + n);
            blank(&mut out, i, end);
            i = end;
        } else if rest.starts_with(b"/*") {
            let end = src[i + 2..].find("*/").map_or(bytes.len(), |n| i + 2 + n + 2);
            blank(&mut out, i, end);
            i = end;
        } else if rest[0] == b'\'' {
            // A character literal such as '"', or a lifetime, which has no closing quote.
            let end = if rest.get(1) == Some(&b'\\') {
                src[i + 2..].find('\'').map(|n| i + 2 + n + 1)
            } else {
                src[i + 1..].chars().next().and_then(|c| {
                    let after = i + 1 + c.len_utf8();
                    (bytes.get(after) == Some(&b'\'')).then_some(after + 1)
                })
            };
            if let Some(end) = end {
                blank(&mut out, i + 1, end - 1);
                i = end;
            } else {
                i += 1;
            }
        } else if starts_literal {
            if let Some((_, end)) = string_literal(src, i) {
                let open = src[i..].find('"').map_or(i, |n| i + n);
                blank(&mut out, open + 1, end.saturating_sub(1).max(open + 1));
                i = end;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

pub(crate) fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The definitions of the rules named in `names`, found in the source files below
/// `src`: the file whose `info*(` call is given the name as its first argument.
pub(crate) fn definitions(root: &Path, src: &Path, names: &[String]) -> Vec<Option<Definition>> {
    let mut out: Vec<Option<Definition>> = names.iter().map(|_| None).collect();
    for file in rust_files(src) {
        let Ok(text) = fs::read_to_string(&file) else { continue };
        let code = code_only(&text);
        let shown = file.strip_prefix(root).unwrap_or(&file).display().to_string().replace('\\', "/");
        for (call, _) in code.match_indices('(') {
            let callee = callee_before(&code, call);
            if !callee.contains("info") && callee != "limited" {
                continue;
            }
            let at = skip_space(&text, call + 1);
            let Some((name, _)) = string_literal(&text, at) else { continue };
            let Some(index) = names.iter().position(|n| *n == name) else { continue };
            out[index] = Some(Definition {
                file: shown.clone(),
                doc: doc_before_struct(&text, call),
                fixes: code.contains(".fix("),
                applicabilities: ["Safe", "Unsafe", "Suggestion"]
                    .into_iter()
                    .filter(|a| code.contains(&format!("Applicability::{a}")))
                    .collect(),
            });
        }
        // A macro that declares a rule, `declare! { /// docs  Type, "name", ... }` or the
        // same with `rule!`: the name is the first string literal after the type, and the
        // documentation is above it or above the type.
        let macros = code.match_indices("declare!").chain(code.match_indices("rule! {"));
        for (start, _) in macros {
            let Some(open) = code[start..].find('{').map(|n| start + n) else { continue };
            let end = closing_paren(&code, open).unwrap_or(code.len());
            let Some(quote) = code[open..end].find('"').map(|n| open + n) else { continue };
            let Some((name, _)) = string_literal(&text, quote) else { continue };
            let Some(index) = names.iter().position(|n| *n == name) else { continue };
            let line_start = text[..quote].rfind('\n').map_or(0, |n| n + 1);
            let mut doc = doc_above(&text, line_start);
            if doc.is_empty() {
                let type_line = text[..line_start.saturating_sub(1)].rfind('\n').map_or(0, |n| n + 1);
                doc = doc_above(&text, type_line);
            }
            out[index] = Some(Definition {
                file: shown.clone(),
                doc,
                fixes: code.contains(".fix("),
                applicabilities: ["Safe", "Unsafe", "Suggestion"]
                    .into_iter()
                    .filter(|a| code.contains(&format!("Applicability::{a}")))
                    .collect(),
            });
        }
    }
    out
}

/// The `///` lines directly above the line that starts at `line_start`.
fn doc_above(text: &str, line_start: usize) -> String {
    let mut doc: Vec<&str> = Vec::new();
    for line in text[..line_start].lines().rev() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("///") {
            doc.push(rest.strip_prefix(' ').unwrap_or(rest));
        } else if !line.starts_with("#[") {
            break;
        }
    }
    doc.reverse();
    doc.join("\n").trim().to_owned()
}

/// The identifier directly before the `(` at `at`.
fn callee_before(code: &str, at: usize) -> &str {
    let bytes = code.as_bytes();
    let mut start = at;
    while start > 0 && is_ident(bytes[start - 1]) {
        start -= 1;
    }
    &code[start..at]
}

fn skip_space(text: &str, at: usize) -> usize {
    at + text[at..].len() - text[at..].trim_start().len()
}

/// The `///` documentation of the last `struct` declared before `at`.
fn doc_before_struct(text: &str, at: usize) -> String {
    let before = &text[..at];
    let Some(decl) = before.rfind("struct ") else { return String::new() };
    let line_start = before[..decl].rfind('\n').map_or(0, |n| n + 1);
    let mut doc: Vec<&str> = Vec::new();
    for line in before[..line_start].lines().rev() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("///") {
            doc.push(rest.strip_prefix(' ').unwrap_or(rest));
        } else if !line.starts_with("#[") {
            break;
        }
    }
    doc.reverse();
    doc.join("\n").trim().to_owned()
}

/// The calls of the helpers in `helpers` in the test files below `dir`, by rule name.
pub(crate) fn example_calls(root: &Path, dir: &Path, helpers: &[&str]) -> Vec<(String, Call)> {
    let mut out = Vec::new();
    for file in rust_files(dir) {
        let Ok(text) = fs::read_to_string(&file) else { continue };
        let code = code_only(&text);
        let shown = file.strip_prefix(root).unwrap_or(&file).display().to_string().replace('\\', "/");
        for (call, _) in code.match_indices('(') {
            let helper = callee_before(&code, call);
            if !helpers.contains(&helper) || code[..call - helper.len()].trim_end().ends_with("fn") {
                continue;
            }
            let at = skip_space(&text, call + 1);
            let Some((name, after)) = string_literal(&text, at) else { continue };
            let after = skip_space(&text, after);
            if text.as_bytes().get(after) != Some(&b',') {
                continue;
            }
            let end = closing_paren(&code, call).unwrap_or(text.len());
            // The example is the last argument; a setup such as a path may come before it.
            let start = skip_space(&text, last_argument(&code, after, end) + 1);
            let files = example_texts(&text, &code, start, end);
            out.push((name, Call { helper: helper.to_owned(), file: shown.clone(), files }));
        }
    }
    out
}

/// The texts written out between `start` and `end`: one literal, or the `(path, text)`
/// pairs of a list.
fn example_texts(text: &str, code: &str, start: usize, end: usize) -> Vec<(String, String)> {
    if let Some((one, after)) = string_literal(text, start) {
        let rest = code[after..end].trim();
        return if rest.is_empty() || rest == "," { vec![(String::new(), one)] } else { Vec::new() };
    }
    if !code[start..end].trim_start().starts_with("&[") {
        return Vec::new();
    }
    let mut literals = Vec::new();
    let mut i = start;
    while i < end {
        let starts =
            (text.as_bytes()[i] == b'"' || text[i..].starts_with("r#") || text[i..].starts_with("r\""))
                && !is_ident(text.as_bytes()[i.saturating_sub(1)]);
        if starts && let Some((value, after)) = string_literal(text, i) {
            literals.push(value);
            i = after;
        } else {
            i += 1;
        }
    }
    if literals.len() % 2 != 0 {
        return Vec::new();
    }
    literals.chunks(2).map(|pair| (pair[0].clone(), pair[1].clone())).collect()
}

/// The offset of the last comma between `from` and `end` that separates arguments of the
/// call, leaving out a trailing comma, in code without literals.
fn last_argument(code: &str, from: usize, end: usize) -> usize {
    let mut depth = 0usize;
    let mut last = from;
    for (i, b) in code.bytes().enumerate().take(end).skip(from) {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 && !code[i + 1..end].trim().is_empty() => last = i,
            _ => {}
        }
    }
    last
}

/// The offset of the `)` that closes the `(` at `open`, in code without literals.
fn closing_paren(code: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, b) in code.bytes().enumerate().skip(open) {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The rules whose fixes the tests below `dir` apply, with the applicabilities those
/// tests name: the first string literal of each call of a helper in `helpers`.
pub(crate) fn fix_calls(dir: &Path, helpers: &[&str]) -> Vec<(String, Vec<&'static str>)> {
    let mut out = Vec::new();
    for file in rust_files(dir) {
        let Ok(text) = fs::read_to_string(&file) else { continue };
        let code = code_only(&text);
        for (call, _) in code.match_indices('(') {
            let helper = callee_before(&code, call);
            if !helpers.contains(&helper) || code[..call - helper.len()].trim_end().ends_with("fn") {
                continue;
            }
            let end = closing_paren(&code, call).unwrap_or(text.len());
            let Some(quote) = code[call..end].find('"').map(|n| call + n) else { continue };
            let Some((name, _)) = string_literal(&text, quote) else { continue };
            // The assertions on the outcome are part of the call or follow it in the test.
            let test_end = code[end..].find("\n#[test]").map_or(code.len(), |n| end + n);
            let test_start = code[..call].rfind("\n#[test]").unwrap_or(0);
            let named = ["Safe", "Unsafe", "Suggestion"]
                .into_iter()
                .filter(|a| {
                    let rest = &code[test_start..test_end];
                    rest.match_indices(*a).any(|(i, _)| {
                        let before = rest.as_bytes().get(i.wrapping_sub(1)).copied();
                        let after = rest.as_bytes().get(i + a.len()).copied();
                        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
                    })
                })
                .collect();
            out.push((name, named));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{code_only, example_texts, string_literal};

    #[test]
    fn literals_are_read_with_their_escapes() {
        assert_eq!(string_literal(r#""a\"b\n""#, 0), Some(("a\"b\n".into(), 8)));
        assert_eq!(string_literal("r#\"a \"q\" b\"#;", 0), Some(("a \"q\" b".into(), 12)));
        assert_eq!(string_literal("r\"x\"", 0), Some(("x".into(), 4)));
        assert_eq!(string_literal("\"a\\\n    b\"", 0).map(|l| l.0), Some("ab".into()));
        assert_eq!(string_literal("\"\\u{e9}\\x41\"", 0).map(|l| l.0), Some("éA".into()));
        assert_eq!(string_literal("x", 0), None);
        assert_eq!(string_literal("\"open", 0), None);
    }

    #[test]
    fn comments_and_literals_are_blanked() {
        let src = "f(\"(\") // g(\n/* h( */ i('(') 'a";
        let code = code_only(src);
        assert_eq!(code.len(), src.len());
        assert_eq!(code.matches('(').count(), 2, "{code}");
    }

    #[test]
    fn example_texts_are_one_literal_or_a_list_of_pairs() {
        let one = "r#\"x\"#)";
        assert_eq!(example_texts(one, &code_only(one), 0, one.len() - 1), [(String::new(), "x".to_owned())]);
        let list = "&[(\"a.ts\", \"x\"), (\"b.ts\", r#\"y\"#)])";
        let pairs = example_texts(list, &code_only(list), 0, list.len() - 1);
        assert_eq!(pairs, [("a.ts".to_owned(), "x".to_owned()), ("b.ts".to_owned(), "y".to_owned())]);
        let computed = "&format!(\"{}\", x))";
        assert!(example_texts(computed, &code_only(computed), 0, computed.len() - 1).is_empty());
    }
}
