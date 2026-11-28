//! `cargo xtask triggers [--write]`: proposes the [`Triggers`] of rules from their source.
//!
//! A rule may say what has to be in a file for it to find anything there, so that it is not
//! run on other files. For most rules that can be read off the start of `check`: the kinds
//! of the nodes it walks, the substrings or imports it returns early without, the names of
//! the calls it looks up. This task reads the `check` of every rule that states no triggers
//! yet, and proposes triggers only where its whole body is understood:
//!
//! - `let` statements that do not report, and `if ... { return; }`, anywhere before the
//!   first loop;
//! - `for ... in` loops over `cx.nodes_of(KIND)`, over the pack helpers that look up nodes
//!   of known kinds (`nodes_of_kinds`, `calls_named`, `news_of`, `calls::named`), or over a
//!   list that starts empty and is filled only by those loops, and calls on such a list.
//!
//! The kinds and names of the loops are triggers when every loop has some; the substrings
//! and imports of an early return are triggers when its condition requires them. Anything
//! else leaves the rule alone. With `--write` the proposals are written into the rule files;
//! the findings on real trees must then stay the same, which `cargo xtask bench check`
//! shows.
//!
//! [`Triggers`]: tx0_rule::Triggers

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) fn run(root: &Path, args: &[String]) -> Vec<String> {
    let write = args.iter().any(|a| a == "--write");
    let mut dirs: Vec<PathBuf> = args.iter().filter(|a| !a.starts_with("--")).map(|a| root.join(a)).collect();
    if dirs.is_empty() {
        let Ok(entries) = fs::read_dir(root.join("crates")) else {
            return vec!["no crates directory".into()];
        };
        dirs = entries
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("rules-"))
            .map(|e| e.path().join("src"))
            .collect();
        dirs.sort();
    }
    let mut problems = Vec::new();
    let (mut rules, mut proposed) = (0, 0);
    for dir in dirs {
        let mut files = Vec::new();
        collect(&dir, &mut files);
        files.sort();
        for file in files {
            let Ok(source) = fs::read_to_string(&file) else { continue };
            let found = propose(&source, helpers(&file));
            rules += found.rules;
            proposed += found.edits.len();
            let shown = file.strip_prefix(root).unwrap_or(&file).display().to_string();
            for edit in &found.edits {
                println!("{shown}: {} {}", edit.rule, edit.triggers);
            }
            if write && !found.edits.is_empty() {
                let updated = apply(&source, &found.edits);
                if let Err(error) = fs::write(&file, updated) {
                    problems.push(format!("{shown}: {error}"));
                }
            }
        }
    }
    println!("{proposed} of {rules} rules without triggers get a proposal");
    problems
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The proposals for one file.
#[derive(Debug, Default)]
struct Found {
    /// The rules in the file that state no triggers yet.
    rules: usize,
    edits: Vec<Edit>,
}

#[derive(Debug, PartialEq)]
struct Edit {
    rule: String,
    /// Where the `triggers` method goes: after the `info` method of the `impl`.
    at: usize,
    triggers: String,
}

fn propose(source: &str, helpers: Helpers) -> Found {
    let masked = mask(source);
    let mut found = Found::default();
    let mut from = 0;
    while let Some(start) = masked[from..].find("impl Rule for ").map(|i| i + from) {
        from = start + 1;
        let Some(open) = masked[start..].find('{').map(|i| i + start) else { break };
        let Some(close) = matching(&masked, open) else { break };
        let rule = masked[start + "impl Rule for ".len()..open].trim().to_owned();
        let block = &masked[open..=close];
        if block.contains("fn triggers(") {
            continue;
        }
        found.rules += 1;
        let Some(check) = block.find("fn check(&self, cx: &mut Context<'_>)").map(|i| i + open) else {
            continue;
        };
        let Some(body_open) = masked[check..].find('{').map(|i| i + check) else { continue };
        let Some(body_close) = matching(&masked, body_open) else { continue };
        let Some(info_end) = method_end(&masked, open, close, "fn info(&self)") else { continue };
        let triggers = analyze(source, &masked, body_open + 1, body_close, helpers);
        if let Some(triggers) = triggers.render() {
            found.edits.push(Edit { rule, at: info_end, triggers });
        }
    }
    found
}

/// The offset just after the method of the `impl` between `open` and `close` that starts
/// with `signature`.
fn method_end(masked: &str, open: usize, close: usize, signature: &str) -> Option<usize> {
    let start = masked[open..close].find(signature)? + open;
    let body = masked[start..].find('{')? + start;
    Some(matching(masked, body)? + 1)
}

