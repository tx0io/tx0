//! The parts of a URL that code builds by concatenation or interpolation, and which of
//! them decide where the URL leads.

#![allow(clippy::wildcard_imports)]

use tx0_php::kind::*;
use tx0_syntax::{Element, SyntaxNode};

use crate::syntax::{FUNCTIONS, string_value, unparen, variable_name};

/// A part of a URL: text the code writes, or a value it puts in.
pub(crate) enum Part<'a> {
    Text(Vec<u8>),
    Value(SyntaxNode<'a>),
}

/// The part of a URL that decides its host, for a request the server makes: the first
/// part, or the one after a literal scheme such as `'https://'`. `None` when the code
/// writes the host, as in `"https://api.example.com/items/$id"` or
/// `config('x') . '/items/' . $id`, where input only reaches the path.
pub(crate) fn deciding_host(url: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    for part in parts(url) {
        match part {
            Part::Text(text) => {
                let host_written =
                    text.windows(3).position(|w| w == b"://").is_none_or(|i| text[i + 3..].contains(&b'/'));
                if host_written {
                    return None;
                }
            }
            Part::Value(node) => return Some(node),
        }
    }
    None
}

/// The part of a redirect target that decides where the browser goes, after `prefix`
/// (such as `Location:`) is taken off the start. `None` when the code writes a path on
/// the same site, as `'/profile/' . $id`, or puts input only into the query, as
/// `'?page=' . $p` or `'/search?q=' . $q`, a host, as
/// `'https://example.com/' . $p`, or a scheme other than `http` and `https`, as an app
/// link `'myapp://open/' . $id`. A lone `'/'` in front of input is not enough: `/` and
/// `//evil.example` make a link to another site.
pub(crate) fn deciding_target<'a>(url: SyntaxNode<'a>, prefix: &[u8]) -> Option<SyntaxNode<'a>> {
    deciding_target_at(url, prefix, 3)
}

fn deciding_target_at<'a>(url: SyntaxNode<'a>, prefix: &[u8], depth: u32) -> Option<SyntaxNode<'a>> {
    let mut first = true;
    let mut written: Vec<u8> = Vec::new();
    for part in parts(url) {
        match part {
            Part::Text(mut text) => {
                if first {
                    let start = text.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(text.len());
                    text.drain(..start);
                    if text.len() >= prefix.len() && text[..prefix.len()].eq_ignore_ascii_case(prefix) {
                        text.drain(..prefix.len());
                        let start = text.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(text.len());
                        text.drain(..start);
                    }
                }
                first = false;
                written.extend_from_slice(&text);
                if fixed_target(&written) {
                    return None;
                }
            }
            Part::Value(node) => {
                // `$url = 'myapp://open/' . $id; redirect()->away($url);`
                if written.is_empty()
                    && depth > 0
                    && let Some(value) = assigned(node)
                {
                    return deciding_target_at(value, prefix, depth - 1);
                }
                return Some(node);
            }
        }
    }
    None
}

/// The value of the last plain assignment to a variable before `use_`, in the same
/// function, when it is the only assignment to it there.
fn assigned(use_: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let name = variable_name(use_)?;
    let scope = use_.ancestors().find(|a| FUNCTIONS.contains(&a.kind()))?;
    let mut found = None;
    for node in scope.descendants().filter(|d| d.kind() == ASSIGN_EXPR) {
        let target = node.first_child()?;
        if variable_name(target) != Some(name) {
            continue;
        }
        let plain = node.child_tokens().next().is_some_and(|t| t.kind() == EQ);
        if found.is_some() || !plain || node.text_range().end > use_.text_range().start {
            return None;
        }
        found = node.children().nth(1);
    }
    found
}

/// Whether the start of a redirect target, as written, fixes the site it goes to.
fn fixed_target(written: &[u8]) -> bool {
    if let Some(i) = written.windows(3).position(|w| w == b"://") {
        let scheme = written[..i].to_ascii_lowercase();
        return (scheme != b"http" && scheme != b"https") || written[i + 3..].contains(&b'/');
    }
    if written.contains(&b'?') || written.contains(&b'#') {
        return true;
    }
    match written {
        [b'/', second, ..] => *second != b'/' && *second != b'\\',
        _ => false,
    }
}

/// The parts of a URL in text order, without recursion, since a long chain of `.` is a
/// deep tree.
pub(crate) fn parts(url: SyntaxNode<'_>) -> Vec<Part<'_>> {
    let mut out = Vec::new();
    let mut stack = vec![url];
    while let Some(node) = stack.pop() {
        let node = unparen(node);
        match node.kind() {
            BINARY_EXPR if node.child_tokens().next().is_some_and(|t| t.kind() == DOT) => {
                let children: Vec<_> = node.children().collect();
                stack.extend(children.into_iter().rev());
            }
            INTERPOLATED_STRING | HEREDOC => {
                for element in node.elements() {
                    match element {
                        Element::Token(t) if t.kind() == STRING_FRAGMENT => {
                            out.push(Part::Text(t.text().to_vec()));
                        }
                        Element::Node(n) => {
                            let inner = if n.kind() == INTERPOLATION { n.first_child() } else { Some(n) };
                            out.extend(inner.map(Part::Value));
                        }
                        Element::Token(_) => {}
                    }
                }
            }
            LITERAL => out.push(Part::Text(string_value(node).unwrap_or_default().into_bytes())),
            _ => out.push(Part::Value(node)),
        }
    }
    out
}
