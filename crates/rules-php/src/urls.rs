//! The parts of a URL that code builds by concatenation or interpolation, and which of
//! them decide where the URL leads.

#![allow(clippy::wildcard_imports)]

use tx0_php::kind::*;
use tx0_syntax::{Element, SyntaxNode};

use crate::syntax::{string_value, unparen};

/// A part of a URL: text the code writes, or a value it puts in.
pub(crate) enum Part<'a> {
    Text(Vec<u8>),
    Value(SyntaxNode<'a>),
}

/// The part of a URL that decides its host, for a request the server makes: the input
/// among the first parts, or after a literal scheme such as `'https://'`. `None` when the
/// code writes the host, as in `"https://api.example.com/items/$id"`, or puts a path,
/// query or fragment after a value of its own, as `config('x') . '/items/' . $id`, where
/// input only reaches the path. A value of the code followed right away by input, as
/// `$base . $input`, does not fix the host: without a `/` at its end, `@evil.example`
/// changes it.
pub(crate) fn deciding_host<'a>(
    url: SyntaxNode<'a>,
    is_input: &dyn Fn(SyntaxNode<'a>) -> bool,
) -> Option<SyntaxNode<'a>> {
    deciding(url, b"", is_input, fixed_host, 0)
}

/// The part of a redirect target that decides where the browser goes, after `prefix`
/// (such as `Location:`) is taken off the start. `None` when the code writes a path on
/// the same site, as `'/profile/' . $id`, or puts input only into the query, as
/// `'?page=' . $p` or `'/search?q=' . $q`, a host, as
/// `'https://example.com/' . $p`, or a scheme other than `http` and `https`, as an app
/// link `'myapp://open/' . $id`, also after a value of its own, as
/// `route('home') . '/' . $id`. A lone `'/'` in front of input is not enough: `/` and
/// `//evil.example` make a link to another site, and neither is a value of the code right
/// before input, as `route('index') . $from`, where `@evil.example` changes the host.
pub(crate) fn deciding_target<'a>(
    url: SyntaxNode<'a>,
    prefix: &[u8],
    is_input: &dyn Fn(SyntaxNode<'a>) -> bool,
) -> Option<SyntaxNode<'a>> {
    deciding(url, prefix, is_input, fixed_target, 3)
}

fn deciding<'a>(
    url: SyntaxNode<'a>,
    prefix: &[u8],
    is_input: &dyn Fn(SyntaxNode<'a>) -> bool,
    fixed: fn(&[u8]) -> bool,
    depth: u32,
) -> Option<SyntaxNode<'a>> {
    let mut first = true;
    let mut written: Vec<u8> = Vec::new();
    // Whether a value of the code came before, and the text written after it.
    let mut after_value: Option<Vec<u8>> = None;
    for part in parts(url) {
        match part {
            Part::Text(mut text) => {
                if first {
                    let start = text.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(text.len());
                    text.drain(..start);
                    if !prefix.is_empty()
                        && text.len() >= prefix.len()
                        && text[..prefix.len()].eq_ignore_ascii_case(prefix)
                    {
                        text.drain(..prefix.len());
                        let start = text.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(text.len());
                        text.drain(..start);
                    }
                }
                first = false;
                // After a value of the code, a path, query or fragment ends its host.
                if let Some(after) = &mut after_value {
                    after.extend_from_slice(&text);
                    if matches!(after.first(), Some(b'/' | b'?' | b'#')) {
                        return None;
                    }
                } else {
                    written.extend_from_slice(&text);
                    if fixed(&written) {
                        return None;
                    }
                }
            }
            Part::Value(node) => {
                // `$url = 'myapp://open/' . $id; redirect()->away($url);`, for a variable
                // that carries input where it is used, not one a condition checked.
                if written.is_empty()
                    && after_value.is_none()
                    && depth > 0
                    && let Some(value) = crate::syntax::only_assignment(node)
                    && is_input(node)
                {
                    return deciding(value, prefix, is_input, fixed, depth - 1);
                }
                // `$host . $_SERVER['REQUEST_URI']`: the path of the request starts with `/`.
                if after_value.is_some() && starts_with_slash(node) {
                    return None;
                }
                if is_input(node) {
                    return Some(node);
                }
                first = false;
                after_value.get_or_insert_with(Vec::new);
            }
        }
    }
    None
}

/// Whether a value is the path of the current request, which starts with `/`:
/// `$_SERVER['REQUEST_URI']` and the like, or `$request->getRequestUri()`.
fn starts_with_slash(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    match node.kind() {
        INDEX_EXPR => {
            node.first_child().and_then(crate::syntax::variable_name) == Some("_SERVER")
                && node.children().nth(1).and_then(string_value).is_some_and(|k| {
                    matches!(k.as_str(), "REQUEST_URI" | "PHP_SELF" | "SCRIPT_NAME" | "PATH_INFO")
                })
        }
        METHOD_CALL => crate::syntax::method_name(node)
            .is_some_and(|m| matches!(m.as_str(), "getrequesturi" | "getpathinfo")),
        _ => false,
    }
}

/// Whether the start of a URL, as written, names its host: it has a scheme and a `/`
/// after the host, or no scheme at all (a path).
fn fixed_host(written: &[u8]) -> bool {
    written.windows(3).position(|w| w == b"://").is_none_or(|i| written[i + 3..].contains(&b'/'))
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