/// What a body requires of a file, as far as it is understood.
#[derive(Debug, Default)]
struct Requirement {
    kinds: Vec<String>,
    tokens: Vec<String>,
    text: Vec<String>,
    imports: Vec<String>,
}

impl Requirement {
    fn render(&self) -> Option<String> {
        if self.kinds.is_empty() && self.tokens.is_empty() && self.text.is_empty() && self.imports.is_empty()
        {
            return None;
        }
        let list = |items: &[String], quote: bool| {
            let items: Vec<String> =
                items.iter().map(|i| if quote { format!("{i:?}") } else { i.clone() }).collect();
            format!("&[{}]", items.join(", "))
        };
        let mut out = if self.kinds.is_empty() {
            "Triggers::ALWAYS".to_owned()
        } else {
            format!("Triggers::nodes({})", list(&self.kinds, false))
        };
        if !self.tokens.is_empty() {
            let _ = write!(out, ".tokens({})", list(&self.tokens, true));
        }
        if !self.text.is_empty() {
            let _ = write!(out, ".text({})", list(&self.text, true));
        }
        if !self.imports.is_empty() {
            let _ = write!(out, ".imports({})", list(&self.imports, true));
        }
        Some(out)
    }
}

/// One loop of a body: what has to be in a file for it to visit anything. Empty lists mean
/// that the loop says nothing of that kind of condition.
struct Loop {
    kinds: Vec<String>,
    tokens: Vec<String>,
}

fn analyze(source: &str, masked: &str, start: usize, end: usize, helpers: Helpers) -> Requirement {
    let mut requirement = Requirement::default();
    let mut loops: Vec<Loop> = Vec::new();
    let mut lists: BTreeSet<String> = BTreeSet::new();
    let mut text_names: BTreeSet<String> = BTreeSet::new();
    let mut understood = true;
    for (s, e) in statements(masked, start, end) {
        let m = squash(&masked[s..e]);
        let original = &source[s..e];
        if let Some(rest) = m.strip_prefix("let ") {
            if m.contains("report") || m.contains("emit(") {
                understood = false;
                break;
            }
            let name = rest.trim_start_matches("mut ").split([' ', ':', '=']).next().unwrap_or("").to_owned();
            if m.ends_with("= Vec::new();") {
                if loops.is_empty() {
                    lists.insert(name);
                }
            } else if m.ends_with("= cx.text();") {
                text_names.insert(name);
            }
            continue;
        }
        if m.starts_with("if ")
            && (m.ends_with("{ return; }") || m.ends_with("{ return }"))
            && !m.contains(" else ")
        {
            if loops.is_empty() {
                let condition =
                    &original[original.find("if ").map_or(0, |i| i + 3)..original.rfind('{').unwrap_or(0)];
                early_out(condition, &text_names, &mut requirement);
            }
            continue;
        }
        if let Some(over) = m.strip_prefix("for ").and_then(|r| r.split_once(" in ")).map(|(_, over)| over) {
            if let Some(found) =
                walked(over, &original[original.find(" in ").map_or(0, |i| i + 4)..], helpers)
            {
                loops.push(found);
                continue;
            }
            if lists.iter().any(|l| over_list(over, l)) {
                continue;
            }
            understood = false;
            break;
        }
        if lists
            .iter()
            .any(|l| m.strip_prefix(&format!("{l}.")).is_some_and(keeps_or_drops) && m.ends_with(';'))
        {
            continue;
        }
        understood = false;
        break;
    }
    if understood && !loops.is_empty() {
        if loops.iter().all(|l| !l.kinds.is_empty()) {
            requirement.kinds = union(loops.iter().map(|l| &l.kinds));
        }
        if loops.iter().all(|l| !l.tokens.is_empty()) {
            requirement.tokens = union(loops.iter().map(|l| &l.tokens));
        }
    }
    requirement
}

/// Whether a method call on a list, the text after `list.`, only reorders or removes what
/// the loops put in it, so that the list stays empty when they visit nothing.
fn keeps_or_drops(call: &str) -> bool {
    [
        "sort",
        "sort_by",
        "sort_by_key",
        "sort_unstable",
        "sort_unstable_by",
        "sort_unstable_by_key",
        "dedup",
        "dedup_by",
        "dedup_by_key",
        "retain",
        "truncate",
        "reverse",
    ]
    .iter()
    .any(|m| call.strip_prefix(m).is_some_and(|rest| rest.starts_with('(')))
}

fn union<'a>(lists: impl Iterator<Item = &'a Vec<String>>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in lists.flatten() {
        if !out.contains(item) {
            out.push(item.clone());
        }
    }
    out
}

fn over_list(over: &str, list: &str) -> bool {
    let over = over.trim_start_matches('&');
    over.starts_with(&format!("{list} {{"))
        || over.starts_with(&format!("{list}.into_iter()"))
        || over.starts_with(&format!("{list}.iter()"))
        || over.starts_with(&format!("{list}.drain("))
}

/// The nodes a loop walks, from the masked text after `in` and the same original text.
fn walked(over: &str, original: &str, helpers: Helpers) -> Option<Loop> {
    let constant = |s: &str| {
        let s = s.trim();
        let last = s.rsplit("::").next().unwrap_or("");
        (!last.is_empty()
            && last.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':'))
        .then(|| s.to_owned())
    };
    let argument = |prefix: &str| -> Option<&str> {
        let rest = over.strip_prefix(prefix)?;
        Some(&rest[..rest.find(')')?])
    };
    let strings = |prefix: &str| -> Option<Vec<String>> {
        let rest = original.trim_start().strip_prefix(prefix)?;
        let list = rest.strip_prefix("cx, &[")?;
        let list = &list[..list.find(']')?];
        list.split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                let s = s.strip_prefix('b').unwrap_or(s);
                s.strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .filter(|s| !s.contains('\\'))
                    .map(str::to_owned)
            })
            .collect()
    };
    let kinds_list = |prefix: &str| -> Option<Vec<String>> {
        let rest = over.strip_prefix(prefix)?.strip_prefix("cx, &[")?;
        rest[..rest.find(']')?].split(',').filter(|s| !s.trim().is_empty()).map(constant).collect()
    };
    if let Some(kind) = argument("cx.nodes_of(") {
        return Some(Loop { kinds: vec![constant(kind)?], tokens: Vec::new() });
    }
    for helper in ["crate::syntax::nodes_of_kinds(", "syntax::nodes_of_kinds(", "nodes_of_kinds("] {
        if over.starts_with(helper) {
            return Some(Loop { kinds: kinds_list(helper)?, tokens: Vec::new() });
        }
    }
    for &(helper, kinds) in helpers {
        if over.starts_with(helper) {
            let tokens = strings(helper).unwrap_or_default();
            let kinds = kinds.iter().map(|&k| k.to_owned()).collect();
            return Some(Loop { kinds, tokens });
        }
    }
    None
}

/// The helpers of a pack that look up calls by the text of one name token, with the node
/// kinds they return: `(start of the loop expression, kinds)`. Each visits only nodes of
/// those kinds whose name token has one of the given texts, so a file without such a node
/// or such a token gives the loop nothing to visit.
type Helpers = &'static [(&'static str, &'static [&'static str])];

/// The [`Helpers`] of the pack a rule file belongs to.
fn helpers(file: &Path) -> Helpers {
    let pack = file
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .find_map(|c| c.strip_prefix("rules-"))
        .unwrap_or("");
    match pack {
        "java" => {
            &[("calls_named(", &["tx0_java::kind::METHOD_CALL"]), ("news_of(", &["tx0_java::kind::NEW_EXPR"])]
        }
        "ts" => &[("calls::named(", &["tx0_ts::kind::CALL_EXPR", "tx0_ts::kind::NEW_EXPR"])],
        "c" => &[("Calls::named(", &["tx0_c::kind::CALL_EXPR"])],
        _ => &[],
    }
}

/// The substrings and imports that the condition of an early return requires, added to
/// `requirement`. A condition `a || b` returns when either holds, so the file must fail
/// both: each `!contains` among them is required. A condition `!a && !b` returns when
/// neither is there, so one of them is required.
fn early_out(condition: &str, text_names: &BTreeSet<String>, requirement: &mut Requirement) {
    for disjunct in split_top(condition, "||") {
        let conjuncts = split_top(disjunct, "&&");
        let mut text = Vec::new();
        let mut imports = Vec::new();
        for conjunct in &conjuncts {
            if let Some(needle) = contained(conjunct, text_names) {
                text.push(needle);
            } else if let Some(path) = imported(conjunct) {
                imports.push(path);
            }
        }
        if !text.is_empty() && text.len() == conjuncts.len() && requirement.text.is_empty() {
            requirement.text = text;
        } else if !imports.is_empty() && imports.len() == conjuncts.len() && requirement.imports.is_empty() {
            requirement.imports = imports;
        }
    }
}

/// The needle of `!cx.text().contains("...")` or `!text.contains("...")`.
fn contained(condition: &str, text_names: &BTreeSet<String>) -> Option<String> {
    let c = condition.trim().strip_prefix('!')?;
    let (receiver, rest) = c.split_once(".contains(")?;
    if receiver != "cx.text()" && !text_names.contains(receiver) {
        return None;
    }
    let literal = rest.strip_suffix(')')?;
    literal_text(literal)
}

/// The path of `!scope::imports(tree, b"...")` or `!scope::imports(cx.tree(), b"...")`.
fn imported(condition: &str) -> Option<String> {
    let c = condition.trim().strip_prefix('!')?;
    let rest = c.strip_prefix("scope::imports(").or_else(|| c.strip_prefix("imports("))?;
    let (tree, literal) = rest.strip_suffix(')')?.split_once(", ")?;
    if tree != "tree" && tree != "cx.tree()" {
        return None;
    }
    literal_text(literal.strip_prefix('b')?)
}

/// The text of a plain string or character literal without escapes.
fn literal_text(literal: &str) -> Option<String> {
    let inner = literal
        .strip_prefix('"')
        .and_then(|l| l.strip_suffix('"'))
        .or_else(|| literal.strip_prefix('\'').and_then(|l| l.strip_suffix('\'')))?;
    (!inner.is_empty() && !inner.contains(['\\', '"'])).then(|| inner.to_owned())
}

/// `text` split at `separator` outside parentheses and brackets.
fn split_top<'a>(text: &'a str, separator: &str) -> Vec<&'a str> {
    let masked = mask(text);
    let bytes = masked.as_bytes();
    let mut parts = Vec::new();
    let (mut depth, mut start, mut i) = (0i32, 0, 0);
    while i < bytes.len() {
        match bytes[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            _ if depth == 0 && masked[i..].starts_with(separator) => {
                parts.push(text[start..i].trim());
                i += separator.len();
                start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    parts.push(text[start..].trim());
    parts
}

/// The top-level statements between `start` and `end`, as ranges.
fn statements(masked: &str, start: usize, end: usize) -> Vec<(usize, usize)> {
    let bytes = masked.as_bytes();
    let mut out = Vec::new();
    let mut i = start;
    while i < end {
        while i < end && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= end {
            break;
        }
        let s = i;
        let block = ["for ", "if ", "while ", "loop ", "match "].iter().any(|k| masked[s..].starts_with(k));
        let mut depth = 0i32;
        while i < end {
            match bytes[i] {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' => depth -= 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 && block {
                        let next = masked[i + 1..end].trim_start();
                        if !next.starts_with("else") {
                            i += 1;
                            break;
                        }
                    }
                }
                b';' if depth == 0 => {
                    i += 1;
                    break;
                }
                _ => {}
            }
            i += 1;
        }
        out.push((s, i.min(end)));
    }
    out
}

/// The text with whitespace runs made single spaces.
fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The offset of the brace that closes the one at `open`.
fn matching(masked: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (i, b) in masked.bytes().enumerate().skip(open) {
        match b {
            b'{' => depth += 1,
            b'}' => {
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

/// The source with the insides of comments, strings and character literals made spaces,
/// keeping every offset, so that braces and keywords in them are not taken for code.
fn mask(source: &str) -> String {
    let bytes = source.as_bytes();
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
        if rest.starts_with(b"//") {
            let end = rest.iter().position(|&b| b == b'\n').map_or(bytes.len(), |p| i + p);
            blank(&mut out, i, end);
            i = end;
        } else if rest.starts_with(b"/*") {
            let end = source[i + 2..].find("*/").map_or(bytes.len(), |p| i + 2 + p + 2);
            blank(&mut out, i, end);
            i = end;
        } else if (rest.starts_with(b"r#") || rest.starts_with(b"r\"") || rest.starts_with(b"br"))
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_')
        {
            let skip = usize::from(rest[0] == b'b');
            let hashes = rest[skip + 1..].iter().take_while(|&&b| b == b'#').count();
            if rest.get(skip + 1 + hashes) != Some(&b'"') {
                i += 1;
                continue;
            }
            let open = i + skip + 1 + hashes + 1;
            let closing = format!("\"{}", "#".repeat(hashes));
            let end = source[open..].find(&closing).map_or(bytes.len(), |p| open + p);
            blank(&mut out, open, end);
            i = end + closing.len();
        } else if rest[0] == b'"' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != b'"' {
                j += if bytes[j] == b'\\' { 2 } else { 1 };
            }
            blank(&mut out, i + 1, j.min(bytes.len()));
            i = j + 1;
        } else if rest[0] == b'\'' {
            // A character literal, or a lifetime, which has no closing quote.
            let len = if rest.get(1) == Some(&b'\\') {
                rest[2..].iter().position(|&b| b == b'\'').map(|p| p + 3)
            } else {
                source[i + 1..]
                    .chars()
                    .next()
                    .map(char::len_utf8)
                    .filter(|&n| rest.get(1 + n) == Some(&b'\''))
                    .map(|n| n + 2)
            };
            match len {
                Some(len) => {
                    blank(&mut out, i + 1, i + len - 1);
                    i += len;
                }
                None => i += 1,
            }
        } else {
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

/// The source with the `triggers` methods inserted and `Triggers` imported.
fn apply(source: &str, edits: &[Edit]) -> String {
    let mut out = source.to_owned();
    for edit in edits.iter().rev() {
        let method = format!("\n\n    fn triggers(&self) -> Triggers {{\n        {}\n    }}", edit.triggers);
        out.insert_str(edit.at, &method);
    }
    import_triggers(&out)
}

/// Adds `Triggers` to the `use tx0_rule::...` of a file, or a `use` of its own.
fn import_triggers(source: &str) -> String {
    let masked = mask(source);
    if let Some(start) = masked.find("use tx0_rule::{") {
        let open = start + "use tx0_rule::{".len();
        let close = masked[open..].find('}').map_or(open, |p| open + p);
        let mut names: Vec<String> =
            source[open..close].split(',').map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()).collect();
        if names.iter().any(|n| n == "Triggers") {
            return source.to_owned();
        }
        names.push("Triggers".to_owned());
        names.sort_by_key(|a| rust_order(a));
        return format!("{}{}{}", &source[..open], names.join(", "), &source[close..]);
    }
    if let Some(start) = masked.find("use tx0_rule::") {
        let end = masked[start..].find(';').map_or(start, |p| start + p);
        let name = source[start + "use tx0_rule::".len()..end].trim();
        let mut names = [name.to_owned(), "Triggers".to_owned()];
        names.sort_by_key(|a| rust_order(a));
        return format!("{}use tx0_rule::{{{}}}{}", &source[..start], names.join(", "), &source[end..]);
    }
    let at = masked.find("\nuse ").map_or(0, |p| p + 1);
    format!("{}use tx0_rule::Triggers;\n{}", &source[..at], &source[at..])
}

/// The order rustfmt keeps names of a `use` in: modules (`self`, lower case) before types
/// (upper case), each in plain order.
fn rust_order(name: &str) -> (u8, String) {
    let class = match name.chars().next() {
        Some(c) if name == "self" => u8::from(c == 'x'),
        Some(c) if c.is_ascii_lowercase() => 1,
        Some(c) if c.is_ascii_uppercase() && name.chars().all(|c| c.is_ascii_uppercase() || c == '_') => 3,
        _ => 2,
    };
    (class, name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::{Helpers, apply, helpers, propose};

    const JAVA: Helpers =
        &[("calls_named(", &["tx0_java::kind::METHOD_CALL"]), ("news_of(", &["tx0_java::kind::NEW_EXPR"])];

    #[test]
    fn helpers_belong_to_their_pack() {
        use std::path::Path;
        assert_eq!(helpers(Path::new("crates/rules-java/src/rules/x.rs")), JAVA);
        assert!(helpers(Path::new("crates/rules-python/src/rules/x.rs")).is_empty());
        let c = helpers(Path::new("crates/rules-c/src/rules/x.rs"));
        let rule = RULE.replace("cx.nodes_of(CALL_EXPR)", "Calls::named(cx, &[b\"malloc\", b\"free\"])");
        assert_eq!(
            propose(&rule, c).edits[0].triggers,
            r#"Triggers::nodes(&[tx0_c::kind::CALL_EXPR, kind::EXPR_STMT]).text(&["malloc"])"#
        );
        let rule = rule.replace("for stmt in cx.nodes_of(kind::EXPR_STMT).filter(|s| s.kind() != X) {\n            found.push(stmt);\n        }\n", "");
        assert_eq!(
            propose(&rule, c).edits[0].triggers,
            r#"Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["malloc", "free"]).text(&["malloc"])"#
        );
    }

    const RULE: &str = r#"use tx0_rule::{Context, Rule};

impl Rule for Example {
    fn info(&self) -> &RuleInfo {
        &self.info
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("malloc") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            // A brace in a comment: {
            if call.text() == b"}" {
                found.push(call);
            }
        }
        for stmt in cx.nodes_of(kind::EXPR_STMT).filter(|s| s.kind() != X) {
            found.push(stmt);
        }
        found.sort();
        for node in found {
            cx.report(node, "a message with a brace }").emit();
        }
    }
}
"#;

    #[test]
    fn a_rule_of_loops_over_kinds_gets_their_kinds_and_its_early_return() {
        let found = propose(RULE, JAVA);
        assert_eq!(found.rules, 1);
        assert_eq!(found.edits.len(), 1);
        assert_eq!(
            found.edits[0].triggers,
            r#"Triggers::nodes(&[CALL_EXPR, kind::EXPR_STMT]).text(&["malloc"])"#
        );
        let written = apply(RULE, &found.edits);
        assert!(written.starts_with("use tx0_rule::{Context, Rule, Triggers};"));
        assert!(written.contains("    }\n\n    fn triggers(&self) -> Triggers {\n        Triggers::nodes("));
        assert_eq!(propose(&written, JAVA).rules, 0);
    }

    #[test]
    fn a_rule_that_reports_outside_its_loops_gets_no_kinds() {
        let rule = RULE.replace("found.sort();", "cx.report(cx.tree().root(), \"x\").emit();");
        let found = propose(&rule, JAVA);
        assert_eq!(found.edits[0].triggers, r#"Triggers::ALWAYS.text(&["malloc"])"#);
    }

    #[test]
    fn early_returns_after_a_loop_and_unknown_helpers_say_nothing() {
        let rule = RULE
            .replace("if !cx.text().contains(\"malloc\") {\n            return;\n        }\n", "")
            .replace("found.sort();", "if !cx.text().contains(\"x\") { return; }\n        helper(cx);");
        assert!(propose(&rule, JAVA).edits.is_empty());
    }

    #[test]
    fn conditions_give_what_they_require() {
        let rule = RULE.replace(
            "!cx.text().contains(\"malloc\")",
            "!scope::imports(tree, b\"os\") && !scope::imports(cx.tree(), b\"io/fs\")",
        );
        assert!(propose(&rule, JAVA).edits[0].triggers.ends_with(r#".imports(&["os", "io/fs"])"#));
        let rule =
            RULE.replace("!cx.text().contains(\"malloc\")", "is_stub(cx.path()) || !cx.text().contains('<')");
        assert!(propose(&rule, JAVA).edits[0].triggers.ends_with(r#".text(&["<"])"#));
        let rule =
            RULE.replace("!cx.text().contains(\"malloc\")", "is_stub(cx.path()) && !cx.text().contains('<')");
        assert!(!propose(&rule, JAVA).edits[0].triggers.contains(".text("));
    }

    #[test]
    fn a_list_filled_outside_the_loops_gives_no_kinds() {
        let rule = RULE.replace("found.sort();", "found.extend(cx.nodes_of(kind::BLOCK));");
        assert_eq!(propose(&rule, JAVA).edits[0].triggers, r#"Triggers::ALWAYS.text(&["malloc"])"#);
        let rule = RULE.replace("found.sort();", "found.retain(|n| n.kind() != X);\n        found.dedup();");
        assert!(propose(&rule, JAVA).edits[0].triggers.starts_with("Triggers::nodes("));
    }

    #[test]
    fn named_calls_give_their_names() {
        let rule = RULE.replace("cx.nodes_of(CALL_EXPR)", "calls_named(cx, &[\"getInstance\", \"of\"])");
        assert_eq!(
            propose(&rule, JAVA).edits[0].triggers,
            r#"Triggers::nodes(&[tx0_java::kind::METHOD_CALL, kind::EXPR_STMT]).text(&["malloc"])"#
        );
        let rule = rule.replace("cx.nodes_of(kind::EXPR_STMT)", "news_of(cx, &[\"Random\"])");
        assert_eq!(
            propose(&rule, JAVA).edits[0].triggers,
            r#"Triggers::nodes(&[tx0_java::kind::METHOD_CALL, tx0_java::kind::NEW_EXPR]).tokens(&["getInstance", "of", "Random"]).text(&["malloc"])"#
        );
    }
}
